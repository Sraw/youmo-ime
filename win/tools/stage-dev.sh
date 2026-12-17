#!/usr/bin/env bash
# Builds the text service, the engine, the settings program and the test programs for x64, and what a 32-bit program needs, into a folder of
# their own and prints it:
#   win/tools/vm.sh push "$(win/tools/stage-dev.sh)"
# ENGINE_DATA: where `./gradlew :app:assembleDebug` made what the engine has beside the text pack (default this
# checkout's app/build/generated)
set -euo pipefail
win=$(cd "$(dirname "$0")/.." && pwd)
dir=$win/target/dev/$(date +%Y%m%d-%H%M%S)-$(git -C "$win" rev-parse --short HEAD)
# the icon of the settings program is compiled by LLVM's llvm-rc, which the NDK has
rc=$(/bin/ls "${ANDROID_HOME:-$HOME/Library/Android/sdk}"/ndk/*/toolchains/llvm/prebuilt/*/bin/llvm-rc | tail -1)
mkdir -p "$win/target/tools" && ln -sf "$rc" "$win/target/tools/llvm-rc"
build() {
    (cd "$win" && CARGO_INCREMENTAL=0 PATH="$win/target/tools:/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH" \
        cargo xwin build -q --locked --release "$@") >&2
}
build --target x86_64-pc-windows-msvc -p youmo-tip -p youmo-engine-win -p youmo-settings-win \
    -p youmo-winprobe \
    --features youmo-engine-win/log,youmo-engine-win/test-key
# cargo-xwin fetches no 32-bit libraries by itself, and would fetch the others anew with them
XWIN_ARCH=x86 XWIN_CACHE_DIR=${XWIN_CACHE_DIR:-$HOME/Library/Caches/cargo-xwin}-x86 \
    build --target i686-pc-windows-msvc -p youmo-tip -p youmo-winprobe --bin youmo-field --lib
mkdir -p "$dir"
x64=$win/target/x86_64-pc-windows-msvc/release x86=$win/target/i686-pc-windows-msvc/release
cp "$x64/"{youmo_tip.dll,youmo-engine.exe,youmo-settings.exe,youmo-winprobe.exe,youmo-attack.exe,youmo-field.exe} "$win/tools/"{install-dev,enable-dev}.ps1 "$dir/"
cp "$x86/youmo_tip.dll" "$dir/youmo_tip_x86.dll"
cp "$x86/youmo-field.exe" "$dir/youmo-field-x86.exe"
for name in emoji chaizi charinfo charlevels opencc auxcode; do
    cp "${ENGINE_DATA:-$win/../app/build/generated}/engine-$name/engine/"*.data "$dir/" ||
        { echo "./gradlew :app:assembleDebug makes it, or set ENGINE_DATA" >&2; exit 1; }
done
cp "$win/../app/src/main/host-assets/pkgdata/unicode/charselectdata" \
    "$win/../app/src/main/res/raw/"builtin_theme_*.theme "$dir/"
echo "$dir"
