# Sourced by build-ort.sh and build-voice.sh: the tools that compile for Windows x64 on a Mac or Linux, and where the work is.
# shellcheck shell=bash
win=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
repo=$(cd "$win/.." && pwd)
# onnxruntime's official builds send usage records to Microsoft unless told not to
export ORT_DISABLE_TELEMETRY=1
work=$win/target/voice-native
# shellcheck source=win/tools/voice/sources.sh
. "$win/tools/voice/sources.sh"
jobs=${JOBS:-6}
cmake=${CMAKE:-$(command ls -d "${ANDROID_HOME:-$HOME/Library/Android/sdk}"/cmake/*/bin/cmake 2>/dev/null | tail -1)}
[ -x "$cmake" ] || { echo "no cmake: set CMAKE" >&2; exit 1; }
export XWIN=${XWIN:-$([ "$(uname)" = Darwin ] && echo "$HOME/Library/Caches" || echo "$HOME/.cache")/cargo-xwin/xwin}
[ -d "$XWIN/sdk/include" ] || { echo "no $XWIN: build win/ once, or set XWIN" >&2; exit 1; }
# only these tools: what Homebrew has must not change the result
PATH="$(dirname "$cmake"):/usr/bin:/bin:/usr/sbin:/sbin"
export PATH
mkdir -p "$work"
# no build info of this repository's git commit in it
export GIT_CEILING_DIRECTORIES=$work

fetch() { # <url> <sha256> <file>
  [ -f "$3" ] || curl -fsSL --retry 3 -o "$3" "$1"
  echo "$2  $3" | shasum -a 256 -c -s || { mv -f "$3" "$3.bad"; echo "$1: not the pinned SHA-256" >&2; exit 1; }
}
# a folder to unpack into, empty
fresh() { rm -rf "${work:?}/$1"; mkdir -p "${work:?}/$1"; }

if [ -z "${LLVM:-}" ]; then
  LLVM=$work/llvm/bin
  if [ ! -d "$LLVM" ]; then
    case $(uname -sm) in
      'Darwin arm64') name=LLVM-22.1.0-macOS-ARM64 sum=cd5e615f4dab23d0239359cd343202c5f6ceeaf072c245a3c685d73afac09646 ;;
      'Linux x86_64') name=LLVM-22.1.0-Linux-X64 sum=8d662e425e46c48b45f5f970770b5e37f323607c8c2cbc371593fc9c4ba1e7b3 ;;
      *) echo "no LLVM pinned for $(uname -sm): set LLVM" >&2; exit 1 ;;
    esac
    fetch "https://github.com/llvm/llvm-project/releases/download/llvmorg-22.1.0/$name.tar.xz" $sum "$work/llvm.tar.xz"
    fresh llvm.part
    tools=()
    for tool in clang clang-22 clang-cl lld lld-link llvm-ar llvm-lib llvm-ml llvm-mt llvm-rc llvm-readobj; do
      tools+=("$name/bin/$tool")
    done
    tar xJf "$work/llvm.tar.xz" -C "$work/llvm.part" --strip-components 1 "${tools[@]}" "$name/lib/clang/22/include"
    mv "$work/llvm.part" "$work/llvm"
    rm "${work:?}/llvm.tar.xz"
  fi
fi
export LLVM

# what stopped a build, out of its log: a name with "error" in it, as warnings quote them, is none
why() {
  grep -a -E -B2 -A6 '^FAILED:|(^|[ :])([Ff]atal )?[Ee]rror( [A-Z]+[0-9]+)?:|CMake Error|Killed|Segmentation' "$1" | cut -c1-400 | head -120 >&2 || true
  echo "the end of $1:" >&2
  tail -5 "$1" | cut -c1-400 >&2
}
flags="/clang:-ffile-prefix-map=$repo=/youmo /clang:-ffile-prefix-map=$HOME=/build"
# <name> <source> [flag]...
configure() {
  local name=$1 source=$2
  shift 2
  CFLAGS="$flags" CXXFLAGS="$flags ${more:-}" "$cmake" -G Ninja -S "$source" -B "$work/$name" \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_TOOLCHAIN_FILE="$win/tools/voice/windows.cmake" -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
    "$@" >"$work/$name.log" 2>&1 || { why "$work/$name.log"; exit 1; }
}
# <name> <target>
compile() {
  nice "$cmake" --build "$work/$1" --target "$2" -j "$jobs" >"$work/$1.log" 2>&1 ||
    { why "$work/$1.log"; exit 1; }
}
