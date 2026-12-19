#!/bin/sh
# onnxruntime for the handwriting and voice models on HarmonyOS arm64: a static library with only their operators
# (ort/operators.config), which build-ink.sh links into libyoumo_ink.so and build-voice.sh into libyoumo_voice.so. The
# version Android runs, so both read ink and speech the same. From a clean machine: DevEco Studio (its clang, cmake,
# ninja and Python) and the network; some 10 minutes. DEVECO as for build-hap.sh. YOUMO_ORT_DIR: where the result goes
# (default harmony/.ort, git-ignored), worth pointing at one directory from several worktrees. JOBS: compiles at once
# (default 6). YOUMO_ORT_KEEP=1 leaves the work directory (2 GB) when it is done.
set -e
version=1.32.0
sha256=8bb6dde72d89509b8c014a440bf113505d86af99e8f143da3de1a3feb8132561
# reduce_op_kernels.py imports it: a wheel is a zip Python reads as it is, so no pip
flatbuffers=https://files.pythonhosted.org/packages/py2.py3/f/flatbuffers/flatbuffers-25.9.23-py2.py3-none-any.whl
flatbuffers_sha256=255538574d6cb6d0a79a17ec8bc0d30985913b87513a01cce8bcdb6b4c44d0e2

here="$(cd "$(dirname "$0")" && pwd)"
ort="$here/../ort"
out="${YOUMO_ORT_DIR:-$here/../.ort}"
# what the result is made from: build-ink.sh refuses a library of another
key="$(cat "$here/build-ort.sh" "$ort/ohos.patch" "$ort/operators.config" | shasum -a 256 | cut -d' ' -f1)"
if [ "${1:-}" = --key ]; then echo "$key"; exit; fi
if [ "$(cat "$out/key" 2>/dev/null)" = "$key" ]; then echo "already built: $out/libonnxruntime.a"; exit; fi

deveco="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"
native="$deveco/sdk/default/openharmony/native"
python="$deveco/plugins/app-analyzer/lib/python/bin/python3"
for f in "$native/llvm/bin/clang" "$native/build-tools/cmake/bin/ninja" "$python"; do
  [ -x "$f" ] || { echo "no $f: install DevEco Studio, or set DEVECO to its Contents" >&2; exit 1; }
done
# only these tools: what Homebrew or the user has must not change the result
export PATH="$native/build-tools/cmake/bin:/usr/bin:/bin:/usr/sbin:/sbin"

mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$out/work"
# its build info names the git commit it finds: not this repository's, which would make each build another
export GIT_CEILING_DIRECTORIES="$out"
rm -rf "$work" "$out/key"
mkdir -p "$work/src" "$work/build"
fetch() { # <url> <sha256> <file>
  curl -fsSL --retry 3 -o "$3" "$1"
  echo "$2  $3" | shasum -a 256 -c -s || { echo "$1: not the pinned SHA-256" >&2; exit 1; }
}
fetch "https://codeload.github.com/microsoft/onnxruntime/tar.gz/refs/tags/v$version" "$sha256" "$work/src.tar.gz"
fetch "$flatbuffers" "$flatbuffers_sha256" "$work/flatbuffers.whl"
top="onnxruntime-$version"
tar xzf "$work/src.tar.gz" -C "$work/src" --strip-components 1 --exclude "$top/onnxruntime/test" \
  "$top/cmake" "$top/include" "$top/onnxruntime" "$top/orttraining" "$top/tools" "$top/VERSION_NUMBER" "$top/LICENSE"
rm "$work/src.tar.gz"
patch -s -p1 -d "$work/src" < "$ort/ohos.patch"

PYTHONPATH="$work/flatbuffers.whl" PYTHONDONTWRITEBYTECODE=1 "$python" "$work/src/tools/ci_build/reduce_op_kernels.py" \
  "$ort/operators.config" --cmake_build_dir "$work/build"
# __FILE__ is in its messages: the prefix map keeps this machine's paths out of the app
flags="-D__OHOS__ -Wno-error -ffile-prefix-map=$work=."
# exceptions stay: without them a damaged model aborts the keyboard instead of failing to open
# onnxruntime's own dependencies are fetched by cmake, each held to the SHA-1 in the pinned source's cmake/deps.txt
cmake -G Ninja -S "$work/src/cmake" -B "$work/build" --compile-no-warning-as-error \
  -DCMAKE_TOOLCHAIN_FILE="$native/build/cmake/ohos.toolchain.cmake" -DOHOS_ARCH=arm64-v8a -DOHOS_STL=c++_static \
  -DCMAKE_BUILD_TYPE=MinSizeRel -DCMAKE_C_FLAGS="$flags" -DCMAKE_CXX_FLAGS="$flags" -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
  -DFETCHCONTENT_TRY_FIND_PACKAGE_MODE=NEVER -DPython_EXECUTABLE="$python" -DPython3_EXECUTABLE="$python" \
  -Donnxruntime_CROSS_COMPILING=ON -Donnxruntime_BUILD_SHARED_LIB=OFF -Donnxruntime_BUILD_UNIT_TESTS=OFF \
  -Donnxruntime_MINIMAL_BUILD=ON -Donnxruntime_REDUCED_OPS_BUILD=ON \
  -Donnxruntime_ENABLE_REDUCED_OPERATOR_TYPE_SUPPORT=ON -Donnxruntime_DISABLE_ML_OPS=ON \
  -Donnxruntime_DISABLE_EXCEPTIONS=OFF -Donnxruntime_DISABLE_RTTI=OFF \
  -Donnxruntime_ENABLE_CPUINFO=OFF -Donnxruntime_USE_KLEIDIAI=OFF -Donnxruntime_ENABLE_CPU_FP16_OPS=OFF \
  -Donnxruntime_GENERATE_TEST_REPORTS=OFF -Donnxruntime_USE_TELEMETRY=OFF
nice cmake --build "$work/build" -- -j "${JOBS:-6}"

rm -rf "$out/include" "$out/libonnxruntime.a"
mkdir "$out/include"
cp "$work"/src/include/onnxruntime/core/session/onnxruntime_*.h "$out/include/"
# every library of the build in one: the link keeps only what the models' operators reach
{
  echo "create $work/libonnxruntime.a"
  find "$work/build" -name '*.a' | sort | sed 's/^/addlib /'
  echo save
  echo end
} > "$work/all.mri"
"$native/llvm/bin/llvm-ar" -M < "$work/all.mri"
mv "$work/libonnxruntime.a" "$out/"
[ "${YOUMO_ORT_KEEP:-}" = 1 ] || rm -rf "$work"
echo "$key" > "$out/key"
ls -l "$out/libonnxruntime.a"
