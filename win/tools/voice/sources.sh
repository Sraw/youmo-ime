# Sourced by stage.sh and tools.sh, which set `win`.
# shellcheck shell=bash disable=SC2154

# What the recognizers are made of, as committed
voice_sources() {
    local of=(lib/sherpa-onnx lib/funasr harmony/voice harmony/ort harmony/tools/build-ort.sh win/tools/voice win/tools/build-voice.sh)
    [ -z "$(git -C "$win/.." status --porcelain -- "${of[@]}")" ] || { echo "the recognizers' sources: not all is committed" >&2; return 1; }
    git -C "$win/.." rev-parse "${of[@]/#/HEAD:}"
}
