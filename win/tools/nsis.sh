#!/usr/bin/env bash
# The makensis that packs the installer, as Homebrew makes it, where there is none of that version (Ubuntu has an older one):
# built from NSIS's source into <folder>, with the parts of an installer NSIS publishes beside it; prints its Bin folder.
# Needs a C++ compiler, python3 and zlib's headers.
#   win/tools/nsis.sh <folder, new or empty>
set -euo pipefail
version=3.13
mkdir -p "$1"
to=$(cd "$1" && pwd)
work=$to/work
mkdir "$work"
fetch() { # <url> <sha256> <file>
    curl -fsSL --retry 3 -o "$work/$3" "$1"
    echo "$2  $work/$3" | shasum -a 256 -c -s || { echo "$1: not the pinned SHA-256" >&2; exit 1; }
}
from=https://downloads.sourceforge.net/project/nsis/NSIS%203/$version
fetch "$from/nsis-$version-src.tar.bz2" a8ffe024602d46b6d766f9e1ce30c324ad2a24daeacd3efc2642d436a0c157ac source.tar.bz2
fetch "$from/nsis-$version.zip" ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8 parts.zip
# a wheel is a zip Python reads as it is, so no pip
fetch https://files.pythonhosted.org/packages/8e/43/d6285848e893c19682c06e92679dc1a07d37ff7ea148747b1df681ec496c/scons-4.11.1-py3-none-any.whl \
    454cef364348053422696e3d2ecb4fa593c96a624f955842eaaea64f95c8d11d scons.whl
tar xjf "$work/source.tar.bz2" -C "$work"
(cd "$work/nsis-$version-src" && PYTHONPATH=$work/scons.whl python3 -m SCons makensis VERSION=$version \
    NSIS_CONFIG_CONST_DATA_PATH=no SKIPMISC=all SKIPPLUGINS=all SKIPSTUBS=all SKIPUTILS=all) >"$work/log" 2>&1 ||
    { tail -20 "$work/log" >&2; exit 1; }
unzip -q "$work/parts.zip" -d "$work"
mv "$work/nsis-$version"/* "$to/"
# it looks for its parts in the folder above its own
cp "$work/nsis-$version-src/build/urelease/makensis/makensis" "$to/Bin/"
rm -rf "$work"
"$to/Bin/makensis" -VERSION >/dev/null
echo "$to/Bin"
