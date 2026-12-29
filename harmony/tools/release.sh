#!/bin/sh
# The AppGallery build: the engine's data, the text pack the app carries and the libraries made, an .app packed in release mode, checked (release-check.sh) and
# kept with its symbols (tools/keep-release.sh). Nothing is signed unless asked, and nothing is sent.
#   harmony/tools/release.sh                  the .app unsigned: harmony/build/release/youmo-harmony-<version>-<code>-unsigned.app
#   harmony/tools/release.sh sign <config>    built anew and signed: harmony/build/release/youmo-harmony-<version>-<code>.app
#   harmony/tools/release.sh check <file>     the checks alone, of an .app or a HAP; a signed .app: release-check.sh --signed
# sign wants a commit and nothing beside it, tagged hm-v<version>-<code>: the app's source, as the LGPL asks. Push that tag before
# the .app is sent. Another upload of a version: version.sh write <n>, committed.
# <config>: a file with the lines KEYSTORE=, KEY_ALIAS=, PASSWORD_FILE= (the keystore's and the key's password, its one line),
# CERTIFICATE= and PROFILE= (AppGallery Connect's .cer and .p7b), absolute paths; it and what it names outside the repo, and all
# but the certificate and the profile read by their owner alone (mode 600). The password is typed at hap-sign-tool's prompt:
# never an argument, never printed. The paths of the four are hap-sign-tool's and python3's arguments, which `ps` shows to this
# machine's other users while it signs: the tool takes them no other way.
# The pack is `:app:packTextPack`'s, signed with the release key (specs/data-and-build.md#resource-packs), or the file RELEASE_TEXT_PACK
# names (not a GitHub release's, which is compressed): another pack than this version's, or one signed otherwise, is refused.
# DEVECO, YOUMO_ORT_DIR as for build-hap.sh; GRADLE: how Gradle is run (default ./gradlew); YOUMO_RELEASES as for keep-release.sh.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
deveco="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"
out="$here/../build/release"
what="${1:-app}"
stop() { echo "$1" >&2; exit 1; }

# <file> <what names it> [open]: outside the repo; its owner's alone, unless open
outside() {
  [ -f "$1" ] || stop "$2 names no file"
  case "$(cd "$(dirname "$1")" && pwd -P)/" in "$(cd "$repo" && pwd -P)"/*) stop "$2 is in the repo" ;; esac
  [ -n "${3:-}" ] || [ -z "$(find -L "$1" \( -perm -040 -o -perm -020 -o -perm -010 -o -perm -004 -o -perm -002 -o -perm -001 \))" ] ||
    stop "$2 is open to others: chmod 600"
}
conf() { sed -n "s/^$1=//p" "$config" | head -1; }

# HEAD is the tagged commit with nothing beside it: asked before the build and again after it, which takes minutes
committed() {
  [ -z "$(git -C "$repo" status --porcelain)" ] || stop "uncommitted changes: a release is of a commit"
  # git status says nothing of a file marked so, build-profile.json5 with a signing in it for one
  hidden="$(git -C "$repo" ls-files -v | LC_ALL=C sed -n 's/^[Sa-z] //p')"
  [ -z "$hidden" ] || stop "git is told not to look at $hidden: git update-index --no-skip-worktree --no-assume-unchanged"
  git -C "$repo" tag --points-at HEAD | grep -qxF "$tag" || stop "HEAD is not tagged $tag: tag it if it is meant"
}

build() {
  . "$repo/tools/rust.sh"
  # shellcheck disable=SC2046 # the pack's task, or none
  (cd "$repo" && ${GRADLE:-./gradlew} -Pcargo="$(command -v "$CARGO")" $([ -n "${RELEASE_TEXT_PACK:-}" ] || echo :app:packTextPack) :app:compileEmojiData :app:compileChaiziData :app:compileAuxCode \
    :app:compileCharInfo :app:compileCharLevels :app:compileOpenccData)
  text="$(sed -n 's/^text\.version=//p' "$repo/app/packs.properties")"
  export TEXT_PACK="${RELEASE_TEXT_PACK:-$repo/app/build/packs/youmo-text-v$text.youmopack}"
  # a debug build's, which build-hap.sh refuses by name; the signing is this script's, on the .app
  unset VOICE_PACK VOICE_CLIP UAT PASTEBOARD YOUMO_OHOS_FEATURES YOUMO_OHOS_PROFILE
  export BUILD_MODE=release YOUMO_OHOS_SIGNING="$out/none"
  # hvigor empties build/ as it likes: made once it is done
  rm -rf "$out" "$here/../.symbols" "$here/../build/outputs" "$here/../entry/build" "$here/../textpack/build"
  "$here/build-hap.sh"
  export DEVECO_SDK_HOME="$deveco/sdk"
  (cd "$here/.." && PATH="$deveco/tools/node/bin:$deveco/tools/ohpm/bin:$PATH" \
    "$deveco/tools/hvigor/bin/hvigorw" assembleApp --mode project -p product=default -p buildMode=release --no-daemon)
  set -- "$here"/../build/outputs/default/*-unsigned.app
  [ $# = 1 ] && [ -f "$1" ] || stop "hvigor made no unsigned .app in harmony/build/outputs/default"
  mkdir -p "$out"
  cp "$1" "$unsigned"
  "$here/release-check.sh" "$unsigned"
}

# <package> [-unsigned]: kept with the libraries as linked and ArkTS's source maps
keep() {
  KEEP_TOOLS="DevEco Studio $(plutil -extract CFBundleShortVersionString raw "$deveco/Info.plist"), SDK $(sed -n 's/.*"version": "\([0-9.]*\)".*/\1/p' "$deveco/sdk/default/sdk-pkg.json" | tail -1)" \
    "$repo/tools/keep-release.sh" harmony "$version" "$code${2:-}" "$1" "$here/../.symbols/libyoumo_ohos.so" \
    "$here/../.symbols/libyoumo_voice.so" "$here/../.symbols/libyoumo_ink.so" "$here/../entry/build/default/outputs/default/mapping/sourceMaps.map"
}

sign() {
  # the tool prompts a terminal alone, for the keystore's password and then the key's
  python3 - "$(conf PASSWORD_FILE)" "$deveco/jbr/Contents/Home/bin/java" -jar \
    "$deveco/sdk/default/openharmony/toolchains/lib/hap-sign-tool.jar" sign-app -mode localSign -signAlg SHA256withECDSA -pwdInputMode 1 \
    -keystoreFile "$(conf KEYSTORE)" -keyAlias "$(conf KEY_ALIAS)" -appCertFile "$(conf CERTIFICATE)" -profileFile "$(conf PROFILE)" \
    -inFile "$unsigned" -outFile "$1" <<'PY'
import os, pty, sys
password = open(sys.argv[1]).read().strip().encode()
pid, tty = pty.fork()
if pid == 0:
    os.execv(sys.argv[2], sys.argv[2:])
said, answered = b"", 0
while True:
    try:
        more = os.read(tty, 4096)
    except OSError:
        break
    if not more:
        break
    said += more
    asked = said.count(b"please input ")
    while answered < asked:
        os.write(tty, password + b"\n")
        answered += 1
status = os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])
sys.stdout.write(said.replace(password, b"<password>").decode(errors="replace")[-600:])
sys.exit(status)
PY
  [ -f "$1" ] || stop "hap-sign-tool signed nothing"
}

if [ "$what" = check ]; then
  exec "$here/release-check.sh" "${2:?usage: release.sh check <file>}"
fi
said="$("$here/version.sh")"
version="${said% *}" code="${said#* }"
tag="hm-v$version-$code"
unsigned="$out/youmo-harmony-$version-$code-unsigned.app"
case $what in
  app)
    build
    keep "$unsigned" -unsigned ;;
  sign)
    config="${2:?usage: release.sh sign <config>}"
    outside "$config" "the config"
    for name in KEYSTORE KEY_ALIAS PASSWORD_FILE CERTIFICATE PROFILE; do
      [ -n "$(conf $name)" ] || stop "$name is not in the config"
    done
    outside "$(conf KEYSTORE)" KEYSTORE
    outside "$(conf PASSWORD_FILE)" PASSWORD_FILE
    outside "$(conf CERTIFICATE)" CERTIFICATE open
    outside "$(conf PROFILE)" PROFILE open
    committed
    build
    committed
    signed="$out/youmo-harmony-$version-$code.app"
    sign "$signed"
    "$here/release-check.sh" --signed "$signed"
    keep "$signed"
    echo "push $tag before this is sent: the app names its source on GitHub" ;;
  *) echo "usage: $0 [app|sign <config>|check <file>]" >&2; exit 2 ;;
esac
