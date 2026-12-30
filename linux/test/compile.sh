#!/usr/bin/env bash
# The engine, the addon and the settings program compiled in the deb12 container from this checkout, as <results>/built.tar: a tree of files as
# the packages will put them, the addon's place apart, which is each system's own.
#   compile.sh <results>          CHECK=1: clippy and the unit tests too, on Linux; PACKAGES=1: <results>/packages too
# ENGINE_DATA: where `./gradlew :app:assembleDebug` made what the engine has beside the text pack (default this
# checkout's app/build/generated). PACK=<text pack>: put into the volume, for the tests to type with; once.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
top=$(cd "$here/../.." && pwd)
out=$1
mkdir -p "$out"
box=$here/box.sh
# the server has other work
jobs=1 memory=4g
[ "${YOUMO_LINUX_HOST:-}" != vm ] || jobs="" memory=7g
if [ -n "${PACK:-}" ]; then
  CACHE=rw "$box" run deb12 900 sh -c 'mkdir -p /cache/target/pack && cat >/cache/target/pack/text.youmopack' <"$PACK"
fi
share=$(mktemp -d)
trap 'rm -rf "$share"' EXIT
mkdir "$share/share"
for name in emoji chaizi charinfo charlevels opencc auxcode; do
  cp "${ENGINE_DATA:-$top/app/build/generated}/engine-$name/engine/"*.data "$share/share/" ||
    { echo "./gradlew :app:assembleDebug makes it, or set ENGINE_DATA" >&2; exit 1; }
done
cp "$top/app/src/main/host-assets/pkgdata/unicode/charselectdata" "$top/app/src/main/res/raw/"builtin_theme_*.theme \
  "$share/share/"
# what the crates read outside their own folders
read=(app/packs.properties app/pack-keys app/src/main/host-assets/pkgdata app/src/main/res/raw
  app/src/main/res/values-zh-rCN/strings.xml app/src/main/res/mipmap-{m,h,xh,xxxh}dpi/ic_launcher.png app/licenses LICENSE
  desktop/settings win/Cargo.toml win/common
  lib/keyboard-scene/src/commonMain/layouts lib/keyboard-scene/src/commonMain/themes)
# cargo goes by the times: all are of now, or what another checkout left there, compiled later than a file here was
# written, would go into these programs
work=/work/$(basename "$top")
seconds=3000
[ -z "${PACKAGES:-}" ] || seconds=6000
# two at once and last in line for the disk: a link's writes held up all else on that machine
COPYFILE_DISABLE=1 tar --no-xattrs --exclude target --exclude lib/engine-rs/parity --exclude 'lib/engine-rs/*.png' \
  -cf - -C "$top" lib/engine-rs linux "${read[@]}" -C "$share" share |
  CACHE=rw MEMORY=$memory "$box" run deb12 "$seconds" bash -c "
    mkdir -p $work /out && cd $work && tar -xmf - && CHECK=${CHECK:-} PACKAGES=${PACKAGES:-} ${jobs:+CARGO_BUILD_JOBS=$jobs} ionice -c3 nice -n 19 linux/test/make.sh /out >/out/said 2>&1 || echo failed >>/out/said
    tar -C /out -cf - ." | tar -C "$out" -xf -
cat "$out/said"
! tail -1 "$out/said" | grep -qx failed
