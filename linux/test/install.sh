#!/usr/bin/env bash
# Inside a container: what compile.sh made put where this system has it.
set -euo pipefail
tar --no-same-owner -C / -xf "$1" --exclude ./addon
beside=$(find /usr/lib* -path '*fcitx5/*' \( -name 'libdbus.so' -o -name 'dbus.so' \) | head -1)
tar --no-same-owner -xf "$1" -C /tmp ./addon/youmo.so
cp /tmp/addon/youmo.so "$(dirname "$beside")/"
