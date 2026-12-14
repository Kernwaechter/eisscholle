// SPDX-License-Identifier: GPL-3.0-or-later
//! Fehlende Programme über PackageKit nachinstallieren.
//!
//! **Warum PackageKit?** Es ist die gemeinsame Paketschnittstelle der Desktops
//! (auch der COSMIC Store nutzt sie). Die Eisscholle braucht dadurch **keine** Root-Rechte und fasst apt
//! nicht selbst an: PackageKit fragt über Polkit nach dem Passwort des Nutzers,
//! in dem Polkit-Fenster des Desktops. Ohne diese Zustimmung geschieht
//! nichts. Ist PackageKit nicht vorhanden, bleibt der Hinweis mit dem Befehl zum
//! Kopieren.
//!
//! **Sicherheit:** Der Aufrufer nennt nur eine *Kennung* eines Prüfpunkts
//! (z. B. `sicherungsprogramm`); das Paket kommt aus der festen Liste im Kern.
//! Über diesen Weg lässt sich also nichts Beliebiges installieren.
//!
//! Ablauf: (1) Paketname auflösen, (2) installieren, jeweils in einer eigenen
//! PackageKit-„Transaktion", denn eine Transaktion führt genau eine Aktion aus.

use futures_util::StreamExt;
use zbus::{Connection, Proxy};

const DIENST: &str = "org.freedesktop.PackageKit";
const WURZEL: &str = "/org/freedesktop/PackageKit";
const SCHNITTSTELLE: &str = "org.freedesktop.PackageKit";
const TRANSAKTION: &str = "org.freedesktop.PackageKit.Transaction";

/// Filter-Bits von PackageKit: nicht installiert, neueste Version, passende Architektur.
const FILTER_SUCHE: u64 = (1 << 3) | (1 << 16) | (1 << 18);
/// Filter für die Frage „ist es schon da?": neueste Version, passende Architektur.
const FILTER_VORHANDEN: u64 = (1 << 16) | (1 << 18);
/// Nur Pakete mit gültiger Signatur installieren.
const NUR_VERTRAUTE: u64 = 1 << 1;
/// `Finished`-Ergebnis „Erfolg".
const ENDE_ERFOLG: u32 = 1;
/// `Package`-Information „installiert".
const INFO_INSTALLIERT: u32 = 1;

/// Was beim Warten auf eine Transaktion zusammenkommt.
#[derive(Debug, Default)]
struct Ergebnis {
    /// (Info, Paket-Kennung) aller gemeldeten Pakete.
    pakete: Vec<(u32, String)>,
    /// Fehlertext, falls PackageKit einen gemeldet hat.
    fehler: Option<String>,
    /// Ergebnis von `Finished`.
    ende: Option<u32>,
}

/// Legt eine neue Transaktion an und gibt einen Proxy darauf zurück.
async fn neue_transaktion(bus: &Connection) -> Result<Proxy<'static>, String> {
    let wurzel = Proxy::new(bus, DIENST, WURZEL, SCHNITTSTELLE)
        .await
        .map_err(|e| format!("Paketverwaltung (PackageKit) nicht erreichbar: {e}"))?;
    let pfad: zbus::zvariant::OwnedObjectPath = wurzel
        .call("CreateTransaction", &())
        .await
        .map_err(|e| format!("Paketverwaltung (PackageKit) antwortet nicht: {e}"))?;
    Proxy::new(bus, DIENST, pfad, TRANSAKTION)
        .await
        .map_err(|e| e.to_string())
}

/// Führt eine Aktion der Transaktion aus und sammelt ihre Signale bis `Finished`.
///
/// Es wird **vor** dem Aufruf auf die Signale gehört, sonst könnten schnelle
/// Antworten verloren gehen.
async fn ausfuehren<B>(tx: &Proxy<'_>, methode: &str, argumente: &B) -> Result<Ergebnis, String>
where
    B: zbus::export::serde::Serialize + zbus::zvariant::DynamicType,
{
    let mut signale = tx.receive_all_signals().await.map_err(|e| e.to_string())?;
    // Ohne diesen Hinweis darf Polkit kein Passwortfenster zeigen.
    let _: () = tx
        .call("SetHints", &(vec!["interactive=true"],))
        .await
        .map_err(|e| e.to_string())?;
    let _: () = tx
        .call(methode, argumente)
        .await
        .map_err(|e| format!("{e}"))?;

    let mut aus = Ergebnis::default();
    while let Some(nachricht) = signale.next().await {
        let kopf = nachricht.header();
        let Some(name) = kopf.member().map(|m| m.as_str().to_string()) else {
            continue;
        };
        match name.as_str() {
            "Package" => {
                if let Ok((info, id, _)) = nachricht.body().deserialize::<(u32, String, String)>() {
                    aus.pakete.push((info, id));
                }
            }
            "ErrorCode" => {
                if let Ok((_, text)) = nachricht.body().deserialize::<(u32, String)>() {
                    aus.fehler = Some(text);
                }
            }
            "Finished" => {
                if let Ok((ende, _)) = nachricht.body().deserialize::<(u32, u32)>() {
                    aus.ende = Some(ende);
                }
                break;
            }
            _ => {}
        }
    }
    Ok(aus)
}

/// Installiert das Debian-Paket `paket`, falls es noch fehlt.
///
/// Gibt eine kurze Erfolgsmeldung zurück. Fragt der Nutzer im Passwortfenster
/// „Abbrechen", kommt eine verständliche Fehlermeldung statt eines Absturzes.
pub async fn installieren(paket: &str) -> Result<String, String> {
    let bus = Connection::system()
        .await
        .map_err(|e| format!("Kein System-Bus: {e}"))?;

    // 1. Auflösen: Gibt es das Paket, und ist es schon installiert?
    let tx = neue_transaktion(&bus).await?;
    let gefunden = ausfuehren(&tx, "Resolve", &(FILTER_VORHANDEN, vec![paket])).await?;
    if gefunden
        .pakete
        .iter()
        .any(|(info, _)| *info == INFO_INSTALLIERT)
    {
        return Ok(format!("{paket} ist schon installiert."));
    }
    let tx = neue_transaktion(&bus).await?;
    let suche = ausfuehren(&tx, "Resolve", &(FILTER_SUCHE, vec![paket])).await?;
    let Some((_, id)) = suche.pakete.first() else {
        return Err(format!(
            "Das Paket „{paket}“ gibt es in den Paketquellen nicht."
        ));
    };

    // 2. Installieren (Polkit fragt hier nach dem Passwort).
    let tx = neue_transaktion(&bus).await?;
    let ergebnis = ausfuehren(&tx, "InstallPackages", &(NUR_VERTRAUTE, vec![id.as_str()])).await?;
    if ergebnis.ende == Some(ENDE_ERFOLG) {
        Ok(format!("{paket} wurde installiert."))
    } else {
        Err(ergebnis
            .fehler
            .unwrap_or_else(|| "Die Installation wurde abgebrochen.".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ende-zu-Ende mit echtem PackageKit auf einem System-Bus (nur auf Anforderung).
    /// Installiert wirklich ein Paket; darum nur in Wegwerf-Umgebungen ausführen:
    /// `EISSCHOLLE_TESTPAKET=restic cargo test -p eisscholle-daemon paketkit -- --ignored`
    #[test]
    #[ignore = "installiert ein echtes Paket über PackageKit"]
    fn echte_installation() {
        // Ohne ausdrücklich genanntes Testpaket wird nichts installiert (so läuft
        // `--include-ignored` in der CI sicher durch).
        let Ok(paket) = std::env::var("EISSCHOLLE_TESTPAKET") else {
            return;
        };
        let meldung = zbus::block_on(installieren(&paket)).expect("Installation klappt");
        assert!(meldung.contains(&paket), "{meldung}");
        // Ein zweiter Aufruf erkennt, dass es schon da ist.
        let nochmal = zbus::block_on(installieren(&paket)).unwrap();
        assert!(nochmal.contains("schon installiert"), "{nochmal}");
    }

    /// Ein Paket, das es nicht gibt, ergibt eine verständliche Meldung.
    #[test]
    #[ignore = "braucht PackageKit auf dem System-Bus"]
    fn unbekanntes_paket() {
        let fehler = zbus::block_on(installieren("eisscholle-gibt-es-nicht")).unwrap_err();
        // Ohne PackageKit (z. B. in Containern) gibt es nichts zu prüfen.
        if fehler.contains("nicht erreichbar") || fehler.contains("Kein System-Bus") {
            return;
        }
        assert!(
            fehler.contains("gibt es in den Paketquellen nicht"),
            "{fehler}"
        );
    }
}
