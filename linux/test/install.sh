#!/usr/bin/env bash
# Inside a container: what compile.sh made put where this system has it. With packages sent along, only what the tests
# themselves need: packages.py installs those.
set -euo pipefail
if [ -d extra/packages ]; then
  exec tar --no-same-owner -C / -xf "$1" ./tests
fi
tar --no-same-owner -C / -xf "$1" --exclude ./addon
beside=$(find /usr/lib* -path '*fcitx5/*' \( -name 'libdbus.so' -o -name 'dbus.so' \) | head -1)
tar --no-same-owner -xf "$1" -C /tmp ./addon/youmo.so
cp /tmp/addon/youmo.so "$(dirname "$beside")/"
