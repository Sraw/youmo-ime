#!/usr/bin/env bash
# What a release of the Windows port is made of: the text service for each kind of program, the engine, the settings
# program, the installer's and what the engine reads beside itself, into a folder of their own, which is printed. No log
# and no test key (release_keys.py looks), no test programs; all of it from the commit checked out, the engine's data too.
#   win/tools/stage-release.sh [x64|arm64]
set -euo pipefail
# shellcheck source=win/tools/stage.sh
. "$(dirname "$0")/stage.sh"
arch=${1:-x64}
[ -z "$(git -C "$win" status --porcelain)" ] || { echo "not all is committed" >&2; exit 1; }
unset ENGINE_DATA
(cd "$win/.." && ./gradlew -q :app:compile{EmojiData,ChaiziData,CharInfo,CharLevels,OpenccData,AuxCode}) >&2
dir=$win/target/release-stage/$(git -C "$win" rev-parse --short HEAD)-$arch
programs=(-p youmo-engine-win -p youmo-settings-win -p youmo-setup)
rm -rf "$dir" && mkdir -p "$dir"
if [ "$arch" = arm64 ]; then
    build --target aarch64-pc-windows-msvc -p youmo-tip "${programs[@]}"
    build --target x86_64-pc-windows-msvc -p youmo-tip
    own=$win/target/aarch64-pc-windows-msvc/release
    cp "$own/youmo_tip.dll" "$dir/youmo_tip_arm64.dll"
    cp "$x64/youmo_tip.dll" "$dir/youmo_tip_x64.dll"
    PATH="/opt/homebrew/opt/rustup/bin:$PATH" python3 "$win/tools/arm64x.py" "$dir" >&2
else
    build --target x86_64-pc-windows-msvc -p youmo-tip "${programs[@]}"
    own=$x64
    cp "$own/youmo_tip.dll" "$dir/"
fi
build_x86 -p youmo-tip
cp "$own/"{youmo-engine,youmo-settings,youmo-setup}.exe "$dir/"
cp "$x86/youmo_tip.dll" "$dir/youmo_tip_x86.dll"
python3 -I "$win/tools/release_keys.py" "$dir/youmo-engine.exe" "$dir/"*.{exe,dll}
lend "$dir"
echo "$dir"
