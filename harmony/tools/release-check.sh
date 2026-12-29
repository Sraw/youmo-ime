#!/bin/sh
# What must hold of a release's HAP, of its text pack's HSP, or of an .app, which is one HAP and that HSP: app.json5's version, a
# release build and no test's (none of uat.py's pages, no pack or recording in the HAP), its libraries stripped, the pack whole,
# signed with the release key and of this build's version (pack-check.py), no key of Sogou's skins (check-sealed.sh), and no path of this machine anywhere in it. Every miss is
# said, then exit 1. build-hap.sh runs it on a release, release.sh on the .app.
# release-check.sh [--signed] <file.hap|file.hsp|file.app>...   --signed: an .app signed too, with a release profile of this bundle
# DEVECO as for build-hap.sh.
set -e
signed=
if [ "${1:-}" = --signed ]; then signed=1; shift; fi
[ $# -gt 0 ] || { echo "release-check.sh [--signed] <file.hap|file.hsp|file.app>..." >&2; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
deveco="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"
want="$("$here/version.sh")"
bundle="$(sed -n 's/.*"bundleName": *"\([^"]*\)".*/\1/p' "$here/../AppScope/app.json5")"
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
misses=0
readelf="$deveco/sdk/default/openharmony/native/llvm/bin/llvm-readelf"
miss() { echo "$1" >&2; misses=$((misses + 1)); }
# <directory> <what it is>: no file in it names this machine's home
paths() {
  (cd "$1" && LC_ALL=C grep -rlaF "$HOME/" . || true) >"$dir/naming"
  while IFS= read -r f; do
    miss "$2: $f names $HOME/ $(LC_ALL=C grep -aoF "$HOME/" "$1/$f" | wc -l | tr -d ' ') times"
  done <"$dir/naming"
}
# <what it is>: the package unpacked in $dir/hap is of this version, and a release
release() {
  said="$(python3 -c '
import json, sys
a = json.load(open(sys.argv[1]))["app"]
print(a["versionName"], a["versionCode"], a["buildMode"], "debug" if a["debug"] else "")' "$dir/hap/module.json")"
  [ "$said" = "$want release " ] || miss "$1: it is $said, not $want release"
}
hsp() {
  rm -rf "$dir/hap"
  unzip -q "$1" -d "$dir/hap"
  release "$2"
  module="$(python3 -c '
import json, sys
m = json.load(open(sys.argv[1]))["module"]
print(m["name"], m["type"], m["deliveryWithInstall"])' "$dir/hap/module.json")"
  [ "$module" = "textpack shared True" ] || miss "$2: it is $module, not the text pack installed with the app"
  if [ -f "$dir/hap/resources/rawfile/text.youmopack" ]; then
    # the app maps it where it lies in the package
    stored="$(python3 -I -c '
import sys, zipfile
print(zipfile.ZipFile(sys.argv[1]).getinfo("resources/rawfile/text.youmopack").compress_type)' "$1")"
    [ "$stored" = 0 ] || miss "$2: the text pack is compressed (method $stored): the app cannot map it"
    ended=0
    "$here/pack-check.py" "$dir/hap/resources/rawfile/text.youmopack" 2>"$dir/said" || ended=$?
    if [ "$ended" != 0 ]; then
      # killed, it says nothing, or the shell says so in its own words
      if [ "$ended" -gt 128 ] || [ ! -s "$dir/said" ]; then echo "pack-check.py did not end" >"$dir/said"; fi
      while IFS= read -r m; do miss "$2: $m"; done <"$dir/said"
    fi
  else
    miss "$2: no text pack in it"
  fi
  paths "$dir/hap" "$2"
  echo "$2: $said, $(($(wc -c < "$1"))) bytes"
}
hap() {
  rm -rf "$dir/hap"
  unzip -q "$1" -d "$dir/hap"
  pages="$(find "$dir/hap/resources/base/profile" -name '*pages.json' 2>/dev/null || true)"
  [ -n "$pages" ] || miss "$2: no page list in it"
  for f in $pages; do
    ! grep -q 'pages/Uat' "$f" || miss "$2: $(basename "$f") lists uat.py's pages"
  done
  release "$2"
  for f in text.youmopack voice/pack.youmopack voice/clip.wav; do
    [ ! -e "$dir/hap/resources/rawfile/$f" ] || miss "$2: $f is in it"
  done
  for f in libyoumo_ohos.so libyoumo_voice.so libyoumo_ink.so; do
    [ -f "$dir/hap/libs/arm64-v8a/$f" ] || miss "$2: $f is not in it"
  done
  for f in "$dir"/hap/libs/arm64-v8a/*.so; do
    [ -f "$f" ] || continue
    # its table is asked for as well: an answer without one says nothing of what is stripped
    if ! "$readelf" -SW "$f" >"$dir/said" 2>&1 || ! grep -q ' \.text ' "$dir/said"; then
      miss "$2: $(basename "$f"): llvm-readelf tells no sections: $(tail -1 "$dir/said")"
    elif grep -qE ' \.(debug_|symtab)' "$dir/said"; then
      miss "$2: $(basename "$f") is not stripped"
    fi
  done
  paths "$dir/hap" "$2"
  echo "$2: $said, $(($(wc -c < "$1"))) bytes"
}
for file; do
  case $file in
    *.app)
      rm -rf "$dir/app"
      unzip -q "$file" -d "$dir/app" || { miss "$file: does not unpack"; continue; }
      paths "$dir/app" "$(basename "$file")"
      for h in "$dir"/app/*.hap; do
        [ -f "$h" ] || { miss "$file: no HAP in it"; continue; }
        hap "$h" "$(basename "$file"): $(basename "$h")"
      done
      packs=0
      for h in "$dir"/app/*.hsp; do
        [ -f "$h" ] || continue
        packs=$((packs + 1))
        hsp "$h" "$(basename "$file"): $(basename "$h")"
      done
      [ $packs = 1 ] || miss "$file: $packs HSPs in it, not the text pack's one"
      if [ -n "$signed" ]; then
        tool() { "$deveco/jbr/Contents/Home/bin/java" -jar "$deveco/sdk/default/openharmony/toolchains/lib/hap-sign-tool.jar" "$@" >"$dir/said" 2>&1; }
        if tool verify-app -inFile "$file" -outCertChain "$dir/chain.cer" -outProfile "$dir/profile.p7b" &&
          tool verify-profile -inFile "$dir/profile.p7b" -outFile "$dir/profile.json"; then
          said="$(python3 -c '
import json, sys
p = json.load(open(sys.argv[1]))["content"]
print(p["type"], p["bundle-info"]["bundle-name"])' "$dir/profile.json")"
          [ "$said" = "release $bundle" ] || miss "$file: signed with a profile of $said, not release $bundle"
        else
          miss "$file: no signature that verifies: $(tail -1 "$dir/said")"
        fi
      fi ;;
    *.hsp) hsp "$file" "$(basename "$file")" ;;
    *) hap "$file" "$(basename "$file")" ;;
  esac
  "$here/../../tools/check-sealed.sh" out "$file" >"$dir/said" 2>&1 || miss "$(cat "$dir/said")"
done
! grep -rqsE --include='BuildProfile.ets' 'UAT *= *true' "$here/../entry/build/default/generated" ||
  miss "entry/build: BuildProfile.UAT is true"
[ $misses = 0 ] || { echo "$misses not as a release has it" >&2; exit 1; }
