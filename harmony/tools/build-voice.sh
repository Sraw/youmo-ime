#!/bin/sh
# Voice input's native library for HarmonyOS, libyoumo_voice.so (lib/engine-rs/voice-ohos), stripped, into
# entry/libs/arm64-v8a, with its symbols in harmony/.symbols; and silero v6.3, the VAD Android's APK carries, in ORT format (this onnxruntime reads no other)
# as .voice/silero_vad.ort, which build-hap.sh puts in rawfile/voice. sherpa-onnx with its C door and Fun-ASR's runtime
# on llama.cpp are built static by the SDK's CMake on build-ort.sh's onnxruntime; their downloads are checked by their
# own CMake files. The work stays in harmony/.voice (git-ignored) between runs, a few minutes the first time.
# DEVECO_SDK_HOME as for ohos-cc.sh; YOUMO_ORT_DIR as for build-ort.sh; JOBS: compiles at once (default 6); CARGO
# as for build-so.sh.
set -e
# onnxruntime's official builds send usage records to Microsoft unless told not to
export ORT_DISABLE_TELEMETRY=1
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
. "$repo/tools/rust.sh"
rust_targets aarch64-unknown-linux-ohos
ort="${YOUMO_ORT_DIR:-$here/../.ort}"
if [ "$(cat "$ort/key" 2>/dev/null)" != "$("$here/build-ort.sh" --key)" ]; then
  echo "no onnxruntime of this source in $ort: run harmony/tools/build-ort.sh, or set YOUMO_ORT_DIR" >&2
  exit 1
fi
ort="$(cd "$ort" && pwd)"
sdk="${DEVECO_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}/default/openharmony"
native="$sdk/native"
work="$here/../.voice"
mkdir -p "$work/lib"
work="$(cd "$work" && pwd)"
jobs="${JOBS:-6}"
cmake="$native/build-tools/cmake/bin/cmake"
# sections apart so that the link keeps only what the library reaches
no_paths
flags="-ffunction-sections -fdata-sections -gline-tables-only$NO_PATHS_C"
configure() {
  "$cmake" -G Ninja -DCMAKE_MAKE_PROGRAM="$native/build-tools/cmake/bin/ninja" \
    -DCMAKE_TOOLCHAIN_FILE="$native/build/cmake/ohos.toolchain.cmake" -DOHOS_ARCH=arm64-v8a -DOHOS_STL=c++_static \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_FLAGS="$flags" -DCMAKE_CXX_FLAGS="$flags" "$@" >"$work/cmake.log" 2>&1 ||
    { tail -30 "$work/cmake.log" >&2; exit 1; }
}

# sherpa-onnx: the recognizer, the VAD and the C door, on the onnxruntime above (its headers; the library is linked last)
SHERPA_ONNXRUNTIME_INCLUDE_DIR="$ort/include" SHERPA_ONNXRUNTIME_LIB_DIR="$ort" \
  configure -S "$repo/lib/sherpa-onnx/src/main/cpp" -B "$work/sherpa" -DBUILD_SHARED_LIBS=OFF \
  -DSHERPA_ONNX_USE_PRE_INSTALLED_ONNXRUNTIME_IF_AVAILABLE=ON -DSHERPA_ONNX_ENABLE_C_API=ON \
  -DSHERPA_ONNX_ENABLE_JNI=OFF -DSHERPA_ONNX_ENABLE_BINARY=OFF -DSHERPA_ONNX_ENABLE_CHECK=OFF
"$cmake" --build "$work/sherpa" --target sherpa-onnx-c-api -j "$jobs" >"$work/build.log" ||
  { tail -30 "$work/build.log" >&2; exit 1; }
cp "$work"/sherpa/lib/*.a "$work/lib/"

# Fun-ASR's runtime with llama.cpp and one ggml CPU backend (lib/funasr's CMake, its OHOS branch)
configure -S "$repo/lib/funasr/src/main/cpp" -B "$work/funasr"
"$cmake" --build "$work/funasr" --target funasr-core -j "$jobs" >"$work/build.log" ||
  { tail -30 "$work/build.log" >&2; exit 1; }
cp "$work/funasr/libfunasr-core.a" "$work"/funasr/_deps/llama_cpp-build/src/libllama.a \
  "$work"/funasr/_deps/llama_cpp-build/ggml/src/libggml*.a "$work/lib/"
cp "$ort/libonnxruntime.a" "$work/lib/"

# the door's table and the polish tagger (harmony/voice/door.cpp), on the same onnxruntime
mkdir -p "$work/door"
"$here/ohos-cc.sh" --driver-mode=g++ -std=c++17 -Os -fPIC $flags -fvisibility=hidden -fstack-protector-strong -Wall \
  -Wextra -Werror -isystem "$ort/include" -I"$repo/lib/sherpa-onnx/src/main/cpp" -I"$repo/lib/funasr/src/main/cpp" \
  -c "$here/../voice/door.cpp" -o "$work/door/door.o"
rm -f "$work/lib/libyoumo-voice-door.a"
"$native/llvm/bin/llvm-ar" rcs "$work/lib/libyoumo-voice-door.a" "$work/door/door.o"

# the library
export OHOS_NDK_HOME="$sdk"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER="$here/ohos-cc.sh"
export YOUMO_VOICE_NATIVE="$work/lib"
(cd "$repo/lib/engine-rs" &&
  "$CARGO" build --locked -p youmo-voice-ohos --target aarch64-unknown-linux-ohos --release)
out="$here/../entry/libs/arm64-v8a"
mkdir -p "$out" "$here/../.symbols"
cp "$repo/lib/engine-rs/target/aarch64-unknown-linux-ohos/release/libyoumo_voice.so" "$here/../.symbols/"
"$native/llvm/bin/llvm-strip" -o "$out/libyoumo_voice.so" \
  "$repo/lib/engine-rs/target/aarch64-unknown-linux-ohos/release/libyoumo_voice.so"
ls -l "$out/libyoumo_voice.so"

# silero, pinned as Android's (VoiceDataPlugin's APK_VAD_URL), converted by the same onnxruntime's Python tools in a
# venv of DevEco's Python with hashed wheels. The conversion is not byte for byte the same each time, so what is
# checked is that it needs no operator, nor type of one, ort/operators.config leaves out: the library is built with
# its types reduced, and a model needing another fails only when the phone opens it.
vad_url=https://raw.githubusercontent.com/snakers4/silero-vad/63d4a2a7bfce8cd9bb39ed8fa0afcb5236d73e01/src/silero_vad/data/silero_vad.onnx
vad_sha256=f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31
cat >"$work/requirements.txt" <<'EOF'
onnxruntime==1.32.0 --hash=sha256:d52510bbbcc880c13b826f7d75cdf33ac5cf0bb864d960000fc29ce73f0cb83e
numpy==2.5.4 --hash=sha256:9cb18a327b49c5c337f972b03682f6a49855525faaf3c0d3e9c96cd0fd8880a8
protobuf==7.36.2 --hash=sha256:cbc70b17ee27e28894c7fee8bb04be1abead49e936bc70eb60052531eee2079e
packaging==26.3 --hash=sha256:d7193f7c8e4e93f444fde0262bf90af30e16fa0ad0ad44cb553c87339b23cd1c
flatbuffers==25.12.19 --hash=sha256:7634f50c427838bb021c2d66a3d1168e9d199b0607e6329399f04846d42e20b4
onnx==1.23.2 --hash=sha256:1b8680ce1e6a9a4736374a9dce4de14ea8ee05e0dccf0784a78a6e5646bdc1f6
ml_dtypes==0.6.0 --hash=sha256:5359c588cc62de6f78d7430f06b65853d884955494d86d6ad90b6dd64a3f3a08
typing_extensions==4.16.0 --hash=sha256:481caa481374e813c1b176ada14e97f1f67a4539ce9cfeb3f350d78d6370c2e8
EOF
# of these tools, this model and these operators alone: another's is made anew, or a machine that built before would go on
# shipping it unchecked
key="$(cat "$work/requirements.txt" "$here/../ort/operators.config" | { cat; echo "$vad_sha256"; } | shasum -a 256 | cut -d' ' -f1)"
if [ ! -f "$work/silero_vad.ort" ] || [ "$(cat "$work/silero.key" 2>/dev/null)" != "$key" ]; then
  rm -rf "$work/silero" "$work/silero.key" "$work/venv"
  mkdir -p "$work/silero"
  curl -fsSL --retry 3 -o "$work/silero/silero_vad.onnx" "$vad_url"
  echo "$vad_sha256  $work/silero/silero_vad.onnx" | shasum -a 256 -c -s
  python="$(dirname "$sdk")/../../plugins/app-analyzer/lib/python/bin/python3"
  [ -x "$python" ] || python=python3.12
  "$python" -m venv "$work/venv"
  "$work/venv/bin/python" -m pip install -q --disable-pip-version-check --only-binary :all: --require-hashes \
    -r "$work/requirements.txt"
  # --enable_type_reduction changes only the config written beside the model
  "$work/venv/bin/python" -I -m onnxruntime.tools.convert_onnx_models_to_ort --optimization_style Fixed \
    --target_platform arm --enable_type_reduction "$work/silero" >"$work/silero/convert.log" 2>&1
  "$work/venv/bin/python" -I - "$work"/silero/*required_operators_and_types.config "$here/../ort/operators.config" <<'EOF'
import json
import sys
def ops(path):
    """{(domain, opset, name): {(inputs|outputs, index): types}, or None where the operator keeps every type}"""
    found = {}
    for line in open(path):
        if line.strip() and not line.startswith("#"):
            domain, opset, names = line.strip().split(";", 2)
            depth, name = 0, ""
            for ch in names + ",":
                depth += (ch == "{") - (ch == "}")
                if ch == "," and depth == 0:
                    op, _, spec = name.partition("{")
                    found[(domain, opset, op)] = None if not spec else {
                        (io, i): set(types) for io, args in json.loads("{" + spec).items() for i, types in args.items()}
                    name = ""
                else:
                    name += ch
    return found
need, have = ops(sys.argv[1]), ops(sys.argv[2])
missing = sorted(k for k in need if k not in have)
if missing:
    sys.exit(f"silero needs operators ort/operators.config does not have: {missing}")
# an argument the library lists keeps only those types; one it does not list keeps every type
types = sorted((k, arg, sorted(t - have[k][arg])) for k, spec in need.items() if spec and have[k]
               for arg, t in spec.items() if arg in have[k] and t - have[k][arg])
if types:
    sys.exit(f"silero needs types ort/operators.config does not have: {types}")
EOF
  mv "$work/silero/silero_vad.ort" "$work/silero_vad.ort"
  echo "$key" >"$work/silero.key"
fi
ls -l "$work/silero_vad.ort"
