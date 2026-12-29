#!/bin/bash
# The App Store build: the engine, the data and the text pack made, an archive in the Release configuration without the
# tests' hooks, and checked (release-check.py). Nothing is signed or sent unless asked.
#   ios/tools/release.sh                    the archive unsigned: ios/build/release/Youmo.xcarchive
#   ios/tools/release.sh check [<app>]      the checks alone, of that archive's app, another or an .ipa
#   ios/tools/release.sh sign <config>      archived again, exported signed to ios/build/release/Youmo.ipa, checked; nothing asked of Apple
#   ios/tools/release.sh profiles <config>  sign's provisioning profiles made or renewed with the account, where sign finds none
#   ios/tools/release.sh validate <config>  that .ipa validated by Apple
#   ios/tools/release.sh upload <config>    that .ipa sent to App Store Connect: the one signed at this very commit
# profiles, and it may be validate, leave an upload in App Store Connect that awaits its file, though they send none:
# Xcode makes it as soon as it is given the account's key.
# sign wants HEAD tagged ios-v<x.y.z>-<build>: the app names the source it was made from by it, as the LGPL asks. upload
# wants that tag on GitHub (origin) as well.
# Both archives are kept with their dSYMs, the engine's Rust in them by file and line (tools/keep-release.sh).
# <config>: a file with the lines TEAM_ID=, API_KEY_ID=, API_ISSUER_ID= and API_KEY_PATH= (the .p8's absolute path), both
# outside the repo and read by their owner alone (mode 600). It is read here and never printed. Beside it distribution.cer
# and distribution.key (PEM): the Apple Distribution certificate signed with, through a keychain made for the run.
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
# the commit, the SHA-256 and the tag of the .ipa that passed sign's checks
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
  COMMIT=$(git -C "$REPO" rev-parse HEAD)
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
    :app:compileCharInfo :app:compileCharLevels :app:compileOpenccData)
  TEXT_PACK=$(pack)
  export TEXT_PACK
  unset ENGINE_FILES ENGINE_DATA
  "$IOS/tools/build.sh" rust
  "$IOS/tools/build.sh" project
  for name in charlevels opencc-s2tw; do
    [ -f "$IOS/build/engine/$name.data" ] || { echo "no $name.data" >&2; exit 1; }
  done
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
  local app=${1:-$ARCHIVE/Products/Applications/Youmo.app}
  RELEASE_TEAM=${TEAM:-} python3 "$IOS/tools/release-check.py" ${TEST_PACK:+--test-pack} "$app" "$YOUMO_VERSION" "$YOUMO_BUILD"
  "$REPO/tools/check-sealed.sh" out "$app"
}
# <package> [-unsigned]
keep() {
  KEEP_TOOLS=$(xcodebuild -version | tr '\n' ' ') "$REPO/tools/keep-release.sh" ios "$YOUMO_VERSION" "$YOUMO_BUILD${2:-}" "$1" "$ARCHIVE/dSYMs"
}
# <bundle in the app> <its entitlements in ios/>: an ad hoc signature with them, from which the export takes what to sign for
entitle() {
  local bundle=$ARCHIVE/Products/Applications/Youmo.app/$1 plist=$OUT/entitlements.plist
  sed "s/\$(YOUMO_APP_GROUP)/$(plutil -extract YoumoAppGroup raw "$bundle/Info.plist")/" "$IOS/$2" > "$plist"
  codesign --force --sign - --entitlements "$plist" --generate-entitlement-der "$bundle"
  rm "$plist"
}

# an SSH session's login keychain is locked, and Xcode would make another certificate where it sees none: the account's
# distribution certificate in a keychain of this run, first in the search list till the end
keychain() {
  local dir name listed password
  dir=$(cd "$(dirname "$CONFIG")" && pwd)
  for name in distribution.cer distribution.key; do
    [ -f "$dir/$name" ] || { echo "no $name beside the config" >&2; exit 1; }
  done
  private "$dir/distribution.key" "distribution.key"
  # the user's search list, put back at the end: unread, it would be put back empty, without the login keychain
  listed=$(security list-keychains -d user) && [ -n "$listed" ] ||
    { echo "the keychain search list cannot be read: nothing signed" >&2; exit 1; }
  KEYCHAINS=()
  while IFS= read -r name; do
    name=${name#*\"} name=${name%\"*}
    case $name in
      # one that a run killed outright left
      */youmo-ios.keychain-db) security delete-keychain "$name" 2>/dev/null || true; rm -f "$name"
        rmdir "$(dirname "$name")" 2>/dev/null || true ;;
      *) KEYCHAINS+=("$name") ;;
    esac
  done <<< "$listed"
  password=$(openssl rand -hex 16)
  [ -n "$password" ] || { echo "no password for the keychain" >&2; exit 1; }
  KEYCHAIN_DIR=$(mktemp -d)
  KEYCHAIN=$KEYCHAIN_DIR/youmo-ios.keychain-db
  trap keychain_gone EXIT
  security create-keychain -p "$password" "$KEYCHAIN"
  security set-keychain-settings -lut 7200 "$KEYCHAIN"
  security unlock-keychain -p "$password" "$KEYCHAIN"
  security import "$dir/distribution.key" -k "$KEYCHAIN" -t priv -T /usr/bin/codesign -T /usr/bin/security >/dev/null
  security import "$dir/distribution.cer" -k "$KEYCHAIN" -t cert >/dev/null
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$KEYCHAIN" >/dev/null
  security list-keychains -d user -s "$KEYCHAIN" ${KEYCHAINS[@]+"${KEYCHAINS[@]}"}
  security find-identity -v -p codesigning "$KEYCHAIN" | grep -q Distribution ||
    { echo "distribution.cer and its key are no valid signing identity" >&2; exit 1; }
}
# at the end, whatever failed: the key first, then the search list
keychain_gone() {
  set +e
  security delete-keychain "$KEYCHAIN" 2>/dev/null
  rm -rf "$KEYCHAIN_DIR"
  security list-keychains -d user -s ${KEYCHAINS[@]+"${KEYCHAINS[@]}"} ||
    echo "the keychain search list was not put back; it was: ${KEYCHAINS[*]-}" >&2
}
# [@]: the account, or nothing: the profiles kept on this Mac then
export_ipa() {
  plutil -create xml1 "$OUT/export.plist"
  plutil -insert method -string app-store-connect "$OUT/export.plist"
  plutil -insert teamID -string "$(conf TEAM_ID)" "$OUT/export.plist"
  plutil -insert signingStyle -string automatic "$OUT/export.plist"
  plutil -insert manageAppVersionAndBuildNumber -bool NO "$OUT/export.plist"
  local xcodebuild
  xcodebuild=$(command -v xcodebuild)
  # the system's rsync runs the PATH's first one as its other end, and Homebrew's does not know its options (Copy failed)
  PATH=/usr/bin:$PATH "$xcodebuild" -exportArchive -archivePath "$ARCHIVE" -exportPath "$OUT" \
    -exportOptionsPlist "$OUT/export.plist" "$@"
  rm "$OUT/export.plist"
}
# the .ipa sign made at this commit, for the tag this build number asks for
made_here() {
  [ -f "$IPA" ] && [ -f "$SIGNED" ] || { echo "no .ipa that passed release.sh sign" >&2; exit 1; }
  [ "$(signed)" = "$(cat "$SIGNED")" ] ||
    { echo "not the .ipa signed at this commit as $YOUMO_SOURCE_WANTED: release.sh sign again" >&2; exit 1; }
}
signed() { echo "$COMMIT $(shasum -a 256 < "$IPA" | cut -d' ' -f1) $YOUMO_SOURCE_WANTED"; }
# the source is still what sign began with, after a build that takes minutes
unmoved() {
  [ "$(git -C "$REPO" rev-parse HEAD)" = "$COMMIT" ] && [ -z "$(git -C "$REPO" status --porcelain)" ] ||
    { echo "the source changed during the build: of which commit the .ipa is cannot be told; release.sh sign again" >&2; exit 1; }
}

case $what in
  archive)
    build
    archive CODE_SIGNING_ALLOWED=NO
    check
    keep "$ARCHIVE/Products/Applications/Youmo.app" -unsigned ;;
  check) check "${2:-}" ;;
  sign)
    config "${2:-}"
    [ -n "$YOUMO_SOURCE_TAG" ] ||
      { echo "HEAD is not tagged $YOUMO_SOURCE_WANTED: this would be $YOUMO_VERSION ($YOUMO_BUILD); tag it if it is meant" >&2; exit 1; }
    build
    # not signed for development, which wants a phone registered with the account
    archive CODE_SIGNING_ALLOWED=NO
    entitle PlugIns/YoumoKeyboard.appex Keyboard/YoumoKeyboard.entitlements
    entitle . App/Youmo.entitlements
    check
    unmoved
    keychain
    export_ipa
    TEAM=$(conf TEAM_ID)
    check "$IPA"
    unmoved
    keep "$IPA"
    signed > "$SIGNED" ;;
  profiles)
    config "${2:-}"
    [ -d "$ARCHIVE" ] || { echo "no archive: release.sh sign makes one before it looks for the profiles" >&2; exit 1; }
    keychain
    rm -f "$IPA" "$SIGNED"
    export_ipa -allowProvisioningUpdates -authenticationKeyPath "$(conf API_KEY_PATH)" \
      -authenticationKeyID "$(conf API_KEY_ID)" -authenticationKeyIssuerID "$(conf API_ISSUER_ID)"
    rm -f "$IPA" ;;
  validate)
    config "${2:-}"
    made_here
    xcrun altool --validate-app "$IPA" --platform ios --api-key "$(conf API_KEY_ID)" \
      --api-issuer "$(conf API_ISSUER_ID)" --p8-file-path "$(conf API_KEY_PATH)" ;;
  upload)
    config "${2:-}"
    made_here
    # an annotated tag's own line is not the commit's: the peeled one is
    git -C "$REPO" ls-remote origin "refs/tags/$YOUMO_SOURCE_WANTED" "refs/tags/$YOUMO_SOURCE_WANTED^{}" |
      grep -q "^$COMMIT" ||
      { echo "$YOUMO_SOURCE_WANTED is not on origin at this commit: push it first, the app's source link leads there" >&2; exit 1; }
    xcrun altool --upload-package "$IPA" --platform ios --api-key "$(conf API_KEY_ID)" \
      --api-issuer "$(conf API_ISSUER_ID)" --p8-file-path "$(conf API_KEY_PATH)" ;;
  *) echo "usage: $0 [archive|check [<app>]|sign <config>|profiles <config>|validate <config>|upload <config>]" >&2; exit 2 ;;
esac
