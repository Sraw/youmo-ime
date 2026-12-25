#!/usr/bin/env bash
# The C door (src/main/cpp/sherpa-onnx/c-api/youmo-c-api.h, HarmonyOS's) held to the JNI (Android's) on recorded speech,
# both built for this machine on the same sources and onnxruntime: each clip's segments (text, tokens, times, n-best and
# scores) without and with hotwords and blocked phrases, and silero's odds and speech flags per window, written by
# c-check.cc and host-check/com/k2fsa/sherpa/onnx/JniCheck.java and compared byte for byte; then silero's ORT
# conversion (HarmonyOS's, build-voice.sh) against the ONNX model Android reads, as the largest difference in odds.
# Usage: lib/sherpa-onnx/host-check.sh <voice dir: encoder/decoder/joiner.ort, tokens.txt, bpe.vocab, hotwords.txt>
#   <silero_vad.onnx> <silero_vad.ort> <refs.jsonl of 16 kHz mono wavs (voice-eval's "wav" and "ref")>
# CMake as the Android SDK ships it; JAVA_HOME for the JNI's headers (default: java_home's).
set -euo pipefail
# onnxruntime's official builds send usage records to Microsoft unless told not to
export ORT_DISABLE_TELEMETRY=1
here=$(cd "$(dirname "$0")" && pwd)
voice=$1 onnx=$2 ort=$3 refs=$4
cmake_bin=$(ls -d "${ANDROID_HOME:-$HOME/Library/Android/sdk}"/cmake/*/bin | sort -V | tail -1)
export PATH=$cmake_bin:$PATH JAVA_HOME=${JAVA_HOME:-$(/usr/libexec/java_home)}
work=$here/build/host-check
cmake -G Ninja -S "$here/src/main/cpp" -B "$work" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON \
  -DSHERPA_ONNX_USE_PRE_INSTALLED_ONNXRUNTIME_IF_AVAILABLE=OFF -DSHERPA_ONNX_ENABLE_BINARY=OFF \
  -DSHERPA_ONNX_ENABLE_CHECK=OFF -DSHERPA_ONNX_ENABLE_JNI=ON -DSHERPA_ONNX_ENABLE_C_API=ON >/dev/null
cmake --build "$work" --target sherpa-onnx-jni sherpa-onnx-c-api >/dev/null
ortlib=$(dirname "$(find "$work/_deps" -name 'libonnxruntime*.dylib' -o -name 'libonnxruntime.so*' | head -1)")
libs=$(find "$work/lib" -name '*.a' | sort)
c++ -std=c++17 -O2 -I "$here/src/main/cpp" "$here/host-check/c-check.cc" $libs $libs -L"$ortlib" -lonnxruntime \
  -Wl,-rpath,"$ortlib" -o "$work/c-check"
javac -d "$work/classes" "$here"/host-check/com/k2fsa/sherpa/onnx/*.java

# per clip: as heard, with hotwords (the reference's first four characters, and the next four at the bonus of a word
# added by hand), with its first two characters blocked; then silero
list=$work/list.tsv
python3 - "$refs" > "$list" <<'PY'
import json, os, sys
refs = sys.argv[1]
for line in open(refs, encoding='utf-8'):
    r = json.loads(line)
    wav = os.path.join(os.path.dirname(refs), r['wav'])
    ref = ''.join(ch for ch in r['ref'] if not ch.isspace())
    spelled = lambda w: ' '.join(w)  # as HotwordSpelling spells them for X-ASR's bpe
    hot = '/'.join(w for w in (spelled(ref[:4]), spelled(ref[4:8]) + ' :5.0' if len(ref) > 4 else '') if w)
    print(f'plain\t{wav}\t\t')
    print(f'hot\t{wav}\t{hot}\t')
    print(f'blocked\t{wav}\t\t{spelled(ref[:2])}')
    print(f'vad\t{wav}\t\t')
PY
"$work/c-check" "$voice" "$onnx" "$list" "$work/c.tsv"
java -Djava.library.path="$work/lib" -cp "$work/classes" com.k2fsa.sherpa.onnx.JniCheck "$voice" "$onnx" "$list" \
  "$work/jni.tsv" 2> "$work/jni.log" || { tail -20 "$work/jni.log" >&2; exit 1; }
if cmp -s "$work/c.tsv" "$work/jni.tsv"; then
  echo "C door = JNI: $(cut -f1 "$work/c.tsv" | sort | uniq -c | tr '\n' ' ')lines, byte for byte"
else
  echo "C door != JNI: diff $work/c.tsv $work/jni.tsv" >&2
  exit 1
fi
awk -F'\t' '$1 == "vad"' "$list" > "$work/vad.tsv"
"$work/c-check" "$voice" "$ort" "$work/vad.tsv" "$work/c-ort.tsv"
python3 - "$work/c.tsv" "$work/c-ort.tsv" <<'PY'
import struct, sys
def odds(p):
    out = {}
    for line in open(p, encoding='utf-8'):
        f = line.rstrip('\n').split('\t')
        if f[0] == 'vad':
            out[f[1]] = ([struct.unpack('>f', bytes.fromhex(h))[0] for h in f[2].split()], f[3])
    return out
a, b = odds(sys.argv[1]), odds(sys.argv[2])
worst = max(abs(x - y) for k in a for x, y in zip(a[k][0], b[k][0]))
flips = sum(x != y for k in a for x, y in zip(a[k][1], b[k][1]))
n = sum(len(a[k][0]) for k in a)
print(f'silero .ort vs .onnx: {n} windows, largest odds difference {worst:.3g}, speech flags differing {flips}')
PY
