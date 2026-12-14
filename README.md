# Eisscholle

Einfache Sicherung mit Versionen für **Debian / Ubuntu** mit **KDE Plasma 6**, z. B. **TUXEDO OS** (Wayland).
Gedacht für Umsteiger und den Alltag: Platte anstecken, Frage beantworten, fertig.
Dazu ein Problemreport, der nichts ohne dein Wissen verschickt.

Freie Software unter **GPL-3.0-or-later**.

## Stand

Das Projekt steht ganz am Anfang. Fertig und getestet:

* Systemprüfung (`eisscholle pruefen`): Plattenerkennung, Schlüsselbund, restic.

Alles andere (Sicherung, Zeitleiste, Wiederherstellung, Problemreport, die
Oberfläche) ist geplant und folgt in dieser Reihenfolge:

1. UI-Design der Seiten (steht)
2. Kern und Kommandozeile
3. Hintergrunddienst mit D-Bus
4. Oberfläche für KDE Plasma (Qt6/QML/Kirigami)
5. Dolphin-Menü „Frühere Versionen"
6. `.deb`-Pakete und CI

## Aufbau

| Crate | Aufgabe |
|---|---|
| `crates/core` | Kernlogik, ohne Fenster |
| `crates/cli` | Kommandozeile `eisscholle` und Tray-Symbol `eisscholle-tray` |
| `crates/daemon` | Hintergrunddienst (Platzhalter) |
| `crates/gui-kde` | Oberfläche für KDE Plasma (`eisscholle-kde`) |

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
cargo build --release --workspace && cargo deb -p eisscholle-gui-kde --no-build
```

Die CI (`.github/workflows/ci.yml`) macht dasselbe in einem Debian-Testing-Container
und baut das `.deb`; bei einem Tag `v…` wird es als Release veröffentlicht.

## Testanleitung für TUXEDO OS / KDE Plasma (Wayland)

1. Installieren: `sudo apt install ./eisscholle_0.1.0-1_amd64.deb`
   (restic und die übrigen Helfer sind nur empfohlen; fehlen sie, bietet die Eisscholle die Installation unter *Einstellungen* an.)
2. Abmelden/Anmelden oder `systemctl --user daemon-reload`, damit Dienst und Zeitgeber bekannt sind.
3. `eisscholle pruefen` – zeigt, was gefunden wurde und wo.
4. Programm „Eisscholle" starten (Anwendungsmenü). Unter *Einstellungen* fehlende Pakete installieren (Polkit-Abfrage).
5. Externe Platte anstecken: Benachrichtigung „Als Sicherung verwenden?" → *Einrichten*. **Wiederherstellungsschlüssel notieren.**
6. *Übersicht* → „Jetzt sichern". Danach in Dolphin Rechtsklick auf eine Datei → „Eisscholle" → „Frühere Versionen anzeigen".
7. *Wiederherstellen*: Platte wählen, Schlüssel eingeben, Ziel ist immer ein **neuer** Ordner `~/Wiederhergestellt-<Datum>`.
8. *Problemreport*: Bereiche wählen, Vorschau lesen (geschwärzt), speichern. Es wird nichts gesendet.
9. Wayland-Probe: `env -u DISPLAY eisscholle-kde` muss starten.

## KDE-Oberfläche

`eisscholle-kde` ist eine native KDE-App: Qt 6, QML und
[Kirigami](https://develop.kde.org/frameworks/kirigami/) mit FormCard, angebunden
über [cxx-qt](https://github.com/KDAB/cxx-qt). Sie folgt dem Plasma-Farbschema
und nutzt den Dateidialog von Plasma. Ziel ist **TUXEDO OS** mit KDE Plasma 6;
andere Systeme mit Plasma 6 und KDE Frameworks 6 gehen genauso.

* Zum Bauen zusätzlich:
  `sudo apt install qt6-base-dev qt6-declarative-dev qt6-svg-dev qt6-wayland-dev libkf6coreaddons-dev libkf6i18n-dev libkf6iconthemes-dev`
* Zur Laufzeit: `qml6-module-org-kde-kirigami`, `qml6-module-org-kde-kirigamiaddons-formcard`,
  `qml6-module-qtquick-dialogs` (das `.deb` zieht sie mit).
* Frühere Fassungen: in Dolphin Rechtsklick auf eine Datei → „Eisscholle" →
  „Frühere Versionen anzeigen", oder in der Zeitleiste „Datei wählen".

## Webseite

`website/index.html` ist die Landingpage für eisscholle.rust-werkstatt.de: eine einzelne Datei, keine externen Schriften oder Skripte. Sie liegt auch im Paket unter `/usr/share/doc/eisscholle/website/`. Zum Veröffentlichen die Datei zusammen mit dem `.deb` (gleicher Ordner) auf den Server legen, dann funktioniert der Download-Knopf. Impressum und Datenschutz verweisen auf rust-werkstatt.de (bitte prüfen, ob die Adressen stimmen).
