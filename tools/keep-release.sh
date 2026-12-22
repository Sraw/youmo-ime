#!/bin/sh
# A release build's package with what reads its crash reports, in one place: releases/<platform>-<version>-<build>/ holds the
# package, symbols/, commit.txt and SHA256SUMS. They cannot be made again later: another build's addresses are others.
#   keep-release.sh <platform> <version> <build> <package> <symbols>...
# <symbols>: files and directories; a .zip is unpacked. Each must be there, and the engine's library among them with its
# line tables, else this fails and says which is missing.
# YOUMO_RELEASES: where instead of the repo's releases/ (git-ignored, gone with a worktree). KEEP_TOOLS: a line for commit.txt.
set -eu
repo=$(cd "$(dirname "$0")/.." && pwd)
[ $# -ge 5 ] || { echo "keep-release.sh <platform> <version> <build> <package> <symbols>..." >&2; exit 2; }
to=${YOUMO_RELEASES:-$repo/releases}/$1-$2-$3
package=$4
shift 4
missing=
for file in "$package" "$@"; do
  [ -e "$file" ] || missing="$missing
  $file"
done
[ -z "$missing" ] || { echo "SYMBOLS MISSING, this build's crash reports could not be read:$missing" >&2; exit 1; }
rm -rf "$to"
mkdir -p "$to/symbols"
# a clone where the file system has them (APFS)
copy() { cp -cR "$1" "$2" 2>/dev/null || cp -R "$1" "$2"; }
copy "$package" "$to/"
for file; do
  case $file in
    *.zip) unzip -q "$file" -d "$to/symbols" ;;
    *) copy "$file" "$to/symbols/" ;;
  esac
done
# DWARF names the engine's source files only where the release profile's line tables are in it
engine=$(find "$to/symbols" -type f \( -name 'libyoumo_engine_ffi*' -o -name 'libyoumo_ohos*' -o -path '*YoumoKeyboard*/DWARF/*' \))
[ -n "$engine" ] || { echo "SYMBOLS MISSING: the engine's library is not among them ($to/symbols)" >&2; exit 1; }
for file in $engine; do
  { LC_ALL=C grep -qa 'debug_line' "$file" && LC_ALL=C grep -qa '/youmo/lib/engine-rs' "$file"; } ||
    { echo "SYMBOLS MISSING: no lines of the engine's Rust in $file" >&2; exit 1; }
done
{
  echo "commit $(git -C "$repo" rev-parse HEAD)$([ -z "$(git -C "$repo" status --porcelain)" ] || echo ' with uncommitted changes')"
  sed -n 's/^channel = "\(.*\)"/Rust \1/p' "$repo/lib/engine-rs/rust-toolchain.toml"
  echo "${KEEP_TOOLS:-}"
} > "$to/commit.txt"
(cd "$to" && find . -type f ! -name SHA256SUMS | sort | tr '\n' '\0' | xargs -0 shasum -a 256 > SHA256SUMS)
echo "kept with its symbols: $to ($(du -sh "$to" | cut -f1 | tr -d ' '))"
