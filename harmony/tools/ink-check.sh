#!/bin/sh
# The handwriting models on a HarmonyOS device or emulator against Android's reading of the same ink (ink/check): the
# same first character for each of 520, and its 20 scores within 0.05. A program in /data/local/tmp, not the app: what
# is installed is left alone. Not in CI (no device there): run for a change to ink/, the models or onnxruntime.
# HDC_SERIAL: the device (default hdc's only one); TEXT_PACK as for build-hap.sh; CARGO, YOUMO_ORT_DIR as elsewhere.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
. "$repo/tools/rust.sh"
rust_targets aarch64-unknown-linux-ohos
sdk="${DEVECO_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}/default/openharmony"
hdc="$sdk/toolchains/hdc${HDC_SERIAL:+ -t $HDC_SERIAL}"
version="$(sed -n 's/^text\.version=//p' "$repo/app/packs.properties")"
pack="${TEXT_PACK:-$repo/app/build/packs/youmo-text-v$version.youmopack}"
[ -f "$pack" ] || { echo "no text pack at $pack: set TEXT_PACK" >&2; exit 1; }
check="$here/../ink/check"
dir="$(mktemp -d)"
on=/data/local/tmp/youmo-ink
trap 'rm -rf "$dir"; $hdc shell rm -rf $on >/dev/null' EXIT
python3 "$check/inks.py" > "$dir/inks.tsv"
if [ "$(sed -n 's/^# inks //p' "$check/golden.tsv")" != "$(shasum -a 256 < "$dir/inks.tsv" | cut -d' ' -f1)" ]; then
  echo "golden.tsv is of other ink than inks.py's: record it again (ink/check/record.sh)" >&2
  exit 1
fi
"$here/build-ink.sh"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER="$here/ohos-cc.sh"
(cd "$repo/lib/engine-rs" && "$CARGO" build --locked --release --target aarch64-unknown-linux-ohos \
  --manifest-path "$check/Cargo.toml" --target-dir target/ink-check)
$hdc shell mkdir -p $on
for f in "$dir/inks.tsv" "$check/golden.tsv" "$here/../entry/libs/arm64-v8a/libyoumo_ink.so" \
  "$repo/lib/engine-rs/target/ink-check/aarch64-unknown-linux-ohos/release/ink-check"; do
  $hdc file send "$f" "$on/$(basename "$f")"
done
$hdc file send "$pack" $on/text.youmopack
$hdc shell chmod 755 $on/ink-check
# hdc shell does not pass on the exit status
$hdc shell "cd $on && ./ink-check ./libyoumo_ink.so text.youmopack inks.tsv golden.tsv" | tee "$dir/said"
tr -d '\r' < "$dir/said" | grep -q '^PASS$'
