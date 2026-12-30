#!/usr/bin/env bash
# The runtime against funasr-cli as measured, on this Mac, with the model (not in CI). Both are built in one host
# tree on the same ggml (CPU only, static, without KleidiAI: funasr-cli repacks the encoder with ggml's own kernels,
# KleidiAI's round differently), so with drafts off their text must be the same to the character; with
# drafts on the runtime is compared with the draft build (funasr-cli-r) and the differences and CER are printed.
#
#   lib/funasr/host-golden.sh [steps...]     steps: whole ticks ticks-draft blk12 abort seam-long badpack (default: all)
#
# Needs: FA_MODEL_DIR (encoder + LLM gguf), FA_REF (funasr-rt: funasr-cli/, funasr-common/), FA_EVAL (voice-eval-mac:
# phone/a7-20261126/rp.txt, llmspd/{sub.txt,blk12-full.txt,blk12_draft.tsv,clipscore.py,rt/funasr-cli-r.cpp},
# phone/pseg3/blk12/meta.jsonl), FA_PY (a
# python with voice-eval's scorer's packages). FA_HOST_ARCH: only for these instructions.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
M=${FA_MODEL_DIR:-$HOME/models/asr/fun-asr-nano-2512-q4}
R=${FA_REF:-$HOME/models/asr/src/funasr-rt}
V=${FA_EVAL:-$HOME/voice-eval-mac}
CM=${CMAKE_BIN:-$HOME/Library/Android/sdk/cmake/3.31.6/bin}
# both of Android's variants, one after the other
if [ -z "${FA_HOST_ARCH:-}" ]; then
  for a in armv8.2-a+dotprod+fp16 armv8.6-a+dotprod+fp16+i8mm; do echo "== $a"; FA_HOST_ARCH=$a "$0" "$@"; done
  exit
fi
B=$here/build/host-$FA_HOST_ARCH
O=$here/build/golden-$FA_HOST_ARCH
mkdir -p "$B" "$O"
steps=${*:-whole ticks ticks-draft blk12 abort seam-long badpack}

"$CM/cmake" -S "$here/src/main/cpp" -B "$B" -G Ninja -DCMAKE_MAKE_PROGRAM="$CM/ninja" -DCMAKE_BUILD_TYPE=Release \
  -DFETCHCONTENT_BASE_DIR="$here/build/deps" -DFA_KLEIDIAI=OFF -DFA_HOST_ARCH="$FA_HOST_ARCH" -DFA_REF_INCLUDE="$R/funasr-common" \
  -DFA_REF_CLIS="$R/funasr-cli/funasr-cli.cpp;$V/llmspd/rt/funasr-cli-r.cpp" > "$O/cmake.log"
"$CM/ninja" -C "$B" fa-replay ref-funasr-cli ref-funasr-cli-r > "$O/build.log"

E=$M/funasr-encoder-q8_0.gguf
L=$M/qwen3-0.6b-q4_k_m-trim20k.gguf
fa() { "$B/fa-replay" --enc "$E" -m "$L" -t 4 "$@"; }
# the settings funasr-cli was measured with: CPU only, its context and batch, the loop cut at the cap, encoder repack
ref() { local bin=$1; shift
  FUNASR_NGL=0 FUNASR_CTX=1024 FUNASR_UB=512 FUNASR_GUARD=2 FUNASR_ENC_REPACK=1 "$B/$bin" --enc "$E" -m "$L" --lang 中文 -t 4 "$@"; }

# every P line's idx, part, upto, final and text; then the finals' share of differing characters
compare() {
  local name=$1 a=$2 b=$3 must_match=$4
  local n
  n=$(diff <(cut -f1-3,11- "$a") <(cut -f1-3,11- "$b") | grep -c '^<' || true)
  python3 -I - "$a" "$b" "$name" "$n" <<'EOF'
import sys
def finals(f):
    r = {}
    for l in open(f, encoding='utf-8'):
        p = l.rstrip('\n').split('\t')
        if p[0] == 'P' and p[10] == '1': r.setdefault(int(p[1]), []).append(p[11] if len(p) > 11 else '')
    return {k: ''.join(v) for k, v in r.items()}
def ed(a, b):
    d = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        p, d[0] = d[0], i
        for j, y in enumerate(b, 1):
            p, d[j] = d[j], min(d[j] + 1, d[j - 1] + 1, p + (x != y))
    return d[len(b)]
a, b = finals(sys.argv[1]), finals(sys.argv[2])
keys = sorted(set(a) | set(b))
diff = [k for k in keys if a.get(k) != b.get(k)]
chars = sum(len(a.get(k, '')) for k in keys)
e = sum(ed(a.get(k, ''), b.get(k, '')) for k in diff)
print(f"{sys.argv[3]}: P lines differing {sys.argv[4]}; finals differing {len(diff)}/{len(keys)}, "
      f"edit distance {e}/{chars} = {100 * e / max(chars, 1):.2f}%")
EOF
  if [ "$must_match" = 1 ] && [ "$n" != 0 ]; then echo "FAIL: $name must match"; fail=1; fi
}
timing() { grep '^S' "$1" | sed "s|^|$2 |"; }

fail=0
for s in $steps; do case $s in
  whole)
    ref ref-funasr-cli --tick 999 --segmax 999 -l "$V/phone/a7-20261126/rp.txt" > "$O/whole-ref.out" 2> "$O/whole-ref.err"
    fa --no-draft -l "$V/phone/a7-20261126/rp.txt" > "$O/whole-fa.out" 2> "$O/whole-fa.err"
    compare "whole blocks, rp 40, no draft" "$O/whole-ref.out" "$O/whole-fa.out" 1
    timing "$O/whole-fa.err" whole ;;
  ticks)
    ref ref-funasr-cli --tick 2.0 --keep 6 --segmax 999 -l "$V/llmspd/sub.txt" > "$O/ticks-ref.out" 2> "$O/ticks-ref.err"
    fa --no-draft --tick 2.0 --keep 6 -l "$V/llmspd/sub.txt" > "$O/ticks-fa.out" 2> "$O/ticks-fa.err"
    compare "ticks 2.0, sub 148, no draft" "$O/ticks-ref.out" "$O/ticks-fa.out" 1
    timing "$O/ticks-fa.err" ticks ;;
  ticks-draft)
    FUNASR_SPEC=6 ref ref-funasr-cli-r --tick 2.0 --keep 6 --segmax 999 -l "$V/llmspd/sub.txt" > "$O/ticksd-ref.out" 2> "$O/ticksd-ref.err"
    fa --tick 2.0 --keep 6 -l "$V/llmspd/sub.txt" > "$O/ticksd-fa.out" 2> "$O/ticksd-fa.err"
    compare "ticks 2.0, sub 148, draft K=6 vs funasr-cli-r" "$O/ticksd-ref.out" "$O/ticksd-fa.out" 0
    [ -f "$O/ticks-fa.out" ] && compare "ticks: draft vs no draft (runtime)" "$O/ticks-fa.out" "$O/ticksd-fa.out" 0
    timing "$O/ticksd-fa.err" ticks-draft ;;
  blk12)
    FUNASR_SPEC=8 FUNASR_DRAFT="$V/llmspd/blk12_draft.tsv" ref ref-funasr-cli-r --tick 999 --segmax 999 \
      -l "$V/llmspd/blk12-full.txt" > "$O/blk12-ref.out" 2> "$O/blk12-ref.err"
    fa --draft "$V/llmspd/blk12_draft.tsv" -l "$V/llmspd/blk12-full.txt" > "$O/blk12-fa.out" 2> "$O/blk12-fa.err"
    compare "blk12 793, whole-block draft K=8 vs funasr-cli-r" "$O/blk12-ref.out" "$O/blk12-fa.out" 0
    "${FA_PY:-$HOME/.local/share/asr-eval-venv/bin/python}" "$V/llmspd/clipscore.py" "$V/phone/pseg3/blk12" "$O/blk12-ref.out" "$O/blk12-fa.out" | sed "s|$O/||"
    timing "$O/blk12-fa.err" blk12 ;;
  abort)
    # fa_abort at 10%, 50% and 80% of each of the first 8 blocks (encoder, prefill, decoding): FA_ABORTED (-1) within
    # 50 ms, the next call unharmed, the part's tick state kept; a call done before the abort fired is only counted;
    # and audio over FA_MAX_SAMPLES is FA_ERROR (M lines)
    head -8 "$V/phone/a7-20261126/rp.txt" > "$O/abort.txt"
    for p in 10 50 80; do fa --abort-test $p -l "$O/abort.txt"; done > "$O/abort.out" 2> "$O/abort.err"
    awk -F'\t' '$1 == "M" { if ($2 != -2) bad++; next } { for (k = 3; k <= 5; k += 2) { if ($k == -1) { n++; if ($(k + 1) > 50 || $(k + 1) < 0) bad++; if ($(k + 1) > mx) mx = $(k + 1) }
        else if ($k >= 0) done++; else bad++ }
        if ($7 != "same" || $8 != "kept") bad++ }
      END { printf "abort: %d calls aborted, %d done first, %d bad, slowest return %.2f ms\n", n, done, bad, mx; exit bad > 0 || n == 0 }' \
      "$O/abort.out" || fail=1 ;;
  seam-long)
    # a seam whose typed prefix alone is over the LLM's batch: its start left out, the call writes rather than fails
    p=$(printf '这个代表也不一定说是非得是奖学金金额最高的那一个，%.0s' $(seq 40))
    printf '%s\t0\t640000\t%s\n' "$(head -1 "$V/phone/a7-20261126/rp.txt" | cut -f1)" "$p" > "$O/seam-long.txt"
    fa --seam -l "$O/seam-long.txt" > "$O/seam-long.out" 2> "$O/seam-long.err"
    awk -F'\t' '$1 == "B" { n++; if ($3 != 0 || $4 == "" || $10 != "kept") bad++ }
      END { printf "seam-long: %d calls, %d bad\n", n, bad; exit bad > 0 || n == 0 }' "$O/seam-long.out" || fail=1 ;;
  badpack)
    # an encoder pack with a hyperparameter of another type: fa_open says so, no assert ends the process
    python3 -c 'import struct, sys
def s(b): return struct.pack("<Q", len(b)) + b
d = b"GGUF" + struct.pack("<IQQ", 3, 0, 1) + s(b"funasr.enc.output_size") + struct.pack("<I", 8) + s(b"512")
open(sys.argv[1], "wb").write(d + bytes(32 - len(d) % 32))' "$O/bad-enc.gguf"
    if "$B/fa-replay" --enc "$O/bad-enc.gguf" -m "$L" -t 4 -l "$V/phone/a7-20261126/rp.txt" > /dev/null 2> "$O/badpack.err" ||
      ! grep -q "not a uint32" "$O/badpack.err"; then
      echo "badpack: $(tail -1 "$O/badpack.err")"; fail=1
    else
      echo "badpack: refused, $(tail -1 "$O/badpack.err")"
    fi ;;
  *) echo "unknown step $s"; exit 2 ;;
esac; done
exit $fail
