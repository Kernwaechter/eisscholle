# Eisscholle

Einfache Sicherung mit Versionen für **Debian / Ubuntu** (KDE Plasma oder COSMIC, Wayland).
Gedacht für Umsteiger und den Alltag: Platte anstecken, Frage beantworten, fertig.
Dazu ein Problemreport, der nichts ohne dein Wissen verschickt.

Freie Software unter **GPL-3.0-or-later**.

## Stand

Das Projekt steht ganz am Anfang. Fertig und getestet:

* Systemprüfung (`eisscholle pruefen`): Plattenerkennung, Schlüsselbund, restic.

Alles andere (Sicherung, Zeitleiste, Wiederherstellung, Problemreport, die beiden
Oberflächen) ist geplant und folgt in dieser Reihenfolge:

1. UI-Design der Seiten (steht)
2. Kern und Kommandozeile
3. Hintergrunddienst mit D-Bus
4. Oberfläche als COSMIC-App (libcosmic)
5. Dolphin-Menü „Frühere Versionen"
6. Oberfläche für KDE (Qt6/QML)
7. `.deb`-Pakete und CI

## Aufbau

| Crate | Aufgabe |
|---|---|
| `crates/core` | Kernlogik, ohne Fenster |
| `crates/cli` | Kommandozeile `eisscholle` |
| `crates/daemon` | Hintergrunddienst (Platzhalter) |
| `crates/gui-cosmic` | Oberfläche als COSMIC-App mit libcosmic (`eisscholle-cosmic`) |
| `crates/gui-kde` | Oberfläche für KDE/Qt (Platzhalter) |

## Bauen und testen

```
cargo build
cargo test
cargo clippy --all-targets
./target/debug/eisscholle pruefen
```

## Entwickeln und Prüfen

```sh
cargo fmt --all -- --check                       # Formatierung
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                           # schnelle Tests
scripts/integrationstest.sh                      # inkl. D-Bus und Schlüsselbund
cargo build --release --workspace && cargo deb -p eisscholle-gui-cosmic --no-build
```

Die CI (`.github/workflows/ci.yml`) macht dasselbe in einem Debian-Testing-Container
und baut das `.deb`; bei einem Tag `v…` wird es als Release veröffentlicht.

## Testanleitung für KDE Plasma (Wayland)

1. Installieren: `sudo apt install ./eisscholle_0.1.0-1_amd64.deb`
   (restic und die übrigen Helfer sind nur empfohlen; fehlen sie, bietet die Eisscholle die Installation unter *Einstellungen* an.)
2. Abmelden/Anmelden oder `systemctl --user daemon-reload`, damit Dienst und Zeitgeber bekannt sind.
3. `eisscholle pruefen` – zeigt, was gefunden wurde und wo.
4. Programm „Eisscholle" starten (Anwendungsmenü). Unter *Einstellungen* fehlende Pakete installieren (Polkit-Abfrage).
5. Externe Platte anstecken: Benachrichtigung „Als Sicherung verwenden?" → *Einrichten*. **Wiederherstellungsschlüssel notieren.**
6. *Übersicht* → „Jetzt sichern". Danach in Dolphin Rechtsklick auf eine Datei → „Frühere Versionen".
7. *Wiederherstellen*: Platte wählen, Schlüssel eingeben, Ziel ist immer ein **neuer** Ordner `~/Wiederhergestellt-<Datum>`.
8. *Problemreport*: Bereiche wählen, Vorschau lesen (geschwärzt), speichern. Es wird nichts gesendet.
9. Wayland-Probe: `env -u DISPLAY eisscholle-cosmic` muss starten.

Nicht in dieser Version: KDE/Qt-Oberfläche (Platzhalter, nicht im Paket).

## COSMIC-Oberfläche

`eisscholle-cosmic` ist eine COSMIC-App auf Basis von
[libcosmic](https://github.com/pop-os/libcosmic), der Bibliothek des
COSMIC-Desktops von System76. Sie übernimmt Kopfleiste, Seitenleiste,
hell/dunkel, Akzentfarbe und Abstände aus den COSMIC-Einstellungen und läuft
auch unter anderen Wayland-Desktops (dann mit dem COSMIC-Standardthema).

* libcosmic kommt per Git mit fester Revision (`crates/gui-cosmic/Cargo.toml`)
  und braucht Rust 1.93 oder neuer.
* Zum Bauen unter Debian/Ubuntu zusätzlich:
  `sudo apt install libxkbcommon-dev libwayland-dev libexpat1-dev libfontconfig-dev`
* `eisscholle-start` startet unter Plasma die KDE-Oberfläche (falls installiert),
  sonst die COSMIC-App. Eine alte Einstellung `"oberflaeche": "iced"` gilt als `cosmic`.

## Webseite

`website/index.html` ist die Landingpage für eisscholle.rust-werkstatt.de: eine einzelne Datei, keine externen Schriften oder Skripte. Sie liegt auch im Paket unter `/usr/share/doc/eisscholle/website/`. Zum Veröffentlichen die Datei zusammen mit dem `.deb` (gleicher Ordner) auf den Server legen, dann funktioniert der Download-Knopf. Impressum und Datenschutz verweisen auf rust-werkstatt.de (bitte prüfen, ob die Adressen stimmen).
