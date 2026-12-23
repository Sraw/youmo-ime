# lexicon: the words a curator decided on, and the card's stroke orders

The candidates `lib/ime-dict-tool/engine-data.sh` finds in a crawl are runs of characters that hold
together; many are no words (作为一, 获得各种, 日皮视频). Packed unread they cost more than they bring
(dev/TRAINING-PLAN.md 11.7b: on the new-word set a clean layer of 363 words +8.9, a dirty one of
780,000 nothing, and −4.2 once ranked above the rest). These lists are what was decided, kept in the repository so a decision is made once:
each release's word pack is `pack --lexicon lexicon/add.tsv`, and a word in either list is never
put before a curator again. In December 2026 `add.tsv` holds 73,185 words, `reject.tsv` 377,731: of that month's
18,153 candidates 377 were taken, and of October's 8,918 words of two characters, read again by the rule below
(How a candidate is judged), 5,620 went to `reject.tsv`.

| File | A line |
|---|---|
| `add.tsv` | `word  reading  kind  date  note`: goes in the `new` layer, read as written |
| `reject.tsv` | `word  kind  date  note`: never goes in; one no dictionary holds is taken out of the model and the last `words-*` pack too when pinyin.data is compiled |
| `remove.tsv` | `word  kind  date  note`: a word of libime's dictionary (the base layer) or of a code table's own that should not be there: left out of pinyin.data, of the model and of every code table when they are compiled (never a single character). A typo or variant's note names the word meant |
| `apart.tsv` | `a b + c d`: words the model's pages of porn, gambling and drugs write side by side; the model's n-grams with one of each side next to each other, and those with a word of coarse.txt, are left out when pinyin.data is compiled, so neither a sentence nor 联想 joins them (the file's head has the `joined`, `alone` and `after` lines, `after` for the last two of three words). The rules are broad, with no exception in them: `youmo-dict pinyin … --cut <out.tsv>` writes every pair they cut, the commonest first (`word  next  times in 1e9 words  why  example  example`; why: a `line`, an `after` one, an `alone` word, a `coarse` one, or `spelt`, the two make one), to be read |
| `together.tsv` | `word  next`, or three words: what the rules cut, read and found to have a plain use; kept whatever they say, a pair with its n-grams of three words whose other pair is not cut. Compiling fails and names what does nothing in either file (a word the model has not, an `after` word that cuts nothing, a pair no rule cuts): take it out. `engine-data.sh` passes `--idle`, so a new model's go to `out/idle.tsv` instead, to be taken out once the app pins it. `lib/ime-eval/data/pinyin-near-vulgar.tsv` is the last check: LexiconUatTest holds how many of its plain sentences come first |
| `readings.tsv` | `word  reading  date  note`: a word of libime's dictionary it reads wrongly; compiled under the readings listed here (a line each) instead. A word the dictionary lacks goes in too, in the base layer: only for the right form of one `remove.tsv` takes out, any other new word is `add.tsv`'s |
| `misreadings.tsv` | `word  reading  misreadings`: a word often read wrongly (般若, bō rě, read ban'ruo), its reading with tones (a space between syllables) and its misreadings as typed (`,` between them); compiled under both, a tenth as likely under a misreading, so either types it, and typed by a misreading its candidate shows the reading, tones and all. A misreading may also be the code a wrong form was typed under before it was taken out (霎那 gone, sha'na gives 刹那). Where the misreading is how most people type the word and other words would come before it at a tenth (挖角 wa'jiao, 剥开 bo'kai), both readings go in `readings.tsv` instead, as likely as each other; where libime has both already (模板, 主角), the word is left as it is. A character alone goes in as a word does (唔 ńg, read en), its other readings (wu) kept as the dictionary has them; its misreading is a tenth as likely unless `char-readings.tsv` weighs it |
| `char-readings.tsv` | `character  reading  remove\|add\|weight  weight  date  note`: one reading of a character, its others left with their weights (`readings.tsv` takes every reading it is not given): taken out (`-` for its weight), given with a weight, or weighed anew. The weight is log10, added to the character's frequency, as libime's third column: a reading said once in ten times is `-1`. A character's words are entries of their own and stay (一骑绝尘 yi'ji). Take a reading out only where no dictionary of today has it and nobody says it (呆 ái, 骑 jì are said); one that only comes before commoner characters is weighed down, out of the best five where the sentence model would still put it first (着 zhuo: `youmo-eval pinyin --tier high` on the bare syllable). The compile fails on a line that changes nothing (a reading to remove or weigh that no dictionary has, one to add that is there), on a syllable the engine does not know, and on a character `remove.tsv` or `readings.tsv` has |
| `tones.tsv` | `word  reading  date  note`: a word whose tones the downloaded lists give wrongly (the wrong one of a polyphone's tones), its reading with tones as in `misreadings.tsv`; compiled into pinyin.data's tones after those lists, before `misreadings.tsv`'s readings; never taken from `lib/ime-eval/data/readings/chat.tsv` (the test set). No 轻声 (the user, 2026-11-02): pinyin.data reads a word's neutral tone, a list's or a line's, as its character's usual tone (东西 dōng xī), so a line only for a 轻声 has no use; a character whose usual tone is the neutral one (的, 吗, 们) keeps it |
| `stroke-order.tsv` | `字  shapes  note`: a character's stroke order as the mainland writes it (《现代汉语通用字笔顺规范》), each stroke by its shape as Unicode's CJK Strokes block names it (`P P S H H SG`; the table in the file's head, with each shape's kind, 1 横 2 竖 3 撇 4 点 5 折), for its card, stroke input and the stroke filter; kept by hand, first taken from cnchar (MIT, its notice in the file's head); its last 898 lines (the 通用规范汉字表's characters cnchar lacked) were built from their parts' shapes by `tools/stroke_kinds.py --shapes`, LGPL-3.0 as part of the stroke table. The build (`youmo-dict charinfo`) fails on an order whose strokes are not as many as Unihan's kTotalStrokes, or whose kinds are none of rime-stroke's orders of the character, unless its `note` says why (范: Unihan counts Taiwan's 艹, 4 strokes), and on a note where there is nothing to say why of (a note is not the line's history: git keeps that). A wrong order is corrected in place. Its shapes were made from cnchar's letters by `tools/stroke_shapes.py`, a run of which now shows by a diff what was corrected by hand |
| `stroke-kinds.tsv` | `字  kinds  how`: one order for each character 笔画 types that `stroke-order.tsv` lacks (rime-stroke's of the BMP and the rest of the 通用规范汉字表's 8,105, 196 of them past the BMP), by its strokes' kinds (`h s p n z`; 提 横, 竖钩 竖, 捺 点), the mainland's way; `how` says where it came from (`rime-mainland` 11,058, `parts` 2,314, `rime-first` 6,653). Made by `tools/stroke_kinds.py` from rime-stroke (LGPL-3.0, at the commit in the file's head), kfcd/chaizi's chaizi-jt.txt (CC BY 3.0) and Unihan 17.0.0 (Unicode-3.0), with `stroke-order.tsv`; kept by hand from then on: a wrong order is corrected in place, a character given its shapes moves to `stroke-order.tsv`. With `stroke-order.tsv` it is `engine/stroke.data`, the one stroke table |
| `latin.words` | a word pack (`word  R'E'A'D'I'N'G  log10P`, layer `latin`): the Latin words typed inside Chinese, made by `tools/latin.py` from `tools/latin_counts.py`'s counts of FineWeb-2 (ODC-By 1.0) — not by hand; its junk goes in `reject.tsv`; then `tools/latin_case.py lexicon/latin.words <english.arpa>` (the `english-data-*` release's, `app/build/engine-sources/english/` after a build) leaves each word one form, an everyday word in lower case and a name as it is written, and warns of each everyday word it leaves in capitals (HOT, commoner here than hot), for `latin-case.tsv` to settle; `test_latin_case.py` fails on a word in two forms |
| `latin-case.tsv` | `name\|word  why  words`: what `latin_case.py` cannot tell from English: a `word` is in lower case, also when it is a make or a program too (apple, teams, hot); a `name` is written as it stands there (Nike, iPhone, IT), being nothing else or plainly what is meant in Chinese (Word, Steam). The form given has no `case` row in `reject.tsv` |

Tab-separated, `#` starts a comment. A reading is `pin'yin`, a syllable a character, `v` for ü.

## Kinds

Taken: `word` (a word or set phrase people type as one: 内卷, 面试地点, 长期服用), `name` (a person,
place, work, brand or organisation people know: 墨雨云间, 坦佩, 多抓鱼), `slang` (吗喽, 尬聊, 那咋了),
`term` (a field's word people outside it know: 双碳).

Left out: `fragment` (a run across a word's edge: 作为一, 外还有, 长效运), `phrase` (a loose
combination nobody types as one, or one so long it is a sentence's part: 获得各种, 无需专业),
`typo` (a misspelling or misuse: 总得来说), `junk` (spam, SEO stuffing, machine text: 万霖 when only spam pages
use it; and, however frequent, porn, prostitution, gambling and its sites' names, drugs for sale, loan and
coin adverts, a brand only its adverts name: 日皮视频, 一肖), `obscure` (a name or term an ordinary reader has not seen
or does not know, or so rare that it would push out a common word under the same reading: 外呼, 学情, 数智; of the Latin words, one nobody
types inside Chinese: SBS, ZZZ, a person's name, an English word that is no loanword), `case` (a
Latin word's spelling alone, where another is kept: WIFI beside WiFi and wifi), `variant` (an old, traditional
or Hong Kong and Taiwan spelling of a word the standard writes otherwise: 什麽, 活著, 帐号, 缘份).

## How a candidate is judged

- Would an ordinary reader, not of the trade, know this word at sight? Then it is taken, plain verbs and measures
  too (吻住, 蜷起, 几株), and what began in a trade and is now in the news, the shops, games and shows (双碳, 推流,
  固废). One such a reader does not know (the user, 2026-12-19, of 外呼 and 学情: 「这是什么词？没见过」), a trade's
  jargon or official shorthand (数智, 提质, 等保), is `obscure` where it takes the place of a commoner word of the same
  reading, as most of two characters do, however frequent in the crawl, or is junk; of three or more characters it
  may stay where the meaning is plain to anyone reading it (充电桩, 预制菜) or people look the thing up.
- Would someone typing Chinese type these characters together and want them as one candidate?
  Then take it, phrase or not: the engine got it wrong alone (only such candidates are shown).
- News, law and medicine's ordinary words about drugs, gambling and sex (禁毒, 反诈, 赌资) are judged as any word.
- The reading is the one people say in this word: 长期 chang'qi, 行业 hang'ye, 音乐 yin'yue,
  便宜 pian'yi. Correct it when the suggested one is wrong; that is the commonest error.
- Look at the engine's first candidate for the same reading. When it is itself a common, right
  word or phrase (主要有 for 主要由, 小时候 for 小时后, 等多种 for 等多重), take the candidate only
  if people type it at least as often (第二步 beside 第二部: yes); otherwise leave the choice to
  the sentence around it (`phrase`). What people type counts, not only the crawl's pages: 烧汤 before 少糖,
  形势政策 before 刑事政策, 那一段 before 哪一段. When it is a wrong guess (胀气服用, 面试的点), take the
  candidate if it is right.
- A fragment often starts with the end of a longer word (化建设 of 数字化建设, 业数字化 of
  企业数字化, 页第 of 首页第) or stops inside one (市市场监, 进一步推); the examples show it.
- The examples show how the pages use it. A candidate only spam pages use is `junk` however
  word-like it looks.
- When unsure, leave it out (`obscure`): a word left out costs a little, a wrong one costs every
  user who types its reading.

## Curating a batch

```
python3 lexicon/tools/batches.py --pack <pack.words> --candidates <candidates.tsv> \
    --probe <youmo-eval output of the pack's readings> --examples <examples.tsv> --out <dir>
```

writes `<dir>/batch-NNN.tsv`, 200 candidates each, most frequent first, leaving out what the lists
already decide and what the engine already types right alone. `--right-from N` keeps those seen N
times or more anyway: no candidate is a word of the dictionary, so one typed right alone is put
together from shorter words, and a context can undo that (砍一刀 alone, 看一道 after 帮我).
Its columns: word, suggested reading, count in the crawl, pmi, the lesser entropy, the engine's first three candidates for the
reading, and up to three sentences. A curator writes `<dir>/batch-NNN.out.tsv`, a line each:

```
word  add|reject  kind  reading (add only)  note (optional, short)
```

and `python3 lexicon/tools/apply.py <dir>/batch-NNN.out.tsv` checks it against the batch and adds it
to the lists, dated. An add whose reading shares under half its syllables with the suggested one
needs a note saying why (婠婠 wan'wan: 婠 is wan, not guan): a curator that slipped a line gives
each word the next one's reading, which a syllable count alone does not catch.

A changed mind is an edit by hand: the line moves from one list to the other. Before words go from `add.tsv`,
type their readings without them: where no word comes first in its place (是韩 for 诗涵, 另含 for 凌寒), read
the word again and keep it if people know it. A word moved to `reject.tsv` is gone from pinyin,
联想 and the code tables at the next build: the model and the pack are compiled without it, though both were made
when it was still in. A new word waits for a new pack.

Two passes keep the reading down: `--brief` batches hold 1000 candidates with the word, reading,
count and the engine's candidates only, where a curator may also answer `unsure` (nothing else on
the line). Most candidates need no sentences: a fragment, a brand of a gambling site or a set
phrase shows as one. apply.py writes the unsure ones to `batch-NNN.unsure.txt`, and
`batches.py --words <that file>` makes the second pass's batches, with the sentences.

## Cleaning the model

The model is made from web pages, porn, gambling and adverts among them. How it is kept clean, as the user set it
(2026-12-19): 「规则可以严一点，然后把过滤掉的一一审核，再把误删的加回去，这样就简单了」. At each new model, crawl or change of the rules:

1. The rules are strict and simple: broad groups in `apart.tsv`, the words of `coarse.txt`, no exception in either. A
   dirty pair seen in 联想 widens a group; a plain one cut never narrows it.
2. `youmo-dict pinyin ... --cut now.tsv` writes out all they cut, also when the compile then fails. Every pair new since the last time is read, by a reader
   and not a script; nothing is put back unread. Those read before are what the last release (0.8.0 on) cuts: compile its model in a
   worktree of its tag with `--cut then.tsv` (the rules, coarse.txt and the pinned model are all in the tag), and

   ```
   awk -F'\t' 'NR==FNR { read[$1 FS $2]; next } !(($1 FS $2) in read)' then.tsv now.tsv
   ```

   is what is left to read; a pair in `together.tsv` is not cut, so in neither. The first time, December 2026, all 29,015
   pairs and some 11,000 of three words were read, and 1,263 and 2812 put back.
3. What has a plain use goes in `together.tsv`: news, law, police, medicine, the body, everyday speech and cursing, a
   bad word beside 的, 了 or a mark. One mostly seen in porn or adverts does not, though a plain sentence could have it
   (激情 视频): 联想 would show it to everybody. Where it would not, the pair not among the first 30 after its first word
   (购买 冰毒, 舔 乳头), it goes back; so do three words an `after` line cut, the last not among the first 30 after the
   other two, unless they are porn or an advert themselves (两侧 的 睾丸 back; 湿透 的 内裤, shown third, not). Shown, they
   go back only where the first two say as much: 女性 的 乳房, 卖淫 的 妓女, 阴茎 和 阴道.
4. The plain sentences of `lib/ime-eval/data/pinyin-near-vulgar.tsv` are the last check (LexiconUatTest). For one lost,
   read the pair it needs: plain, it goes in `together.tsv`; if not, the sentence's tag becomes `cut`,
   with what comes first instead under it. To judge a pair whose next word is harmless in itself, compile with it put back
   and look at 联想 after the first word and after the two (`youmo-eval predict`): the pair's own trigrams come back too.

A pair put back never brings a word of `coarse.txt` to 联想, whole or made with the word before it, unless the user put
it in there before (PinyinUatTest.predictionsGoOnToNothingObscene).

## Words in the code tables (a release standard)

Every release's code tables (五笔, 二笔, 自然码 ...) take the words of pinyin.data, base dictionary and new-word
pack alike, coded by each table's 组词规则 (`youmo-dict table --words --pinyin`, `Table::add_words`); and so whenever new
words are added or a pack is settled into the base dictionary, the tables are compiled again by the same rule,
decided 2026-10-06 on measurements of 五笔 86 (share of words typed, weighted by use) and since changed to keep
every word the table ships but those of `remove.tsv`:

- Under each code of the longest length, the commonest first (the model's unigram, or the pack's score), so
  space commits what is most likely meant. `youmo-eval`'s `table <wbx.data> data/pinyin.tsv --preset wubi`
  measured keeping the table's own rare words against the rule as first decided, which left them out (the same
  set and tool build for both): 83.5% of the text's words are typed first (21.9% committed by themselves, 16.2% by
  the next key), against 84.0% (24.6%, 15.1%); of the table's entries, 49.5% are first and 93.9% on page one,
  against 49.4% and 93.6%.
- An entry the table ships goes only when `remove.tsv` lists it (`Table::leave_out`: whatever its code, 五笔拼音's
  pinyin entries too), as a typo or a broken piece is no use to a table either; else it only moves by use: under 五笔's `wqvb`, 您好, added, comes before the
  table's 你好. A code with two candidates or more does not commit by itself; one with a single candidate does
  (唯一自动上屏).
- A word added less than a tenth as common as the commonest of its code's others (characters, words not new)
  goes; one the user picked before stays theirs.
- A new word (the pack's) never goes and counts ten times its use: it is new, not rare; its count lags.
- A character never goes. Codes shorter than the longest, the table's 简码, are left as they are, and a word goes
  in only where no key that led nowhere (顶屏) would lead on.

Measured alternatives, for the record, in the measurements of 2026-10-06 (an older set and tool build than the
numbers above, where the rule as first decided typed 74% of words first): new words before everything 59% first;
no new words 61%; by use alone, new words unprotected, 78% first but the newest words lost.
