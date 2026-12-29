#!/bin/zsh
# SPDX-License-Identifier: LGPL-2.1-or-later
# SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

# Beam 16 against 24 on the nine, 14 and 18 keys, over the evaluation sets: what each has first, or what a key takes (one
# thread, in turn, four times over 250 sentences; score's p50 and p95 of each run).
#
#   EV=<youmo-eval> P=<the directory of pinyin.data and the sentence models> tools/audit-2a-beam.sh accuracy|time <out dir>
: "${EV:?youmo-eval}" "${P:?where pinyin.data is}"
D=${0:A:h}/../../ime-eval/data
O=$2; mkdir -p $O
typeset -A K; K=(t9 "nine" g14 "14" g18 "18")
typeset -A SC; SC=(t9 t9-strict g14 g14 g18 g18)
sets=(chat web dialog pinyin new long)
[[ $1 == time ]] && sets=(chat)
for k in t9 g14 g18; do for s in $sets; do
  f=$D/pinyin-$s.tsv; [[ $s == pinyin ]] && f=$D/pinyin.tsv
  set=$O/$k-$s.set.tsv
  [[ -e $set ]] || $EV t9 $f $set --keys ${K[$k]} >/dev/null || exit 1
  if [[ $1 == accuracy ]]; then
    for z in off s_sh all; do
      [[ $z != off && $s != chat ]] && continue
      for lv in high low; do
        [[ $lv == low && $s != chat ]] && continue
        for b in 16 24; do
          fz=(); [[ $z != off ]] && fz=(--fuzzy $z)
          nice -n 10 $EV pinyin $P/pinyin.data $set $O/$k-$s-$z-$lv-$b.tsv --scheme ${SC[$k]} --neighbours on --tier $lv --models $P --beam $b --threads 5 $fz >/dev/null || exit 1
        done
        echo "== $k $s fuzzy=$z $lv"; $EV score $set $O/$k-$s-$z-$lv-24.tsv $O/$k-$s-$z-$lv-16.tsv
      done
    done
  else
    { head -8 $set | grep '^#'; grep -v '^#' $set | head -250 } > $O/$k-t.tsv
    for lv in high low; do for r in 1 2 3 4; do for b in 16 24; do
      $EV pinyin $P/pinyin.data $O/$k-t.tsv $O/$k-t-$lv-$b-$r.tsv --scheme ${SC[$k]} --neighbours on --tier $lv --models $P --beam $b --threads 1 >/dev/null || exit 1
    done; done; done
  fi
done; done
