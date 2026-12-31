# Sourced by stage.sh and tools.sh, which set `win`.
# shellcheck shell=bash disable=SC2154

# What the recognizers are made of, as committed
voice_sources() {
    local of=(lib/sherpa-onnx lib/funasr harmony/voice harmony/ort harmony/tools/build-ort.sh win/tools/build-ort.sh win/tools/voice win/tools/build-voice.sh)
    [ -z "$(git -C "$win/.." status --porcelain -- "${of[@]}")" ] || { echo "the recognizers' sources: not all is committed" >&2; return 1; }
    git -C "$win/.." rev-parse "${of[@]/#/HEAD:}"
}

# One checksum of what onnxruntime is made of, but for tools.sh, which changes for other reasons: its flags for
# onnxruntime are to be looked at by whoever changes them.
ort_sources() {
    local of=(harmony/tools/build-ort.sh harmony/ort win/tools/build-ort.sh)
    of+=(win/tools/voice/{onnxruntime.patch,no-etw,windows.cmake,rules.cmake,ml64})
    git -C "$win/.." rev-parse "${of[@]/#/HEAD:}" | shasum -a 256 | cut -d' ' -f1
}

# <folder>: the checksums of the library there and of its headers
ort_sums() {
    echo "$(shasum -a 256 <"$1/onnxruntime.lib" | cut -d' ' -f1) $(cat "$1"/include/*.h | shasum -a 256 | cut -d' ' -f1)"
}
