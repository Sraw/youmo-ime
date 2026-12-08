#!/bin/sh
# The Rust engine's N-API library for HarmonyOS (lib/engine-rs/ffi-ohos), stripped, into entry/libs/arm64-v8a.
# CARGO, RUSTC: cargo and rustc to use (default: those on the PATH, e.g. rustup's toolchain bin first, as rustup's
# proxies may pick another toolchain); DEVECO_SDK_HOME as for ohos-cc.sh.
# YOUMO_OHOS_FEATURES=replay: the test library with the consistency tests' replay (ffi-ohos's replay feature), for a
# test HAP only (tools/replay.sh): hvigorfile.ts refuses to build a HAP with it unless the variable names it.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
repo="$here/../.."
sdk="${DEVECO_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}/default/openharmony"
export OHOS_NDK_HOME="$sdk"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER="$here/ohos-cc.sh"
cd "$repo/lib/engine-rs"
if [ ! -d "$("${RUSTC:-rustc}" --print sysroot)/lib/rustlib/aarch64-unknown-linux-ohos" ]; then
  echo "no Rust standard library for aarch64-unknown-linux-ohos: rustup target add aarch64-unknown-linux-ohos" >&2
  exit 1
fi
"${CARGO:-cargo}" build --locked -p youmo-engine-ohos --target aarch64-unknown-linux-ohos --release ${YOUMO_OHOS_FEATURES:+--features "$YOUMO_OHOS_FEATURES"}
out="$here/../entry/libs/arm64-v8a"
mkdir -p "$out"
"$sdk/native/llvm/bin/llvm-strip" -o "$out/libyoumo_ohos.so" target/aarch64-unknown-linux-ohos/release/libyoumo_ohos.so
ls -l "$out/libyoumo_ohos.so"
if [ -n "${YOUMO_OHOS_FEATURES:-}" ]; then echo "test library (features: $YOUMO_OHOS_FEATURES): not for the app" >&2; fi
