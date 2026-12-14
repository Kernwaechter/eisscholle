#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Integrationstests, die einen echten D-Bus und einen echten Schlüsselbund brauchen.
# Sie sind in den Rust-Tests mit `#[ignore]` markiert, damit `cargo test` auch ohne
# Bus durchläuft. Dieses Skript startet eine eigene, wegwerfbare Sitzung dafür:
#
#   * einen privaten Benutzer-Bus (dbus-run-session),
#   * einen entsperrten gnome-keyring (spricht dieselbe Secret-Service-Schnittstelle
#     wie KWallet),
#   * den Dienst eisscholle-daemon,
#   * einen leeren Konfigurationsordner, damit nichts Echtes berührt wird.
#
# Voraussetzungen: dbus-run-session, gnome-keyring, restic, ein gebautes Projekt.
# Aufruf: scripts/integrationstest.sh
set -euo pipefail

if [ -z "${EISSCHOLLE_IN_SITZUNG:-}" ]; then
    # Erster Durchlauf: sich selbst in einer neuen Bus-Sitzung noch einmal starten.
    export EISSCHOLLE_IN_SITZUNG=1
    exec dbus-run-session -- "$0" "$@"
fi

export XDG_CONFIG_HOME
XDG_CONFIG_HOME="$(mktemp -d)"
trap 'kill "${DAEMON_PID:-0}" 2>/dev/null || true; rm -rf "$XDG_CONFIG_HOME"' EXIT

# Schlüsselbund mit leerem Passwort entsperren (nur für den Test).
echo "" | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1

cargo build -p eisscholle-daemon
target/debug/eisscholle-daemon 2>/dev/null &
DAEMON_PID=$!
sleep 1

cargo test --workspace -- --include-ignored
