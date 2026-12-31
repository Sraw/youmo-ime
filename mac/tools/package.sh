#!/bin/bash
# The macOS installer, from the tree checked out: mac/build/package/youmo-mac-<version>-arm64.pkg, checked
# (check-package.py), its path and SHA-256 printed. It lays the two apps beside where they go, and mac/Installer/postinstall
# puts them in use. Nothing is installed here: look inside with pkgutil --expand-full.
#   mac/tools/package.sh --try <text pack> | --untried [--test <n> | --beta <n>] [--sign] [--built]
#   mac/tools/package.sh --notarise <package>
# --try: the package made is tried in a virtual Mac with that pack (try-package.py, which has what it needs), and one that
#   fails is not left. --untried: it is not, is for nobody else, and has that in its name.
# --test: <version>-test.<n>; --beta: <version>-beta.<n>, for users as a release is; neither: a release. n is under 500
#   (version.sh). The two for users have the voice (VOICE=real), and are signed or else --untried.
# --built: the two apps as mac/build has them already, which have to be of the same version.
# --sign: with the user's Developer ID certificates, for giving away; without it ad hoc, which macOS refuses once downloaded
#   by a browser. Which they are: --app-identity and --installer-identity, or YOUMO_APP_IDENTITY and
#   YOUMO_INSTALLER_IDENTITY; a name of `security find-identity -v`, or its hash.
# --notarise: a package signed and tried goes to Apple as it is, and Apple's ticket into it, without which macOS warns of
#   one downloaded. Where Apple refuses, what it found is said and the package left alone. --notary-profile or
#   YOUMO_NOTARY_PROFILE, as named to `xcrun notarytool store-credentials`; --notary-keychain or YOUMO_NOTARY_KEYCHAIN
#   where that was given a keychain.
# The certificates' names are a person's: none is printed, and none belongs in this repository.
# ENGINE_DATA: as mac/tools/build.sh.
set -euo pipefail
MAC=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "$MAC/.." && pwd)
FROM=$MAC/Installer
OUT=$MAC/build/package
ID=io.github.sraw.youmo.pkg
usage() { sed -n '5,6p' "$0" >&2; exit 2; }
refuse() { echo "$1" >&2; exit 1; }

export TEST= BETA=
given=("$@")
sign='' notarise='' built='' pack='' untried=''
app=${YOUMO_APP_IDENTITY:-} installer=${YOUMO_INSTALLER_IDENTITY:-}
profile=${YOUMO_NOTARY_PROFILE:-} keychain=${YOUMO_NOTARY_KEYCHAIN:-}
while [ $# -gt 0 ]; do
  case $1 in
    --sign) sign=1; shift; continue ;;
    --built) built=1; shift; continue ;;
    --untried) untried=1; shift; continue ;;
  esac
  [ $# -ge 2 ] || usage
  case $1 in
    --test | --beta)
      [[ $2 =~ ^[1-9][0-9]{0,2}$ && $2 -lt 500 ]] || refuse "$1 takes a number from 1 to 499"
      if [ "$1" = --test ]; then TEST=$2; else BETA=$2; fi ;;
    --try) pack=$2 ;;
    --app-identity) app=$2 ;;
    --installer-identity) installer=$2 ;;
    --notarise) notarise=$2 ;;
    --notary-profile) profile=$2 ;;
    --notary-keychain) keychain=$2 ;;
    *) usage ;;
  esac
  shift 2
done

# <name (team)>: all it may be called by, the longest first
names=()
person() { local team=${1##*(}; names+=("$1" "${1% (*}" "${team%)}"); }
# <command>...: sets said to what it says, without the names
hears() {
  local code=0 name
  said=$("$@" 2>&1) || code=$?
  for name in ${names[@]+"${names[@]}"}; do said=${said//"$name"/<certificate>}; done
  return $code
}
quietly() { hears "$@" || refuse "$said"; }

if [ -n "$notarise" ]; then
  for one in "${given[@]}"; do
    case $one in --notarise | --notary-*) ;; --*) refuse "--notarise takes a package as it is: no $one with it" ;; esac
  done
  [ -f "$notarise" ] || refuse "no package at $notarise"
  [[ $notarise != *-untried.pkg ]] || refuse "it was not tried in a virtual Mac, and is for nobody else"
  [ -n "$profile" ] || refuse "--notarise needs --notary-profile or YOUMO_NOTARY_PROFILE: xcrun notarytool store-credentials makes one"
  while IFS= read -r line; do
    [[ $line =~ Developer\ ID\ Installer:\ (.*\ \([A-Z0-9]+\))$ ]] && person "${BASH_REMATCH[1]}"
  done < <(pkgutil --check-signature "$notarise" 2>/dev/null)
  [ ${#names[@]} -gt 0 ] || refuse "not signed with a Developer ID, and Apple takes no other: --sign"
  login=(--keychain-profile "$profile" ${keychain:+--keychain "$keychain"})
  aside=$(mktemp -d "$(dirname "$notarise")/notarise.XXXXXX")
  trap 'rm -rf "$aside"' EXIT
  to=$aside/${notarise##*/}
  cp "$notarise" "$to"
  # notarytool ends well where Apple refused too
  if ! hears xcrun notarytool submit "$to" "${login[@]}" --wait || [[ $said != *"status: Accepted"* ]]; then
    echo "$said" >&2
    id=
    [[ $said =~ id:\ ([0-9a-f-]{36}) ]] && id=${BASH_REMATCH[1]}
    [[ $said == *"status: Invalid"* || $said == *"status: Rejected"* ]] ||
      refuse "no answer of Apple's${id:+ to $id, which it may still take: xcrun notarytool info}; the package is as it was"
    hears xcrun notarytool log "$id" "${login[@]}" || true
    echo "$said" >&2
    refuse "Apple did not take it; the package is as it was"
  fi
  quietly xcrun stapler staple "$to"
  quietly xcrun stapler validate "$to"
  quietly spctl --assess --type install --verbose=2 "$to"
  [[ $said == *"source=Notarized Developer ID"* ]] || refuse "$said"
  mv "$to" "$notarise"
  (cd "$(dirname "$notarise")" && shasum -a 256 "${notarise##*/}")
  echo "$notarise"
  exit
fi
[ -n "$pack" ] || [ -n "$untried" ] || refuse "give --try <text pack>, or --untried for one that nobody else gets"
if [ -n "$pack" ]; then
  [ -f "$pack" ] || refuse "no text pack at $pack"
  [ -f "${YOUMO_VM:-}/guest.pw" ] || refuse "--try needs YOUMO_VM: see mac/tools/try-package.py"
fi

for_users="for users, with the voice: VOICE=real"
if [ -z "$TEST" ]; then
  [ -n "$sign" ] || [ -n "$untried" ] || refuse "for users, signed: --sign, or --untried"
  [ -n "$built" ] || [ "${VOICE:-}" = real ] || refuse "$for_users"
fi

# <kind> <name or hash> <option> <variable>: sets hash and name to the certificate's
certificate() {
  local line found=0 of
  [ -n "$2" ] || refuse "--sign needs a $1 certificate: give $3 or $4"
  while IFS= read -r line; do
    [[ $line =~ ^\ *[0-9]+\)\ ([0-9A-F]{40})\ \"(.*)\" ]] || continue
    of=${BASH_REMATCH[2]}
    [[ $of == "$1: "* ]] || continue
    if [ "$2" = "${BASH_REMATCH[1]}" ] || [ "$2" = "$of" ]; then hash=${BASH_REMATCH[1]} name=$of; found=1; fi
  done < <(security find-identity -v)
  [ $found = 1 ] || refuse "the keychain has no valid $1 certificate by the name or hash given ($3, $4), or not its private key"
}
hash='' name=''
if [ -n "$sign" ]; then
  certificate "Developer ID Application" "$app" --app-identity YOUMO_APP_IDENTITY
  app=$hash
  person "${name#*: }"
  certificate "Developer ID Installer" "$installer" --installer-identity YOUMO_INSTALLER_IDENTITY
  installer=$hash
  person "${name#*: }"
fi

[ -n "$built" ] || for part in rust app settings; do "$MAC/tools/build.sh" $part >&2; done
# made-up words; one that recognizes has what tells speech from silence
[ -n "$untried" ] || [ ! -e "$MAC/build/幽默输入法.app/Contents/MacOS/youmo-voice" ] ||
  [ -e "$MAC/build/幽默输入法.app/Contents/Resources/silero_vad.ort" ] || refuse "built with VOICE=fake: --untried alone"
. "$MAC/tools/version.sh"
[ -n "$TEST" ] || [ -e "$MAC/build/幽默输入法.app/Contents/Resources/silero_vad.ort" ] || refuse "$for_users"

# all but the packages of other runs
clean() { rm -rf "$OUT/new" "$OUT/scripts" "$OUT/pages" "$OUT/parts" "$OUT/parts.plist" "$OUT/distribution.xml" "$OUT/unchecked"; }
clean
trap clean EXIT
mkdir -p "$OUT/new" "$OUT/scripts" "$OUT/pages" "$OUT/parts" "$OUT/unchecked"
for one in 幽默输入法 幽默输入法设置; do
  info=$MAC/build/$one.app/Contents/Info.plist
  [ "$(plutil -extract YoumoVersion raw "$info")" = "$YOUMO_SHOWN" ] || refuse "$one.app in mac/build is not $YOUMO_SHOWN: build it"
  # without the attributes macOS leaves on files, which would be files of their own in the package
  ditto --norsrc --noextattr --noqtn --noacl "$MAC/build/$one.app" "$OUT/new/$one.app"
done
"$MAC/tools/build.sh" scripts "$OUT/scripts"
if [ -n "$sign" ]; then
  # an app's own signature is over those of the programs in it; each keeps what the build let it do
  for one in "$OUT/scripts/place" "$OUT/new"/*.app/Contents/MacOS/* "$OUT/new"/*.app; do
    quietly codesign --force --options runtime --preserve-metadata=entitlements --timestamp --sign "$app" "$one"
  done
else
  codesign --force --options runtime --sign - "$OUT/scripts/place" 2>/dev/null
fi

fill() { sed -e "s/@SHOWN@/$YOUMO_SHOWN/g" -e "s/@NUMBERS@/$YOUMO_NUMBERS/g" -e "s/@LEAST@/$YOUMO_LEAST_MACOS/g" -e "s/@ID@/$ID/g" "$1"; }
for one in "$FROM"/*.lproj/*; do
  to=$OUT/pages/${one#"$FROM/"}
  mkdir -p "$(dirname "$to")"
  fill "$one" > "$to"
done
fill "$FROM/distribution.xml" > "$OUT/distribution.xml"
# the same tree gives the same payload
chmod -R u=rwX,go=rX "$OUT/new" "$OUT/scripts" "$OUT/pages"
find "$OUT/new" "$OUT/scripts" "$OUT/pages" -exec touch -h -t "$(date -r "$YOUMO_COMMIT_TIME" +%Y%m%d%H%M.%S)" {} +

pkgbuild --analyze --root "$OUT/new" "$OUT/parts.plist" >&2
# where the package says, never where the user, or a build of this machine, has an app of the same name
for i in 0 1; do
  plutil -replace "$i.BundleIsRelocatable" -bool NO "$OUT/parts.plist"
  plutil -replace "$i.BundleIsVersionChecked" -bool NO "$OUT/parts.plist"
done
pkgbuild --root "$OUT/new" --component-plist "$OUT/parts.plist" --install-location "/Library/Application Support/Youmo/new" \
  --scripts "$OUT/scripts" --identifier "$ID" --version "$YOUMO_NUMBERS" --ownership recommended \
  --min-os-version "$YOUMO_LEAST_MACOS" --compression latest "$OUT/parts/youmo.pkg" >&2
# in $OUT itself only once it is good, and by its own name only once it is tried
name=youmo-mac-$YOUMO_SHOWN-arm64
to=$OUT/unchecked/$name-untried.pkg
productbuild --distribution "$OUT/distribution.xml" --resources "$OUT/pages" --package-path "$OUT/parts" "$OUT/unchecked/unsigned.pkg" >&2
if [ -n "$sign" ]; then
  quietly productsign --timestamp --sign "$installer" "$OUT/unchecked/unsigned.pkg" "$to"
else
  mv "$OUT/unchecked/unsigned.pkg" "$to"
fi
python3 "$MAC/tools/check-package.py" "$to" "$YOUMO_SHOWN" "$YOUMO_NUMBERS" "$YOUMO_LEAST_MACOS" ${sign:+--signed} >&2
[ -z "$pack" ] || python3 "$MAC/tools/try-package.py" "$to" "$pack" >&2 || refuse "it failed in the virtual Mac"
[ -n "$pack" ] || name=$name-untried
mv "$to" "$OUT/$name.pkg"
to=$OUT/$name.pkg
(cd "$OUT" && shasum -a 256 "${to##*/}")
[ -n "$pack" ] || echo "not tried in a virtual Mac: for nobody else" >&2
echo "$to"
