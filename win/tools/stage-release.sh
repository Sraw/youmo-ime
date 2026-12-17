#!/usr/bin/env bash
# What a release of the Windows port is made of: the text service for both kinds of programs, the engine, the settings
# program and what the engine reads beside itself, into a folder of their own, which is printed. No log and no test key
# (release_keys.py looks), no test programs; only from a commit. ENGINE_DATA as in stage.sh.
set -euo pipefail
# shellcheck source=win/tools/stage.sh
. "$(dirname "$0")/stage.sh"
[ -z "$(git -C "$win" status --porcelain)" ] || { echo "not all is committed" >&2; exit 1; }
dir=$win/target/release-stage/$(git -C "$win" rev-parse --short HEAD)
build --target x86_64-pc-windows-msvc -p youmo-tip -p youmo-engine-win -p youmo-settings-win
build_x86 -p youmo-tip
programs=("$x64/youmo-engine.exe" "$x64/youmo-settings.exe" "$x64/youmo_tip.dll" "$x86/youmo_tip.dll")
python3 -I "$win/tools/release_keys.py" "${programs[@]}"
rm -rf "$dir" && mkdir -p "$dir"
cp "${programs[@]:0:3}" "$dir/"
cp "$x86/youmo_tip.dll" "$dir/youmo_tip_x86.dll"
lend "$dir"
echo "$dir"
