#!/bin/sh
# The two UAT builds `uat.py run --platform harmony --haps` installs, in dev/uat-out/harmony-haps: main/ with the text pack
# (and READ_PASTEBOARD, as a release declares it) and nopack/ without. TEXT_PACK as for build-hap.sh; not to give anyone.
set -e
cd "$(dirname "$0")/../.."
[ -n "${TEXT_PACK:-}" ] || { echo "set TEXT_PACK: the release's text pack" >&2; exit 1; }
out="$PWD/dev/uat-out/harmony-haps"
built=harmony/entry/build/default/outputs/default/entry-default-signed.hap
export UAT=1 PASTEBOARD=1 YOUMO_OHOS_PROFILE=agc-debug
rm -rf "$out"
mkdir -p "$out/main" "$out/nopack"
harmony/tools/build-hap.sh
cp "$built" "$out/main/"
cp harmony/textpack/build/default/outputs/default/textpack-default-signed.hsp "$out/main/"
(unset TEXT_PACK; harmony/tools/build-hap.sh)
cp "$built" "$out/nopack/"
echo "$out"
