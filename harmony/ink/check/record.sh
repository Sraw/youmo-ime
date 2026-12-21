#!/bin/sh
# golden.tsv again, for new models, another onnxruntime or other ink: inks.py's ink read on an Android emulator by the
# app's recognizer (the app's InkGoldenTest) with the models of TEXT_PACK (as build-hap.sh's).
# ANDROID_SERIAL: the emulator (uat.py up). Build the app and its test first: ./gradlew :app:assembleDebug :app:assembleDebugAndroidTest
set -e
here="$(cd "$(dirname "$0")" && pwd)"
repo="$here/../../.."
version="$(sed -n 's/^text\.version=//p' "$repo/app/packs.properties")"
pack="${TEXT_PACK:-$repo/app/build/packs/youmo-text-v$version.youmopack}"
[ -f "$pack" ] || { echo "no text pack at $pack: set TEXT_PACK" >&2; exit 1; }
app=io.github.sraw.youmo.debug
test=$app.test
on=/data/local/tmp/youmo-ink
dir="$(mktemp -d)"
trap 'rm -rf "$dir"; adb shell rm -rf $on; adb uninstall $test >/dev/null' EXIT
unzip -q -j "$pack" 'handwriting/*' -d "$dir"
python3 "$here/inks.py" > "$dir/inks.tsv"
adb install -r "$(ls "$repo"/app/build/outputs/apk/debug/*-debug.apk | head -1)"
adb install -r "$(ls "$repo"/app/build/outputs/apk/androidTest/debug/*-debug-androidTest.apk | head -1)"
adb shell rm -rf $on
adb push "$dir" $on >/dev/null
adb shell chmod -R a+rX $on
adb shell am instrument -w -e ink $on -e class org.fcitx.fcitx5.android.handwriting.InkGoldenTest $test/androidx.test.runner.AndroidJUnitRunner | tee "$dir/said"
grep -q '^OK (1 test)' "$dir/said"
{
  echo "# inks $(shasum -a 256 < "$dir/inks.tsv" | cut -d' ' -f1)"
  adb exec-out run-as $app cat files/golden.tsv
} > "$dir/golden.tsv"
[ "$(wc -l < "$dir/golden.tsv")" -eq "$(($(wc -l < "$dir/inks.tsv") + 1))" ]
mv "$dir/golden.tsv" "$here/golden.tsv"
