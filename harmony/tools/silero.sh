#!/bin/sh
# silero v6.3, the VAD Android's APK carries, in ORT format, which is all the desktops' and HarmonyOS's onnxruntime reads:
# <folder>/silero_vad.ort, made once and kept there, with what it was made with.
#   harmony/tools/silero.sh <folder>    PYTHON: a Python 3.12 (default: DevEco Studio's, else python3.12)
set -e
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$1"
work="$(cd "$1" && pwd)"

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
if [ "$(uname -sm)" = "Linux x86_64" ]; then
  # the same versions' wheels for it
  sed -i \
    -e 's/d52510bbbcc880c13b826f7d75cdf33ac5cf0bb864d960000fc29ce73f0cb83e/99e1074c4b2197accd5073052a465361be17b89c093b8ffb6e6bd8f986c52df8/' \
    -e 's/9cb18a327b49c5c337f972b03682f6a49855525faaf3c0d3e9c96cd0fd8880a8/fbde6962867ee75b48b0ee29b2b9372ec5d617799dbaf38e82dc0596f2f7738a/' \
    -e 's/cbc70b17ee27e28894c7fee8bb04be1abead49e936bc70eb60052531eee2079e/89f23aa53c24553a2416fd4fd1ec06f74fa42b14b546d8883128813f775bbfd2/' \
    -e 's/1b8680ce1e6a9a4736374a9dce4de14ea8ee05e0dccf0784a78a6e5646bdc1f6/7abf381d278f31ac62487fddedc9dd42da842dce94d5d43536836ee3efdf4a2b/' \
    -e 's/5359c588cc62de6f78d7430f06b65853d884955494d86d6ad90b6dd64a3f3a08/3b4a480aa8fd54a1805b8ac10f3f91763926a74f73c0c364c10f9231854f4170/' "$work/requirements.txt"
fi
# of these tools, this model and these operators alone: another's is made anew, or a machine that built before would go on
# shipping it unchecked
key="$(cat "$work/requirements.txt" "$here/../ort/operators.config" | { cat; echo "$vad_sha256"; } | shasum -a 256 | cut -d' ' -f1)"
if [ ! -f "$work/silero_vad.ort" ] || [ "$(cat "$work/silero.key" 2>/dev/null)" != "$key" ]; then
  rm -rf "$work/silero" "$work/silero.key" "$work/venv"
  mkdir -p "$work/silero"
  curl -fsSL --retry 3 -o "$work/silero/silero_vad.onnx" "$vad_url"
  echo "$vad_sha256  $work/silero/silero_vad.onnx" | shasum -a 256 -c -s
  python="${PYTHON:-/Applications/DevEco-Studio.app/Contents/plugins/app-analyzer/lib/python/bin/python3}"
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
