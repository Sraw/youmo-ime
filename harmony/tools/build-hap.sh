#!/bin/sh
# The whole HarmonyOS build from the command line: the Rust library, ohpm's packages, then hvigor's HAP
# (entry/build/default/outputs/default/entry-default-unsigned.hap; -signed.hap once a signing config is set).
# DEVECO: DevEco Studio's Contents (default /Applications/DevEco-Studio.app/Contents); BUILD_MODE: debug or release;
# TEXT_PACK: the text pack put into the HAP (default the repo's app/build/packs/youmo-text-v1.youmopack).
set -e
here="$(cd "$(dirname "$0")" && pwd)"
deveco="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"
export DEVECO_SDK_HOME="$deveco/sdk"
export PATH="$deveco/tools/node/bin:$deveco/tools/ohpm/bin:$PATH"
"$here/build-so.sh"
cd "$here/.."
# the input method's sandbox is not the app's: the pack comes in the HAP, as a rawfile mapped in place
pack="${TEXT_PACK:-$here/../../app/build/packs/youmo-text-v1.youmopack}"
[ -f "$pack" ] || { echo "no text pack at $pack: set TEXT_PACK (./gradlew :app:packTextPack makes one)" >&2; exit 1; }
mkdir -p entry/src/main/resources/rawfile
cp -c "$pack" entry/src/main/resources/rawfile/text.youmopack 2>/dev/null || cp "$pack" entry/src/main/resources/rawfile/text.youmopack
ohpm install
"$deveco/tools/hvigor/bin/hvigorw" assembleHap --mode module -p module=entry@default -p product=default \
  -p buildMode="${BUILD_MODE:-debug}" --no-daemon
ls -l entry/build/default/outputs/default/*.hap
