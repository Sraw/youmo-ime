#!/usr/bin/env bash
# The installer of the Windows port, from the commit checked out; prints its path. Needs NSIS (brew install makensis).
# A test version's (x.y.z-test.N) programs keep logs and can export them (the feature `diag`); a release's do not, nor a
# beta's (x.y.z-beta.N), which is made as a release is, with VOICE=real (stage-release.sh). Any other VOICE is in the
# package's name.
# With a text pack as it is published, a second one that has it in it.
# STAGED: the folder stage-release.sh made earlier, its programs signed since.
#   win/tools/package.sh [x64|arm64] [<text pack>]
set -euo pipefail
arch=${1:-x64}
win=$(cd "$(dirname "$0")/.." && pwd)
case $arch in x64) is=AMD64 ;; arm64) is=ARM64 ;; *) echo "x64|arm64" >&2; exit 2 ;; esac
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$win/Cargo.toml")
# as setup/src/version.rs has them: a release (x.y.z.1000) above its betas (x.y.z.(500 + N)), those above its tests (x.y.z.N)
if [[ $version =~ ^([0-9]+\.[0-9]+\.[0-9]+)-(test|beta)\.(0|[1-9][0-9]*)$ ]] && ((BASH_REMATCH[3] < 500)); then
    if [ "${BASH_REMATCH[2]}" = test ]; then
        numbers=${BASH_REMATCH[1]}.${BASH_REMATCH[3]} diag=(-DDIAG)
    else
        numbers=${BASH_REMATCH[1]}.$((500 + BASH_REMATCH[3])) diag=()
    fi
elif [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    numbers=$version.1000 diag=()
else
    echo "$version: not x.y.z, x.y.z-beta.N nor x.y.z-test.N (N < 500)" >&2; exit 2
fi
if [ "$arch" = x64 ] && [ ${#diag[@]} -eq 0 ] && [ "${VOICE:-}" != real ]; then
    echo "$version is for users: VOICE=real" >&2; exit 2
fi
voice=
[ "${VOICE:-}" = real ] || voice=-${VOICE:-no}-voice
files=${STAGED:-$("$win/tools/stage-release.sh" "$arch")}
mkdir -p "$win/target/package"
mb() { echo $(($1 / 1048576 + 1)); }
own=$(cat "$files"/* | wc -c)
# <its name's end> <the pack's bytes as it is mapped> <what more it is told>...
make() {
    local out=$win/target/package/youmo-win-$version-$arch$voice$1-setup.exe
    makensis -V2 -WX -INPUTCHARSET UTF8 "-DFILES=$files" "-DVERSION=$version" "-DNUMBERS=$numbers" "${diag[@]}" \
        "-DARCH=$is" "-DFILESMB=$(mb "$own")" "-DMEGABYTES=$(mb $((own + $2)))" \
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
