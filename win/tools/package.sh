#!/usr/bin/env bash
# The installer of the Windows port, from the commit checked out; prints its path. Needs NSIS (brew install makensis).
#   win/tools/package.sh [x64|arm64]
set -euo pipefail
arch=${1:-x64}
win=$(cd "$(dirname "$0")/.." && pwd)
case $arch in x64) is=AMD64 other=arm64 ;; arm64) is=ARM64 other=x64 ;; *) echo "x64|arm64" >&2; exit 2 ;; esac
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$win/Cargo.toml")
numbers=$(sed -nE 's/^([0-9]+\.[0-9]+\.[0-9]+)(-test\.([0-9]+))?$/\1.\3/p' <<<"$version")
files=$("$win/tools/stage-release.sh" "$arch")
out=$win/target/package/youmo-win-$version-$arch-setup.exe
mkdir -p "$(dirname "$out")"
makensis -V2 -WX -INPUTCHARSET UTF8 "-DFILES=$files" "-DVERSION=$version" "-DNUMBERS=${numbers/%./.0}" \
    "-DARCH=$is" "-DOTHER=$other" "-DOUT=$out" "$win/setup/installer/youmo.nsi" >&2
echo "$out"
