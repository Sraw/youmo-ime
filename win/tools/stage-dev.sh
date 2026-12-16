#!/usr/bin/env bash
# Builds the text service, the engine and the test agent for x64 into a folder of their own and prints it:
#   win/tools/vm.sh push "$(win/tools/stage-dev.sh)"
set -euo pipefail
win=$(cd "$(dirname "$0")/.." && pwd)
dir=$win/target/dev/$(date +%Y%m%d-%H%M%S)-$(git -C "$win" rev-parse --short HEAD)
target=x86_64-pc-windows-msvc
(cd "$win" && CARGO_INCREMENTAL=0 PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH" \
    cargo xwin build -q --locked --release --target $target -p youmo-tip -p youmo-engine-win -p youmo-winprobe \
    --features youmo-engine-win/log) >&2
mkdir -p "$dir"
cp "$win/target/$target/release/"{youmo_tip.dll,youmo-engine.exe,youmo-winprobe.exe,youmo-attack.exe} "$win/tools/"{install-dev,enable-dev}.ps1 "$dir/"
echo "$dir"
