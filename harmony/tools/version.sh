#!/bin/sh
# HarmonyOS's version, of Versions.kt: the project's one place. versionCode is Android's version code (0.8.0: 712) × 10 plus
# the upload of that version, 0 to 9, as AppGallery Connect takes no code twice; 0.7.3's uploads were 616 to 624.
#   version.sh              the version and code of app.json5, checked: 0.8.0 7120
#   version.sh write [n]    app.json5 made to say Versions.kt's version, upload n (default 0); commit it
# build-hap.sh checks, and so does VersionsTest (`./gradlew verify`).
set -e
harmony=$(cd "$(dirname "$0")/.." && pwd)
json=$harmony/AppScope/app.json5
version=$(sed -n 's/.*const val baseVersionName = "\([0-9.]*\)".*/\1/p' "$harmony/../build-logic/convention/src/main/kotlin/Versions.kt")
# Versions.versionCodeOf
base=$(echo "$version" | awk -F. '/^[0-9]+\.[0-9][0-9]?\.[0-9][0-9]?$/ { print 12 + $1 * 10000 + ($2 - 1) * 100 + $3 }')
[ -n "$base" ] || { echo "no version in Versions.kt" >&2; exit 1; }
if [ "${1:-}" = write ]; then
  case ${2:-0} in [0-9]) ;; *) echo "the upload is 0 to 9, not $2: the next would be the next version's" >&2; exit 2 ;; esac
  sed -i.bak -e "s/\"versionCode\": *[0-9]*/\"versionCode\": $base${2:-0}/" -e "s/\"versionName\": *\"[^\"]*\"/\"versionName\": \"$version\"/" "$json"
  rm "$json.bak"
fi
build=$(sed -n 's/.*"versionCode": *\([0-9]*\).*/\1/p' "$json")
name=$(sed -n 's/.*"versionName": *"\([^"]*\)".*/\1/p' "$json")
case $name/$build in
  "$version/$base"[0-9]) ;;
  *)
    echo "app.json5 says $name ($build), Versions.kt $version (${base}0 to ${base}9): harmony/tools/version.sh write" >&2
    exit 1 ;;
esac
echo "$version $build"
