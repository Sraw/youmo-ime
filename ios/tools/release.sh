#!/bin/bash
# The App Store build: the engine, the data and the text pack made, an archive in the Release configuration without the
# tests' hooks, and checked (release-check.py). Nothing is signed or sent unless asked.
#   ios/tools/release.sh                    the archive unsigned: ios/build/release/Youmo.xcarchive
#   ios/tools/release.sh check [<app>]      the checks alone, of that archive's app, another or an .ipa
#   ios/tools/release.sh sign <config>      archived again signed, exported to ios/build/release/Youmo.ipa, checked, validated by Apple
#   ios/tools/release.sh upload <config>    that .ipa sent to App Store Connect: the one signed and validated at this very commit
# sign wants HEAD tagged ios-v<x.y.z>-<build>: the app names the source it was made from by it, as the LGPL asks. upload
# wants that tag on GitHub (origin) as well.
# Both archives are kept with their dSYMs, the engine's Rust in them by file and line (tools/keep-release.sh).
# <config>: a file with the lines TEAM_ID=, API_KEY_ID=, API_ISSUER_ID= and API_KEY_PATH= (the .p8's absolute path), both
# outside the repo and read by their owner alone (mode 600). It is read here and never printed.
# The pack is the one this build makes (`:app:packTextIosPack`), signed with the release key as `:app:packs` is.
# TEST_PACK=1: one signed with the test key is taken, to try the script; never with sign or upload, and check without it
# refuses that archive.
# BUILD=<n>: another upload of the same version (version.sh). GRADLE: how Gradle is run (default ./gradlew).
set -euo pipefail
IOS=$(cd "$(dirname "$0")/.." && pwd)
REPO=$(cd "$IOS/.." && pwd)
OUT=$IOS/build/release
ARCHIVE=$OUT/Youmo.xcarchive
PACKS=$REPO/app/build/packs
. "$IOS/tools/version.sh"
what=${1:-archive}
IPA=$OUT/Youmo.ipa
# the commit and the SHA-256 of the .ipa that passed all of sign
SIGNED=$OUT/Youmo.ipa.signed

# [file]: what names it
private() {
  case "$(cd "$(dirname "$1")" && pwd -P)/" in "$(cd "$REPO" && pwd -P)"/*) echo "$2 is in the repo" >&2; exit 1 ;; esac
  [ -z "$(find -L "$1" \( -perm -040 -o -perm -020 -o -perm -010 -o -perm -004 -o -perm -002 -o -perm -001 \))" ] ||
    { echo "$2 is open to others: chmod 600" >&2; exit 1; }
}
conf() { sed -n "s/^$1=//p" "$CONFIG" | head -1; }
config() {
  CONFIG=${1:?usage: release.sh $what <config>}
  local name
  [ -f "$CONFIG" ] || { echo "no such config" >&2; exit 1; }
  private "$CONFIG" "the config"
  for name in TEAM_ID API_KEY_ID API_ISSUER_ID API_KEY_PATH; do
    [ -n "$(conf $name)" ] || { echo "$name is not in the config" >&2; exit 1; }
  done
  [ -f "$(conf API_KEY_PATH)" ] || { echo "API_KEY_PATH names no file" >&2; exit 1; }
  private "$(conf API_KEY_PATH)" "the key API_KEY_PATH names"
  [ -z "${TEST_PACK:-}" ] || { echo "a test pack is never shipped" >&2; exit 1; }
  [ -z "$(git -C "$REPO" status --porcelain)" ] || { echo "uncommitted changes: a release is of a commit" >&2; exit 1; }
}

# the pack's listing says what it is and whose key signed it
pack() {
  local version file
  version=$(sed -n 's/^text\.version=//p' "$REPO/app/packs.properties")
  file=$PACKS/youmo-text-ios-v$version
  [ -f "$file.youmopack" ] || { echo "no text pack at $file.youmopack" >&2; exit 1; }
  if ! grep -q '"releaseKey": true' "$file.json" && [ -z "${TEST_PACK:-}" ]; then
    echo "the text pack is signed with the test key, which no iPhone's build takes (TEST_PACK=1 to try the script)" >&2
    exit 1
  fi
  echo "$file.youmopack"
}

build() {
  # for Gradle too: the engine's own tools make the pack
  local repo=$REPO
  . "$repo/tools/rust.sh"
  (cd "$REPO" && ${GRADLE:-./gradlew} :app:packTextIosPack :app:compileEmojiData :app:compileChaiziData :app:compileAuxCode \
    :app:compileCharInfo :app:compileCharLevels)
  TEXT_PACK=$(pack)
  export TEXT_PACK
  unset ENGINE_FILES ENGINE_DATA
  "$IOS/tools/build.sh" rust
  "$IOS/tools/build.sh" project
  [ -f "$IOS/build/engine/charlevels.data" ] || { echo "no charlevels.data" >&2; exit 1; }
}

# [@]: how it is signed
archive() {
  rm -rf "$OUT"; mkdir -p "$OUT"
  # a precondition's message names its source file; the build's own directory stays, where dsymutil looks for modules
  local maps="" dir
  for dir in App Keyboard Shared build/generated; do maps+=" -file-prefix-map $IOS/$dir=/youmo/ios/$dir"; done
  xcodebuild archive -project "$IOS/Youmo.xcodeproj" -scheme Youmo -configuration Release \
    -destination 'generic/platform=iOS' -archivePath "$ARCHIVE" -derivedDataPath "$IOS/build/dd-release" -quiet \
    OTHER_SWIFT_FLAGS="\$(inherited)$maps" "$@"
}

check() {
  python3 "$IOS/tools/release-check.py" ${TEST_PACK:+--test-pack} "${1:-$ARCHIVE/Products/Applications/Youmo.app}" \
    "$YOUMO_VERSION" "$YOUMO_BUILD"
}
# <package>
keep() {
  KEEP_TOOLS=$(xcodebuild -version | tr '\n' ' ') "$REPO/tools/keep-release.sh" ios "$YOUMO_VERSION" "$YOUMO_BUILD" "$1" "$ARCHIVE/dSYMs"
}
signed() { echo "$(git -C "$REPO" rev-parse HEAD) $(shasum -a 256 < "$IPA" | cut -d' ' -f1)"; }

case $what in
  archive)
    build
    archive CODE_SIGNING_ALLOWED=NO
    check
    keep "$ARCHIVE/Products/Applications/Youmo.app" ;;
  check) check "${2:-}" ;;
  sign)
    config "${2:-}"
    [ -n "$YOUMO_SOURCE_TAG" ] ||
      { echo "HEAD is not tagged $YOUMO_SOURCE_WANTED: this would be $YOUMO_VERSION ($YOUMO_BUILD); tag it if it is meant" >&2; exit 1; }
    build
    auth=(-allowProvisioningUpdates -authenticationKeyPath "$(conf API_KEY_PATH)" -authenticationKeyID "$(conf API_KEY_ID)"
      -authenticationKeyIssuerID "$(conf API_ISSUER_ID)")
    archive DEVELOPMENT_TEAM="$(conf TEAM_ID)" "${auth[@]}"
    check
    plutil -create xml1 "$OUT/export.plist"
    plutil -insert method -string app-store-connect "$OUT/export.plist"
    plutil -insert teamID -string "$(conf TEAM_ID)" "$OUT/export.plist"
    plutil -insert signingStyle -string automatic "$OUT/export.plist"
    plutil -insert manageAppVersionAndBuildNumber -bool NO "$OUT/export.plist"
    xcodebuild -exportArchive -archivePath "$ARCHIVE" -exportPath "$OUT" -exportOptionsPlist "$OUT/export.plist" "${auth[@]}"
    rm "$OUT/export.plist"
    check "$IPA"
    xcrun altool --validate-app "$IPA" --platform ios --api-key "$(conf API_KEY_ID)" \
      --api-issuer "$(conf API_ISSUER_ID)" --p8-file-path "$(conf API_KEY_PATH)"
    keep "$IPA"
    signed > "$SIGNED" ;;
  upload)
    config "${2:-}"
    [ -f "$IPA" ] && [ -f "$SIGNED" ] || { echo "no .ipa that passed release.sh sign" >&2; exit 1; }
    [ "$(signed)" = "$(cat "$SIGNED")" ] || { echo "not the .ipa signed at this commit: release.sh sign again" >&2; exit 1; }
    # an annotated tag's own line is not the commit's: the peeled one is
    git -C "$REPO" ls-remote origin "refs/tags/$YOUMO_SOURCE_WANTED" "refs/tags/$YOUMO_SOURCE_WANTED^{}" |
      grep -q "^$(git -C "$REPO" rev-parse HEAD)" ||
      { echo "$YOUMO_SOURCE_WANTED is not on origin at this commit: push it first, the app's source link leads there" >&2; exit 1; }
    xcrun altool --upload-package "$IPA" --platform ios --api-key "$(conf API_KEY_ID)" \
      --api-issuer "$(conf API_ISSUER_ID)" --p8-file-path "$(conf API_KEY_PATH)" ;;
  *) echo "usage: $0 [archive|check [<app>]|sign <config>|upload <config>]" >&2; exit 2 ;;
esac
