#!/bin/sh
# The whole HarmonyOS build from the command line: the Rust library, handwriting's, ohpm's packages, then hvigor's HAP
# (entry/build/default/outputs/default/entry-default-unsigned.hap; -signed.hap once a signing config is set) and, with
# TEXT_PACK, the text pack's HSP beside it (textpack/build/default/outputs/default/textpack-default-*.hsp), installed with the HAP.
# DEVECO: DevEco Studio's Contents (default /Applications/DevEco-Studio.app/Contents); BUILD_MODE: debug or release;
# TEXT_PACK: the text pack the app carries, signed with the release key (`./gradlew :app:packTextPack` in app/build/packs; a
# release's download is compressed, for importing alone). A release has to have it, whole, STORED and of packs.properties' version (pack-check.py); a debug build without it asks for
# an import.
# VOICE_PACK: likewise a voice pack, which such a keyboard unpacks into its own files at the first tap of the microphone;
# VOICE_CLIP (with UAT=1): a 16 kHz mono WAV the keyboard's microphone hears in its place, for an emulator's tests.
# UAT=1: the debug HAP uat.py runs on, whose data hdc can clear (UatReset.ets): not one to give anyone.
# PASTEBOARD=1: a debug HAP declaring READ_PASTEBOARD, for one signed with a profile that allows it (an AGC debug profile
# with its ACL); a release always declares it. Without it the keyboard reads the pasteboard at the paste button alone.
# YOUMO_OHOS_FEATURES as for build-so.sh: a test build's, never a release's.
# YOUMO_OHOS_PROFILE=agc-debug: sign with the signing file (YOUMO_OHOS_SIGNING, else ~/.ohos/config/youmo-signing.json) but
# the AGC debug profile ~/.ohos/config/youmo-agc-debug.p7b, whose data group lets the app import packs and hand the
# keyboard its settings (uat.py's settings cases); a debug HAP's, never a release's.
# Needs the onnxruntime of handwriting and voice, built once by build-ort.sh (YOUMO_ORT_DIR as there).
set -e
here="$(cd "$(dirname "$0")" && pwd)"
version="$("$here/version.sh")"
echo "HarmonyOS $version"
if [ "${BUILD_MODE:-debug}" = release ] && [ -n "${YOUMO_OHOS_FEATURES:-}" ]; then
  echo "YOUMO_OHOS_FEATURES=$YOUMO_OHOS_FEATURES is a test library's: not in a release (unset it)" >&2
  exit 1
fi
if [ "${BUILD_MODE:-debug}" = release ] && [ -n "${UAT:-}" ]; then
  echo "UAT is a debug HAP's: uat.py clears its data (unset it)" >&2
  exit 1
fi
export YOUMO_OHOS_UAT="${UAT:-}"
export YOUMO_OHOS_PASTEBOARD="${PASTEBOARD:-}"
if [ "${BUILD_MODE:-debug}" = release ] && [ -n "${VOICE_PACK:-}${VOICE_CLIP:-}" ]; then
  echo "VOICE_PACK and VOICE_CLIP are a debug HAP's (unset them)" >&2
  exit 1
fi
if [ -n "${TEXT_PACK:-}" ] && [ ! -f "$TEXT_PACK" ]; then
  echo "no text pack at $TEXT_PACK" >&2
  exit 1
fi
# it is copied from another directory than the caller's
case "${TEXT_PACK:-}" in ""|/*) ;; *) TEXT_PACK="$PWD/$TEXT_PACK" ;; esac
if [ "${BUILD_MODE:-debug}" = release ]; then
  [ -n "${TEXT_PACK:-}" ] || { echo "a release carries its text pack: set TEXT_PACK (./gradlew :app:packTextPack)" >&2; exit 1; }
  "$here/pack-check.py" "$TEXT_PACK" || { echo "$TEXT_PACK is no release's text pack" >&2; exit 1; }
fi
deveco="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"
export DEVECO_SDK_HOME="$deveco/sdk"
export PATH="$deveco/tools/node/bin:$deveco/tools/ohpm/bin:$PATH"
case "${YOUMO_OHOS_PROFILE:-}" in
  '') ;;
  agc-debug)
    [ "${BUILD_MODE:-debug}" != release ] || { echo "YOUMO_OHOS_PROFILE=agc-debug is a debug HAP's (unset it)" >&2; exit 1; }
    base="${YOUMO_OHOS_SIGNING:-$HOME/.ohos/config/youmo-signing.json}"
    agc="$HOME/.ohos/config/youmo-agc-debug.p7b"
    [ -f "$base" ] && [ -f "$agc" ] || { echo "YOUMO_OHOS_PROFILE=agc-debug: no signing file or AGC debug profile" >&2; exit 1; }
    # the derived file holds the passwords: never printed, kept beside the key files (not in a caller's TMPDIR), gone
    # however the build ends; the traps come first so no signal finds it unwatched, and a day-old one a kill -9 left goes
    find "$HOME/.ohos/config" -maxdepth 1 -type f -name '.youmo-signing.*' -mtime +0 -exec rm -f {} +
    derived=
    trap 'rm -f "$derived"' EXIT
    trap 'exit 1' INT TERM HUP QUIT PIPE
    derived="$(umask 077 && mktemp "$HOME/.ohos/config/.youmo-signing.XXXXXX")"
    # node's own errors would quote the JSON, which holds the passwords: a fixed message instead
    node -e '
      const fs = require("fs");
      try {
        const s = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
        s.material.profile = process.argv[2];
        fs.writeFileSync(process.argv[3], JSON.stringify(s), { mode: 0o600 });
      } catch (e) {
        process.stderr.write("the signing file is not the expected JSON\n");
        process.exit(1);
      }' "$base" "$agc" "$derived" >/dev/null
    export YOUMO_OHOS_SIGNING="$derived"
    ;;
  *) echo "YOUMO_OHOS_PROFILE: agc-debug or unset" >&2; exit 1 ;;
esac
# first, as it is quick and says so when there is no onnxruntime
"$here/build-ink.sh"
"$here/build-voice.sh"
"$here/build-so.sh"
cd "$here/.."
# the HAP's own place for it before 0.8.0
rm -f entry/src/main/resources/rawfile/text.youmopack
mkdir -p entry/src/main/resources/rawfile
# the HSP too: an earlier build's is not this one's to install
rm -rf textpack/src/main/resources/rawfile textpack/build
modules=entry@default
if [ -n "${TEXT_PACK:-}" ]; then
  mkdir -p textpack/src/main/resources/rawfile
  cp -c "$TEXT_PACK" textpack/src/main/resources/rawfile/text.youmopack 2>/dev/null ||
    cp "$TEXT_PACK" textpack/src/main/resources/rawfile/text.youmopack
  modules=entry@default,textpack@default
fi
# silero, which either voice pack's engine reads (the voice packs' own is an older one), as Android's APK carries it
rm -rf entry/src/main/resources/rawfile/voice
mkdir -p entry/src/main/resources/rawfile/voice
cp .voice/silero_vad.ort entry/src/main/resources/rawfile/voice/
# 测速's recording: one sentence of FLEURS (CC-BY-4.0, in app/licenses/credits.json)
cp voice/speed.wav entry/src/main/resources/rawfile/voice/
if [ -n "${VOICE_PACK:-}" ]; then
  cp -c "$VOICE_PACK" entry/src/main/resources/rawfile/voice/pack.youmopack 2>/dev/null ||
    cp "$VOICE_PACK" entry/src/main/resources/rawfile/voice/pack.youmopack
fi
if [ -n "${VOICE_CLIP:-}" ]; then
  cp "$VOICE_CLIP" entry/src/main/resources/rawfile/voice/clip.wav
fi
# what Android's APK holds rather than the text pack (the emoji, 拆字, character data, OpenCC, 自然码辅助码), from the app's build
rm -rf entry/src/main/resources/rawfile/engine
mkdir -p entry/src/main/resources/rawfile/engine
for d in emoji chaizi charinfo charlevels opencc auxcode; do
  found="$(ls "$here"/../../app/build/generated/engine-$d/engine/*.data 2>/dev/null || true)"
  [ -n "$found" ] || { echo "no engine-$d data in app/build/generated: ./gradlew :app:assembleDebug makes it" >&2; exit 1; }
  cp $found entry/src/main/resources/rawfile/engine/
done
# Unicode input's names (Android's host-assets), under the name the engine asks
rm -rf entry/src/main/resources/rawfile/unicode
mkdir -p entry/src/main/resources/rawfile/unicode
cp ../app/src/main/host-assets/pkgdata/unicode/charselectdata entry/src/main/resources/rawfile/unicode/
# the clipboard's link cleaning, Android's rules
cp ../app/src/main/res/raw/clearurls_rules.json entry/src/main/resources/rawfile/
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
  ../lib/keyboard-scene/src/commonMain/layouts/expanded-side.xml ../lib/keyboard-scene/src/commonMain/layouts/expanded-bottom.xml ../lib/keyboard-scene/src/commonMain/layouts/nine.xml \
  ../lib/keyboard-scene/src/commonMain/layouts/luan17.xml ../lib/keyboard-scene/src/commonMain/layouts/k14.xml \
  ../lib/keyboard-scene/src/commonMain/layouts/k18.xml ../lib/keyboard-scene/src/commonMain/layouts/zhuyin.xml \
  ../lib/keyboard-scene/src/commonMain/layouts/zhuyin-nine.xml ../lib/keyboard-scene/src/commonMain/layouts/grouped-bottom.xml \
  ../lib/keyboard-scene/src/commonMain/layouts/stroke.xml ../lib/keyboard-scene/src/commonMain/layouts/emoji.xml \
  ../lib/keyboard-scene/src/commonMain/layouts/emoticon.xml ../lib/keyboard-scene/src/commonMain/layouts/emoji-search.xml \
  ../lib/keyboard-scene/src/commonMain/layouts/wide-pad.xml ../lib/keyboard-scene/src/commonMain/layouts/wide-columns.xml \
  ../web/theme-maker/generated/youmo-engine-icons.json ../web/theme-maker/generated/youmo-bar-icons.json "$scene/"
# Android's built-in theme packs, unpacked by the app (Themes.ets)
rm -rf entry/src/main/resources/rawfile/themes
mkdir -p entry/src/main/resources/rawfile/themes
cp ../app/src/main/res/raw/builtin_theme_*.theme entry/src/main/resources/rawfile/themes/
# the licences page's list, with the texts
../app/licenses/licenses.py ohos entry/src/main/resources/rawfile/licenses.json
ohpm install
"$deveco/tools/hvigor/bin/hvigorw" assembleHap ${TEXT_PACK:+assembleHsp} --mode module -p module="$modules" -p product=default \
  -p buildMode="${BUILD_MODE:-debug}" --no-daemon
if [ "${BUILD_MODE:-debug}" = release ]; then
  "$here/release-check.sh" entry/build/default/outputs/default/*.hap textpack/build/default/outputs/default/*.hsp
fi
ls -l entry/build/default/outputs/default/*.hap
[ -z "${TEXT_PACK:-}" ] || ls -l textpack/build/default/outputs/default/*.hsp
