#!/usr/bin/env bash
# What the speed findings of 0.8.1's audit (batch 2A) cost, before a change and after: youmo-eval's audit-2a, each probe
# in a process of its own, two rounds, into <out dir>/<probe>-<round>.tsv.
#
#   EVAL=<youmo-eval> PACK=<a text pack unpacked, with ios/build/engine's files beside its engine/> \
#     tools/audit-2a.sh <work dir> <out dir> [probe...]
#
# The user directories are made once in <work dir> (audit-2a … seed:…): keep them for the second measuring. Timings want
# a Mac doing little else; counts do not mind. For before against after, run the two EVALs in turn.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
work=$1 out=$2
shift 2
mkdir -p "$work" "$out"
[ -d "$work/en10000" ] || "$EVAL" audit-2a "$PACK" "$work" "seed:$here/../ime-eval/data"
probes=("$@")
[ $# -gt 0 ] || probes=(undo run latin open-HIGH open-MEDIUM open-LOW grouped stroke table table-keys state unicode voice
  glide-HIGH glide-MEDIUM glide-LOW phrases small english filter snapshot rubbing whose)
for round in 1 2; do
  for p in "${probes[@]}"; do
    level=()
    case $p in *-HIGH | *-MEDIUM | *-LOW) level=(--level "${p##*-}") ;; esac
    { uptime | sed 's/^/# /'; "$EVAL" audit-2a "$PACK" "$work" "${p%-[HML]*}" ${level[@]+"${level[@]}"}; } \
      > "$out/$p-$round.tsv" 2> "$out/$p-$round.err" || echo "$p: failed, see $out/$p-$round.err"
  done
done
