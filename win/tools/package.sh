#!/usr/bin/env bash
# The installer of the Windows port, from the commit checked out; prints its path. Needs NSIS (brew install makensis).
# A test version's (x.y.z-test.N) programs keep logs and can export them (the feature `diag`); a release's do not.
# VOICE=fake (stage-release.sh) is for trying, and in the package's name.
# With a text pack as it is published, a second one that has it in it.
#   win/tools/package.sh [x64|arm64] [<text pack>]
set -euo pipefail
arch=${1:-x64}
win=$(cd "$(dirname "$0")/.." && pwd)
# Windows 10 on ARM runs no x64 programs, which an ARM64X forwarder needs
case $arch in x64) is=AMD64 other=arm64 min=19044 ;; arm64) is=ARM64 other=x64 min=22000 ;; *) echo "x64|arm64" >&2; exit 2 ;; esac
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$win/Cargo.toml")
# as setup/src/version.rs has them: a release (x.y.z.1000) above each of its tests (x.y.z.N)
if [[ $version =~ ^([0-9]+\.[0-9]+\.[0-9]+)-test\.([0-9]+)$ ]] && ((BASH_REMATCH[2] < 1000)); then
    numbers=${BASH_REMATCH[1]}.${BASH_REMATCH[2]} diag=(-DDIAG)
elif [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    numbers=$version.1000 diag=()
else
    echo "$version: not x.y.z nor x.y.z-test.N (N < 1000)" >&2; exit 2
fi
files=$("$win/tools/stage-release.sh" "$arch")
mkdir -p "$win/target/package"
mb() { echo $(($1 / 1048576 + 1)); }
own=$(cat "$files"/* | wc -c)
# <its name's end> <the pack's bytes as it is mapped> <what more it is told>...
make() {
    local out=$win/target/package/youmo-win-$version-$arch${VOICE:+-$VOICE-voice}$1-setup.exe
    makensis -V2 -WX -INPUTCHARSET UTF8 "-DFILES=$files" "-DVERSION=$version" "-DNUMBERS=$numbers" "${diag[@]}" \
        "-DARCH=$is" "-DOTHER=$other" "-DMINBUILD=$min" "-DFILESMB=$(mb "$own")" "-DMEGABYTES=$(mb $((own + $2)))" \
        "${@:3}" "-DOUT=$out" "$win/setup/installer/youmo.nsi" >&2
    echo "$out"
}
make "" 0
if [ $# -gt 1 ]; then
    # as it was published, byte for byte: youmo-setup checks it again and writes it as the engine maps it
    pack=$(realpath "$2")
    read -r name mapped < <(cd "$win/../lib/engine-rs" && cargo run -q --release -p youmo-pack --example named -- "$pack")
    [ -n "$mapped" ]
    make -with-text "$mapped" "-DPACK=$pack" "-DPACKNAME=$name" "-DPACKMB=$(mb $((mapped + $(wc -c <"$pack"))))"
fi
