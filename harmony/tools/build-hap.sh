#!/bin/sh
# The whole HarmonyOS build from the command line: the Rust library, ohpm's packages, then hvigor's HAP
# (entry/build/default/outputs/default/entry-default-unsigned.hap; -signed.hap once a signing config is set).
# DEVECO: DevEco Studio's Contents (default /Applications/DevEco-Studio.app/Contents); BUILD_MODE: debug or release;
# TEXT_PACK: the text pack put into the HAP (default the repo's app/build/packs/youmo-text-v1.youmopack).
# THEME_DIR: a theme directory to draw instead of the built-in pixel theme (a test build; no import yet).
# YOUMO_OHOS_FEATURES as for build-so.sh: a test build's, never a release's.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
if [ "${BUILD_MODE:-debug}" = release ] && [ -n "${YOUMO_OHOS_FEATURES:-}" ]; then
  echo "YOUMO_OHOS_FEATURES=$YOUMO_OHOS_FEATURES is a test library's: not in a release (unset it)" >&2
  exit 1
fi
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
# what Android's APK holds rather than the text pack (the emoji, 拆字, character data, OpenCC), from the app's build
rm -rf entry/src/main/resources/rawfile/engine
mkdir -p entry/src/main/resources/rawfile/engine
for d in emoji chaizi charinfo charlevels opencc; do
  found="$(ls "$here"/../../app/build/generated/engine-$d/engine/*.data 2>/dev/null || true)"
  [ -n "$found" ] || { echo "no engine-$d data in app/build/generated: ./gradlew :app:assembleDebug makes it" >&2; exit 1; }
  cp $found entry/src/main/resources/rawfile/engine/
done
# the scene's built-in theme, layout and app icons, from where Android and the theme maker take them
scene=entry/src/main/resources/rawfile/scene
rm -rf "$scene"
mkdir -p "$scene"
# Android's built-in themes but monet (动态取色: no wallpaper colours here), for the settings page's choice
for t in pixel material amoled-black; do
  cp ../lib/keyboard-scene/src/commonMain/themes/$t.xml "$scene/"
done
cp ../lib/keyboard-scene/src/commonMain/layouts/qwerty.xml \
  ../lib/keyboard-scene/src/commonMain/layouts/symbols.xml ../lib/keyboard-scene/src/commonMain/layouts/number.xml \
  ../lib/keyboard-scene/src/commonMain/layouts/expanded-side.xml ../lib/keyboard-scene/src/commonMain/layouts/nine.xml \
  ../web/theme-maker/generated/youmo-engine-icons.json "$scene/"
# the third-party licences the about page lists, as Android's
rm -rf entry/src/main/resources/rawfile/licenses
cp -R ../app/licenses/libraries entry/src/main/resources/rawfile/licenses
# THEME_DIR: a theme's directory (theme.xml and its files) the keyboard draws instead of the built-in one
rm -rf entry/src/main/resources/rawfile/theme
if [ -n "${THEME_DIR:-}" ]; then
  cp -R "$THEME_DIR" entry/src/main/resources/rawfile/theme
fi
ohpm install
"$deveco/tools/hvigor/bin/hvigorw" assembleHap --mode module -p module=entry@default -p product=default \
  -p buildMode="${BUILD_MODE:-debug}" --no-daemon
ls -l entry/build/default/outputs/default/*.hap
