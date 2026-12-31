#!/usr/bin/env bash
# What a release of the Windows port is made of: the text service for each kind of program, the engine, the settings
# program, the installer's and what the engine reads beside itself, into a folder of their own, which is printed. No test
# key (release_keys.py looks), no test programs, and in a release no log; all of it from the commit checked out, the
# engine's data too. A test version's symbols are kept beside the folder, `<folder>-symbols`, to read its crash reports.
# VOICE=fake: with the process that listens, which says made-up words and opens no microphone; in a test version alone.
#   win/tools/stage-release.sh [x64|arm64]
set -euo pipefail
# shellcheck source=win/tools/stage.sh
. "$(dirname "$0")/stage.sh"
arch=${1:-x64}
[ -z "$(git -C "$win" status --porcelain)" ] || { echo "not all is committed" >&2; exit 1; }
unset ENGINE_DATA
(cd "$win/.." && ./gradlew -q :app:compile{EmojiData,ChaiziData,CharInfo,CharLevels,OpenccData,AuxCode}) >&2
dir=$win/target/release-stage/$(git -C "$win" rev-parse --short HEAD)-$arch
programs=(-p youmo-engine-win -p youmo-settings-win -p youmo-setup -p youmo-start)
# a test version's programs keep logs (common/src/diag.rs), with the line tables their crash reports are read by
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$win/Cargo.toml")
case $version in
    *-test.*) export CARGO_PROFILE_RELEASE_DEBUG=line-tables-only; diag=(--features youmo-win-common/diag) ;;
    *) diag=() ;;
esac
case ${VOICE:-} in
    '') ;;
    fake)
        [ "$arch" = x64 ] && [ ${#diag[@]} -gt 0 ] || { echo "made-up words: x64 and a test version" >&2; exit 2; }
        programs+=(--features youmo-engine-win/fake-voice) ;;
    *) echo "VOICE is fake or not set" >&2; exit 2 ;;
esac
rm -rf "$dir" && mkdir -p "$dir"
if [ "$arch" = arm64 ]; then
    build --target aarch64-pc-windows-msvc -p youmo-tip "${programs[@]}" "${diag[@]}"
    build --target x86_64-pc-windows-msvc -p youmo-tip "${diag[@]}"
    own=$win/target/aarch64-pc-windows-msvc/release
    cp "$own/youmo_tip.dll" "$dir/youmo_tip_arm64.dll"
    cp "$x64/youmo_tip.dll" "$dir/youmo_tip_x64.dll"
    PATH="/opt/homebrew/opt/rustup/bin:$PATH" python3 "$win/tools/arm64x.py" "$dir" >&2
else
    build --target x86_64-pc-windows-msvc -p youmo-tip "${programs[@]}" "${diag[@]}"
    own=$x64
    cp "$own/youmo_tip.dll" "$dir/"
fi
build_x86 -p youmo-tip "${diag[@]}"
cp "$own/"{youmo-engine,youmo-settings,youmo-setup,youmo-start}.exe "$dir/"
cp "$x86/youmo_tip.dll" "$dir/youmo_tip_x86.dll"
if [ -n "${VOICE:-}" ]; then
    build --target x86_64-pc-windows-msvc --manifest-path "$win/../lib/engine-rs/Cargo.toml" \
        --target-dir "$win/target/voice" -p youmo-desk-voice
    cp "$win/target/voice/x86_64-pc-windows-msvc/release/youmo-voice.exe" "$dir/"
fi
if [ ${#diag[@]} -eq 0 ]; then
    # a release writes no log and exports nothing: what only a log line or the export has is not in it
    if grep -l -a -e 'PANIC at' -e 'diagnosis exported' -e 'CRASH ' "$dir/"*.{exe,dll} >&2; then
        echo "a release with a test build's logs in it" >&2
        exit 1
    fi
fi
python3 -I "$win/tools/release_keys.py" "$dir/youmo-engine.exe" "$dir/"*.{exe,dll}
lend "$dir"
# what the package holds of others', and under which licences
case $arch in arm64) target=aarch64-pc-windows-msvc ;; *) target=x86_64-pc-windows-msvc ;; esac
PATH="/opt/homebrew/opt/rustup/bin:$PATH" python3 "$win/../app/licenses/licenses.py" windows "$dir/licenses.txt" "$target"
for name in LGPL-2.1-or-later "WebView2 loader" NSIS: "Rust 标准库" tauri: windows:; do
    grep -q "$name" "$dir/licenses.txt" || { echo "licenses.txt says nothing of $name" >&2; exit 1; }
done
if [ ${#diag[@]} -gt 0 ]; then
    rm -rf "$dir-symbols" && mkdir -p "$dir-symbols"
    for name in youmo_engine youmo_settings youmo_setup youmo_start youmo_tip; do cp "$own/$name.pdb" "$dir-symbols/"; done
    cp "$x86/youmo_tip.pdb" "$dir-symbols/youmo_tip_x86.pdb"
    if [ "$arch" = arm64 ]; then cp "$x64/youmo_tip.pdb" "$dir-symbols/youmo_tip_x64.pdb"; fi
fi
# what the installer puts in the folder the user chooses, and takes away there again
(cd "$dir" && command ls | grep -v -x -e 'youmo_tip.*\.dll' -e youmo-setup.exe -e youmo-start.exe >"$dir-files" && mv "$dir-files" files.txt)
echo "$dir"
