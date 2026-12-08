#!/bin/sh
# youmo-replay's cases through the N-API binding on a HarmonyOS device or emulator: the library built with its
# `replay` feature, the app's HAP and the test HAP (entry/src/ohosTest) installed, youmo_replay::FILES pushed under
# the app's files/replay as the repository lays them out, then Replay.test.ets run. Fails unless every case answers
# as `cargo test` does. Not in CI (no N-API off a device): a gate run here before merging.
# HDC_SERIAL: the device (default hdc's only one); TEXT_PACK and the rest as for build-hap.sh. Ends by building the
# library again without the feature (on any exit), so entry/libs holds the app's; the device keeps the test build.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
repo="$here/../.."
deveco="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"
hdc="$deveco/sdk/default/openharmony/toolchains/hdc${HDC_SERIAL:+ -t $HDC_SERIAL}"
bundle=io.github.sraw.youmo
export DEVECO_SDK_HOME="$deveco/sdk"
export PATH="$deveco/tools/node/bin:$deveco/tools/ohpm/bin:$PATH"
# before the trap, whose build would bury what it says when there is no onnxruntime
"$here/build-ink.sh"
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
$hdc install -r "$out/default/entry-default-signed.hap" "$out/ohosTest/entry-ohosTest-signed.hap"
# the app's el2 directory comes with its first start; hdc file send -b writes into a debug app's sandbox
$hdc shell aa start -a EntryAbility -b $bundle
stage="$(mktemp -d)"
# youmo_replay::FILES (lib/engine-rs/replay/src/lib.rs): a missing one fails a case, not this copy
(cd "$repo" && for f in lib/engine-rs/parity/fixture.data lib/engine-rs/parity/engine lib/engine-rs/parity/host \
  app/src/main/host-assets/pkgdata lib/ime-core/src/test/resources/host/quickphrase-fixture/user lib/ime-dict-tool/opencc \
  lib/keyboard-scene/src/commonTest/data lib/keyboard-scene/src/commonMain/layouts \
  lib/keyboard-scene/src/commonMain/themes; do rsync -aR "$f" "$stage/"; done)
$hdc shell rm -rf /data/app/el2/100/base/$bundle/files/replay
$hdc file send -b $bundle "$stage" data/storage/el2/base/files/replay
report="$($hdc shell aa test -b $bundle -m entry_test -s unittest OpenHarmonyTestRunner -s timeout 300000)"
echo "$report" | grep -E 'stream=Error|Tests run' || true
echo "$report" | grep -q 'Tests run: 1, Failure: 0, Error: 0, Pass: 1'
