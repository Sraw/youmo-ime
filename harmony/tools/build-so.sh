#!/bin/sh
# The Rust engine's N-API library for HarmonyOS (lib/engine-rs/ffi-ohos), stripped, into entry/libs/arm64-v8a; with its
# symbols in harmony/.symbols, which release.sh keeps.
# The Rust: tools/rust.sh, the pinned one alone (CARGO as there); DEVECO_SDK_HOME as for ohos-cc.sh.
# YOUMO_OHOS_FEATURES=replay: the test library with the consistency tests' replay (ffi-ohos's replay feature), for a
# test HAP only (tools/replay.sh): hvigorfile.ts refuses to build a HAP with it unless the variable names it.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
. "$repo/tools/rust.sh"
rust_targets aarch64-unknown-linux-ohos
sdk="${DEVECO_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}/default/openharmony"
export OHOS_NDK_HOME="$sdk"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER="$here/ohos-cc.sh"
cd "$repo/lib/engine-rs"
no_paths
"$CARGO" build --locked -p youmo-engine-ohos --target aarch64-unknown-linux-ohos --release ${YOUMO_OHOS_FEATURES:+--features "$YOUMO_OHOS_FEATURES"}
out="$here/../entry/libs/arm64-v8a"
mkdir -p "$out" "$here/../.symbols"
cp target/aarch64-unknown-linux-ohos/release/libyoumo_ohos.so "$here/../.symbols/"
"$sdk/native/llvm/bin/llvm-strip" -o "$out/libyoumo_ohos.so" target/aarch64-unknown-linux-ohos/release/libyoumo_ohos.so
ls -l "$out/libyoumo_ohos.so"
if [ -n "${YOUMO_OHOS_FEATURES:-}" ]; then echo "test library (features: $YOUMO_OHOS_FEATURES): not for the app" >&2; fi
