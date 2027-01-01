#!/bin/bash
# The onnxruntime of Windows' youmo-voice, into the folder given: of the same source and operators as HarmonyOS's
# (harmony/tools/build-ort.sh), static, without its event tracing. Run only where it has to be made anew: build-voice.sh
# takes the finished one by its checksums, which are then to be written there. From committed sources only.
#   win/tools/build-ort.sh <folder>    LLVM, XWIN, CMAKE, JOBS: as build-voice.sh has them
set -euo pipefail
[ $# = 1 ] || { sed -n '2,5p' "$0" >&2; exit 2; }
to=$1
python=$(command -v python3)
# shellcheck source=win/tools/voice/tools.sh
. "$(dirname "$0")/voice/tools.sh"

pin() { sed -n "s/^$1=//p" "$repo/harmony/tools/build-ort.sh"; }
version=$(pin version)
voice_sources >/dev/null
made=$(ort_sources)
# nothing of an earlier run
rm -rf "${work:?}/onnxruntime-$version" "${work:?}/ort" "${work:?}/uasm"

# Microsoft's assembler runs on Windows alone, and LLVM's does not know all of onnxruntime's assembly. What this one makes
# of it was held against ml64's own objects of the same files.
export UASM=$work/uasm
fetch https://codeload.github.com/Terraspace/UASM/legacy.tar.gz/77cb377e067a2078ed1dee9e15d24685771a7b98 \
  4dc8111a7b129da16746d858f101456672ca45b9cec12324adcb94df27779f91 "$work/uasm.tar.gz"
fresh uasm
fresh uasm.src
tar xzf "$work/uasm.tar.gz" -C "$work/uasm.src" --strip-components 1
(cd "$work/uasm.src" && make -f Makefile-Linux-Clang-64.mak CC=clang CFLAGS="-w -fwritable-strings") >"$work/uasm.log" 2>&1 ||
  { tail -20 "$work/uasm.log" >&2; exit 1; }
# it wants to be told of the wider registers, and lacks one directive, which only marks where a function's end begins
echo 'option evex:1' >"$UASM/evex.inc"
sed 's/^\( *\)\.beginepilog/\1; .beginepilog/' "$XWIN/sdk/include/shared/macamd64.inc" >"$UASM/macamd64.inc"
cp "$(find "$work/uasm.src" -type f -name uasm -perm -100 | head -1)" "$UASM/uasm"
rm -rf "${work:?}/uasm.src" "${work:?}/uasm.tar.gz"

source=$work/onnxruntime-$version
fetch "https://codeload.github.com/microsoft/onnxruntime/tar.gz/refs/tags/v$version" "$(pin sha256)" "$work/ort.tar.gz"
fresh ort.part
top=onnxruntime-$version
tar xzf "$work/ort.tar.gz" -C "$work/ort.part" --strip-components 1 --exclude "$top/onnxruntime/test" \
  "$top/cmake" "$top/include" "$top/onnxruntime" "$top/orttraining" "$top/tools" "$top/VERSION_NUMBER" "$top/LICENSE"
patch -s -p1 -d "$work/ort.part" <"$win/tools/voice/onnxruntime.patch"
mv "$work/ort.part" "$source"
rm "${work:?}/ort.tar.gz"
fetch "$(pin flatbuffers)" "$(pin flatbuffers_sha256)" "$work/flatbuffers.whl"
mkdir -p "$work/ort"
PYTHONPATH=$work/flatbuffers.whl PYTHONDONTWRITEBYTECODE=1 "$python" "$source/tools/ci_build/reduce_op_kernels.py" \
  "$repo/harmony/ort/operators.config" --cmake_build_dir "$work/ort" >"$work/reduce.log" 2>&1 ||
  { tail -20 "$work/reduce.log" >&2; exit 1; }
# exceptions stay: without them a damaged model ends the process instead of failing to open
more="-I$win/tools/voice/no-etw" configure ort "$source/cmake" --compile-no-warning-as-error \
  -DFETCHCONTENT_TRY_FIND_PACKAGE_MODE=NEVER -DPython_EXECUTABLE="$python" -DPython3_EXECUTABLE="$python" \
  -Donnxruntime_BUILD_SHARED_LIB=OFF -Donnxruntime_BUILD_UNIT_TESTS=OFF -Donnxruntime_MINIMAL_BUILD=ON \
  -Donnxruntime_REDUCED_OPS_BUILD=ON -Donnxruntime_ENABLE_REDUCED_OPERATOR_TYPE_SUPPORT=ON \
  -Donnxruntime_DISABLE_ML_OPS=ON -Donnxruntime_DISABLE_EXCEPTIONS=OFF -Donnxruntime_DISABLE_RTTI=OFF \
  -Donnxruntime_GENERATE_TEST_REPORTS=OFF -Donnxruntime_USE_TELEMETRY=OFF
compile ort all
mkdir -p "$to/include"
cp "$source"/include/onnxruntime/core/session/onnxruntime_*.h "$to/include/"
find "$work/ort" -name '*.lib' | sort >"$work/ort.rsp"
"$LLVM/llvm-lib" /nologo "/out:$to/onnxruntime.lib" "@$work/ort.rsp"
voice_sources >/dev/null
[ "$(ort_sources)" = "$made" ] || { echo "the sources changed meanwhile" >&2; exit 1; }
echo "to write into build-voice.sh: $made; $(ort_sums "$to")"
