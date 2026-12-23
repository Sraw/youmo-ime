#!/bin/sh
# youmo-replay's cases through the N-API binding on a HarmonyOS device or emulator: the library built with its
# `replay` feature, the app's HAP and the test HAP (entry/src/ohosTest) installed, youmo_replay::FILES pushed under
# the app's files/replay as the repository lays them out, then Replay.test.ets run. Fails unless every case answers
# as `cargo test` does, ink/check's inks are read as on Android, and the doors connected as Android (those not yet are named). Not in CI (no N-API off a device): a gate run here before merging.
# HDC_SERIAL: the device (default hdc's only one); HARMONY_TEXT_PACK the inks' text pack; HARMONY_VOICE_PACK and
# HARMONY_VOICE_CLIP (16 kHz mono WAV) for Voice.test.ets's run of the real models, which is skipped without them
# (HARMONY_VOICE_FUN_PACK: the enhanced pack, for its held talk, skipped without it); TEXT_PACK the HAP's (default the inks'); the rest as for build-hap.sh. Ends by building the
# library again without the feature (on any exit), so entry/libs holds the app's; the device keeps the test build.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
# the test HAP is signed by the default profile: an app HAP signed by another would not install beside it
[ -z "${YOUMO_OHOS_PROFILE:-}" ] || { echo "YOUMO_OHOS_PROFILE is build-hap.sh's alone, not replay.sh's (unset it)" >&2; exit 1; }
repo="$here/../.."
deveco="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"
hdc="$deveco/sdk/default/openharmony/toolchains/hdc${HDC_SERIAL:+ -t $HDC_SERIAL}"
bundle=io.github.sraw.youmo
export DEVECO_SDK_HOME="$deveco/sdk"
export PATH="$deveco/tools/node/bin:$deveco/tools/ohpm/bin:$PATH"
# before the trap, whose build would bury what it says when there is no onnxruntime
"$here/build-ink.sh"
version="$(sed -n 's/^text\.version=//p' "$repo/app/packs.properties")"
pack="${HARMONY_TEXT_PACK:-$repo/app/build/packs/youmo-text-v$version.youmopack}"
[ -f "$pack" ] || { echo "no text pack at $pack: set HARMONY_TEXT_PACK" >&2; exit 1; }
# the harness's cases run here too: without one each waits 20 s for its engine, then fails
export TEXT_PACK="${TEXT_PACK:-$pack}"
# the test library from here on (hvigorfile.ts lets a HAP take it only so), the app's again however this ends
export YOUMO_OHOS_FEATURES=replay
stage=""
trap '[ -z "$stage" ] || rm -rf "$stage"
  YOUMO_OHOS_FEATURES= "$here/build-so.sh" >/dev/null || echo "entry/libs still holds the test library: run tools/build-so.sh" >&2' EXIT
trap 'exit 130' INT TERM
"$here/build-hap.sh"
(cd "$here/.." && "$deveco/tools/hvigor/bin/hvigorw" --mode module -p module=entry@ohosTest -p isOhosTest=true \
  -p product=default -p buildMode=test assembleHap --no-daemon)
out="$here/../entry/build/default/outputs"
# the text pack, installed with the app
pack_hsp="$here/../textpack/build/default/outputs/default/textpack-default-signed.hsp"
[ -f "$pack_hsp" ] || { echo "no text pack beside the HAP: build with TEXT_PACK" >&2; exit 1; }
$hdc install -r "$out/default/entry-default-signed.hap" "$out/ohosTest/entry-ohosTest-signed.hap"
# after them: a module does not go on an app of another version
$hdc install -r "$pack_hsp"
# the app's el2 directory comes with its first start; hdc file send -b writes into a debug app's sandbox
$hdc shell aa start -a EntryAbility -b $bundle
stage="$(mktemp -d)"
# youmo_replay::FILES (lib/engine-rs/replay/src/lib.rs): a missing one fails a case, not this copy
parity=lib/engine-rs/parity
(cd "$repo" && for f in $parity/fixture.data $parity/engine $parity/host $parity/editing $parity/touch $parity/bar \
  $parity/doors $parity/keys/key-swipe-touch* $parity/panels/bar-* $parity/panels/idle-* $parity/panels/hide-swipe* \
  $parity/panels/clipboard-hint* $parity/panels/toolbar* $parity/panels/word-hint* $parity/panels/calculation* \
  $parity/panels/decimal* app/src/test/resources/board \
  app/src/main/host-assets/pkgdata lib/ime-core/src/test/resources/host/quickphrase-fixture/user lib/ime-dict-tool/opencc \
  lib/keyboard-scene/src/commonTest/data lib/keyboard-scene/src/commonMain/layouts \
  lib/keyboard-scene/src/commonMain/themes; do rsync -aR "$f" "$stage/"; done)
$hdc shell rm -rf /data/app/el2/100/base/$bundle/files/replay
$hdc file send -b $bundle "$stage" data/storage/el2/base/files/replay
# Ink.test.ets's, as ink-check.sh has them
mkdir "$stage/ink"
python3 "$here/../ink/check/inks.py" > "$stage/ink/inks.tsv"
cp "$here/../ink/check/golden.tsv" "$stage/ink/"
cp "$pack" "$stage/ink/text.youmopack"
$hdc shell rm -rf /data/app/el2/100/base/$bundle/files/ink
$hdc file send -b $bundle "$stage/ink" data/storage/el2/base/files/ink
$hdc shell rm -rf /data/app/el2/100/base/$bundle/files/voice
if [ -n "${HARMONY_VOICE_CLIP:-}" ]; then
  mkdir "$stage/voice"
  cp "$HARMONY_VOICE_CLIP" "$stage/voice/clip.wav"
  [ -z "${HARMONY_VOICE_PACK:-}" ] || cp "$HARMONY_VOICE_PACK" "$stage/voice/voice.youmopack"
  [ -z "${HARMONY_VOICE_FUN_PACK:-}" ] || cp "$HARMONY_VOICE_FUN_PACK" "$stage/voice/fun.youmopack"
  $hdc file send -b $bundle "$stage/voice" data/storage/el2/base/files/voice
fi
report="$($hdc shell aa test -b $bundle -m entry_test -s unittest OpenHarmonyTestRunner -s timeout 300000)"
# the pack is 300 MB of the device's
$hdc shell rm -rf /data/app/el2/100/base/$bundle/files/ink /data/app/el2/100/base/$bundle/files/voice
echo "$report" | grep -E 'stream=Error|Tests run' || true
# every it( of the test HAP runs here (the harness's too), none in a /* */: the count is theirs, never a number kept by
# hand
tests="$here/../entry/src/ohosTest/ets"
count="$(cat "$tests"/test/*.test.ets "$tests"/harness/*.test.ets | perl -0pe 's{/\*.*?\*/}{}gs' | grep -cE '^[[:space:]]*it\(')"
echo "$report" | grep -q "Tests run: $count, Failure: 0, Error: 0, Pass: $count" ||
  { echo "replay: hypium did not pass all $count" >&2; exit 1; }
# what the test passed without: the doors of youmo_replay::doors this keyboard lacks, as it asserts them
grep -o "not connected: [a-z ]*" "$here/../entry/src/ohosTest/ets/test/Replay.test.ets" || true
# and the real models' run Voice.test.ets passes over without them
[ -n "${HARMONY_VOICE_PACK:-}" ] && [ -n "${HARMONY_VOICE_CLIP:-}" ] ||
  echo "not run: Voice.test.ets a_recording_through_the_pack_is_typed (set HARMONY_VOICE_PACK and HARMONY_VOICE_CLIP)"
[ -n "${HARMONY_VOICE_FUN_PACK:-}" ] && [ -n "${HARMONY_VOICE_CLIP:-}" ] ||
  echo "not run: Voice.test.ets a_held_talk_types_soon_after_the_lift (set HARMONY_VOICE_FUN_PACK and HARMONY_VOICE_CLIP)"
