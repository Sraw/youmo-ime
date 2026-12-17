#!/usr/bin/env bash
# For the test VM, never to be handed to anybody: the engine keeps a log and takes packs signed with the repository's public
# test key. Builds the text service, the engine, the settings program and the test programs for x64, and what a 32-bit
# program needs, into a folder of their own and prints it (ENGINE_DATA as in stage.sh):
#   win/tools/vm.sh push "$(win/tools/stage-dev.sh)"
set -euo pipefail
# shellcheck source=win/tools/stage.sh
. "$(dirname "$0")/stage.sh"
dir=$win/target/dev/$(date +%Y%m%d-%H%M%S)-$(git -C "$win" rev-parse --short HEAD)
build --target x86_64-pc-windows-msvc -p youmo-tip -p youmo-engine-win -p youmo-settings-win \
    -p youmo-winprobe \
    --features youmo-engine-win/log,youmo-engine-win/test-key
build_x86 -p youmo-tip -p youmo-winprobe --bin youmo-field --lib
mkdir -p "$dir"
cp "$x64/"{youmo_tip.dll,youmo-engine.exe,youmo-settings.exe,youmo-winprobe.exe,youmo-attack.exe,youmo-field.exe} "$win/tools/"{install-dev,enable-dev}.ps1 "$dir/"
cp "$x86/youmo_tip.dll" "$dir/youmo_tip_x86.dll"
cp "$x86/youmo-field.exe" "$dir/youmo-field-x86.exe"
lend "$dir"
echo "$dir"
