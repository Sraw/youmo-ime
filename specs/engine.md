# The engine (`lib/engine-rs/core`)

The input methods are this project's own, in Rust, replacing libime and fcitx5-chinese-addons'
engines (the crates: [rust-engine.md](rust-engine.md)). Types, functions and modules below are the crate's; a few methods
are still written as Kotlin spells them (`sameCodes` is `same_codes`), and some fields and methods stand after their type's
name with a dot. `queries` (`runtime/queries.rs`) is the lexicon as the settings show it, `Learner` (`runtime/learner.rs`) the
one holder of the learning record, `Lexicon` (`runtime/lexicon.rs`) the user model and the lists. Read an item's doc comment
before changing it: most say why they are as they are, with the measurement that decided it.

## What every Chinese input method has

Each Chinese input method the app ships (全拼, 双拼, 九键, the code tables, handwriting over them, and any added
later) has the same six (five decided 2026-10-14, the sixth 0.6.1's); a new one is not done without them:

1. **The word model** (the pinyin data's n-gram) in ranking, after the text before the cursor,
   where spaces after a Chinese character count as one `，` (`lattice/text_words.rs`'s `spaces_as_commas`: many part
   sentences so; not a line's end nor beside anything else), for it and the sentence models alike, in pinyin, the tables, strokes and handwriting; learning reads the text as typed.
2. **The sentence models** as the 性能档位 has them: none (low), the small one at each key (medium),
   the large one when the small is unsure (high, pinyin only). One setting, shared, on the 通用输入 page (`InputMethodSettings.SHARED`); each input method's page has its own options and a link there.
3. **Prediction** (联想) after a commit: one setting, shared; a prediction picked is learned.
4. **Learning** into the one user model (`Lexicon.user()`), what the user picks; not while
   `learning` is off (a password).
5. **The user's lexicon**: their words, added and blocked (`WordLists`), found and ranked as the
   dictionary's are; a blocked word never offered.
6. **生僻字屏蔽** (0.6.1): a character of a group held back
   (`CharLevels`: 三级, 繁体, 其它表外, 扩展区; 一级/二级 never), or held one by one, is never offered,
   predicted, put in a sentence or committed alone, nor any word with it. One gate on `Lexicon`
   (`held()`/`gate()`: `CharGate` by text, `HeldWords` by word id, rebuilt only when the data or the choice
   changed) behind the "is this word blocked?" each input method already asks
   (`UserModel.blocked*`, `Lexicon.is_blocked*`), plus the tables, handwriting, strokes, 拆字 and
   voice by text. Held back is a view: the user's words stay. `RareCharsUatTest` types hold →
   let through → hold on every `LISTED` Chinese input method on the real data (specs/testing.md says
   which covers what); a new input method is not done until it passes there.

All have them: the pinyins, handwriting (2026-10-14) and the code tables (2026-10-14, `TableLanguage`;
see Tables for where a table's order may move).
Every session's prediction is `session/Predictions` (pinyin's too since S11, its long press and
its learning still its own), and handwriting and the tables keep the text before the cursor there.

## Packages

| Package | Holds |
|---|---|
| `session` | `Session` (the host's view: `apply(Action): Snapshot`, `offers`, `candidates`), `PinyinSession` (全拼, 双拼, 九键), `NineKeys`, `CoarseCandidates` (the candidates' coarse first pass), `Predictions` (联想 for every session: pinyin's, a table's, handwriting's), `offer_rules` (what a long press offers, one rule for all: nothing but a phrase's delete where nothing is learned), `Pager` (every session's paging of its candidates) |
| `pinyin` | Turning keys into syllables: `Syllables` (every syllable, append-only ids), `SpellingIndex`, `PinyinSegmenter` / `ShuangpinSegmenter` / `T9Segmenter` → `SyllableGraph` (the spelling index and the nine keys' tables made once for the settings that shape them, `SettingsMemo`); `Fuzzy`, `Typo`, `key_neighbours`, `ShuangpinScheme`, `NineKeyLetters`, `LatinWords` (the dictionary's Latin words) and `UserLatinWords` (English's learned words, its dictionary's aside, which `Engines.sync_latin` lists in the user model spelt by letters before a key of 全拼's or 双拼's: U-31 §3) |
| `lattice` | Turning syllables into text: `Decoder` (its `LatticeBuilder` collects the word lattice, `Lattice`, along a `Path`; `BeamSearch` searches it; the first words it ranks itself), `Penalties`, `WordScorer`, `UserWords`, `LayerPrior`, `Predictor` (联想), `TextWords` (the model's words in text the engine did not commit), `CoarseWords` |
| `rerank` | The sentence models: `SentenceModel` (char-level transformer, int8 safetensors), `Reranker` and `GatedPicker` (`SentencePicker`), `MatrixKernel` (the hot loop, `lib/engine-rs/kernel`'s SIMD), `Safetensors`, `Json` |
| `user` | Learning: `UserModel` (counts of words and pairs, words made from pieces), `UserScorer` (mixes them into the model), `SyllableTrie` (the learned words by syllables), `LongWords` (entries of 5+ syllables, an int each, sorted by syllables) and `LongCompletions` (the user's and the imported in two of them, for 长句联想: `UserModel.completions`), `Counts`, `HabitCounts` (the counts from the learning record), `WordLists` (added and blocked by hand; the text export (`exportWords`, `word_import`) writes a blocked word `!text pin'yin`, an emoji's its word's reading read back by `WordLists.blocked_entry`, and English's `!@en word` (`word_list_files::ENGLISH_BLOCK_MARK`: no reading, and letters alone read as pinyin) into `EnglishBlocks`; a table hides a word blocked everywhere (`Lexicon.is_blocked_word`) only where it is of Han or of ASCII letters and digits: an emoji blocked in pinyin's reading stays in a code table; `blocked_entry` relaxes the syllable a code point only for a text of no Han nor ASCII letter or digit (ℹ️ too; the edge on purpose: a word of other letters, Cyrillic or accented Latin, is read as an emoji is, its syllables as given, and a table does not hide it); a build before this one reads neither back, and loses a block of an emoji of more or fewer code points than syllables from `words.blocked` too; the user dictionary's export is a learning backup since 0.3.1 (`BackupOp.Copy`, WD-10), which its import restores; an earlier build's text export, which `Lexicon.exportWords` still writes for the tests, has added words as `词 pin'yin`, blocked ones with a `!` before them, learned ones with a `~` apart before them and their count after them (`~ 词 pin'yin 3.0`: apart, an older version's parser reads the line as two words and skips it, rather than adding a word `~词`; picked into the base, `word_list_files::base_lines` takes the word without the count, and only from an export: `base_line` alone drops a `~` line); both imports read `~` only after `word_list_files::EXPORT_MARK`, the file's first non-blank line (byte order mark and spaces aside), as `word_list_files::export_mark` tells it for `base_lines`, the user dictionary's import and `isOwnExport` alike; `isOwnExport` and `export_mark(old = true)` also take an older export's header, and say whether the user dictionary's import adds a list's words back (another list's are imported words, below); the default target dictionary asks `isUserExport` (`isOwnExport`, or a `!` line); the user dictionary's import makes those words the user's once each in the learning record (`Mine.TAKEN_IN`), the exported count as uses on the day (`~ 词 pin'yin 3.0` comes back at 3, under one as one), skipping any that are added, blocked or already learned; an older export has no `~`, so its learned words come back as added), `WordPack`, 生僻字屏蔽's `RareChoice` (the user's file `pinyin/rarechars.txt`: groups held, characters let through or held one by one; parsed and written keeping lines and groups it does not know, a later version's read as off and never written), `CharGate` (a text held?), `HeldWords` (the dictionary's words held, a bitmap by id), `RareGrid` (the page's characters with readings, copied off the engine in one call) |
| `table` | Code tables (五笔, 仓颉, 自然码, 二笔, 五笔拼音): `TableDictionary`, `TableSession`, `PinyinLookUp` (拼音反查: a decorator over the pinyin session the table hands every action while it is on), `TableOptions`, `PhraseRules` (组词规则), `SavedPhrases` (the phrases an older build saved, from the learning record), `SharedWords`, `TableLanguage` (the five a table shares with pinyin) |
| `glide` | Glide typing over Chinese keys: `Glide`, `GlideLayout` (the keys' places), `GlidePath`, `GlideSession`, `PinyinGlide` (a path → pinyin readings, full, 双拼, nine keys), `TableGlide` (→ a table's codes), `GlideReading` |
| `english` | `EnglishData`, `EnglishDecoder` (keys → words with slips), `GlideDecoder` (a glide's path → words), `EnglishSession` (Gboard-like word-at-a-time typing, autocorrect, glides), `EnglishPhrases` (the custom phrases among its candidates, A1), `EnglishUser` (the user's words, a view of `learn.log`), `Corrections` (a field's last corrections, for a tap back), `EnglishText`, `Misspellings` |
| `stroke` | `Strokes` (by strokes, and a character's orders, `orders_of`/`startsWith`), `StrokeLookup` (`u` then `h s p n z` inside pinyin), `StrokeFilter` (笔画筛选: a stroke drawn on the keyboard filters what pinyin shows), and the input method 笔画: `StrokeKeys` (its keys), `StrokeIndex` (characters by a pattern), `StrokeWords` (words by 分词), `StrokeSession` |
| `handwriting` | `HandwritingSession` (the characters written; made by `runtime/factory.rs` for an `InkOver` and youmo-eval, no input method of its own since 0.6.1), `InkOver` (written on over another input method's keys), `HandwritingDecoder` (the characters written read as a sentence with the pinyin model and the user's words), `InkRecognizer` (engine-binding: the core's `recognizer.rs` and `features.rs`, the character's two recognizers run as their training code runs them, over `InkNet`s the app supplies) |
| `phrase` | `TextVariables` (the date/time variables `$year`, `${minute}`, `$$`: one scan for `expand`, the editor's `problems` and its help table; a phrase's `#` text, a key's long press item and swipe text of variables alike; Rust's alone fills in, for Kotlin through `RustTextVariables`, Kotlin's has the names and the scan for the editor; the lunar ones, `$lunar_year_cn` to `$lunar_day_cn`, from `Lunar`'s table of 1900 to 2100, empty out of it, where a phrase that names one is not offered: rust-engine.md), `CustomPhrases` (libime's `customphrase` format, its date/time variables `TextVariables`'s; a value after `#` is one of variables, 使用变量 in the editors, and `Phrase::form_of`/`value_of` keep every stored value byte for byte: `#标签`, typed with no variable in it, is stored `##标签`; keys kept lower case; `place`: each phrase a candidate of its own at its order, text, never learned; in a table, a code reached by a phrase alone shows it but commits it only by a tap (space, a selection key, a key no code starts, a key past the longest code drop the code: `TableSession`); a decoder's candidate of the same text stays where it is ranked and learned, the phrase not listed again after it (U-66); `CustomPhrases.BUILT_IN`: the date (the lunar one last), time and weekday under `rq`, `sj`, `xq`, as keys on full pinyin's keyboards only (26, 18, 14, nine: `Segmenter.spells_full_pinyin`), under a key the user file has none of (in 双拼 `sj` and `xq` spell syllables), never in a table nor English; on a keyed keyboard `PhraseKeys` reads the keys (A1: a keyed keyboard's input as the keys' letters, each code any of its key's, an upper-case letter itself, a syllable taken off the bar its letters (`Keyed.taken_as`: 双拼's the scheme's keys), separators skipped; 乱序17's letters each also the initials its key is labelled with (`Segmenter.phrase_ways`: NR is n and r); `PhraseBook.typed`: what is offered and the keys an input reads, every phrase of them offered by order, then key, then file order); setting `BuiltInPhrases`, on 通用输入, off: none of them, the user's own as before), `PhraseBook` (a delete from the keyboard under such a key first copies that key's built-in phrases into the user file, so a deleted one stays off; a pin goes to the learning record, not here; `built_ins_of`: the words 日期, 时间, 星期 (`WORD_KEYS`) bring the built-in ones still on in every Chinese input method, placed by `EmojiCandidates` before the word's emoji, never twice where the input is the key itself); `CommonWords`/`CommonWordBook` (常用词 a word, its syllables and up to 9 replacements, the file `pinyin/commonwords.txt` an export's text, `# youmo-common-words 1` then `text[pinyin]` and the replacements tab-separated; keys a word's whole pinyin, its first three syllables' when longer than three, its initials (each syllable's first letter, `zh`/`ch`/`sh` too) when of two or more, each as the session spells a syllable (`Segmenter.typedAs`: 双拼 the scheme's taught keys); `PinyinSession.place` puts the replacements of the words whose key is the input exactly (a keyed keyboard's through `PhraseKeys`) first, before a pin and a phrase of order 1, whole before first three before initials, each text once, as text never learned; only pinyin sessions, zhuyin's two (`Kinds.ZHUYIN_NINE`, `Kinds.ZHUYIN_DACHEN`) not, and only with the habits on (`runtime/factory.rs`), read from `Engines.Additions.commonWords`, saved through `saveCommonWords`); `EmojiData` (`engine/emoji.data`: the emoji panel's groups and the words emoji stand for) and `EmojiCandidates` (a word's emoji after the first two candidates, pinyin's and a table's alike; a table's word alone on its code commits itself as ever, and its emoji and built-in phrases come first in the 联想 after it, `TableSession.pick_offered` replacing the word (`Snapshot.deleteBefore`, in code points) — the offer ends with any other key or pick: setting `Emoji`, those the phone cannot draw left out by `Engines.emojiShows`); `Chaizi` (`engine/chaizi.data`: characters by the pinyin of their parts, full pinyin's after `u`, setting `Chaizi` (one, shared: full 双拼's capital U too), those the phone's font lacks left out by `Engines.textShows`), `KeyedParts` (拆字 on the grouped keyboards: each spelling by every key string it is typed with, 双拼's codes before full pinyin's, then by place in its spelling, then a character's weight; sorted keys searched by halves, a hash map being four times the size; one per letters and scheme in `EngineAssets`' `SettingsMemo`, each built under its own lock, the dictionary's weights walked once per warm-up; one pushed out by another scheme's is warmed up again as the next field starts), `ShuangpinParts` (26 keys' 双拼 and 乱序17 after U: each reading of the keys, their characters merged by place in their spelling) and `AsideCandidates` (where pinyin puts both: the emoji after the first two, the characters first) |
| `data` | File formats: `DataFile` (the container), `PinyinData`, `CodeTable`, the n-gram tables (`ngram.rs`), `BitPacked`, `EliasFano` (the trigram runs' starts; a lookup costs more, so not for the unigrams'), `Quantizer`, `StringTable`, `WordIndex`, `Misreadings`, `CharLevels` (生僻字屏蔽's levels from the APK's `engine/charlevels.data`, `DataFile` kind 6). What compiles these files is `youmo-dict` (`lib/engine-rs/dict`) |
| `store` | `RecordFormat` / `RecordStore`: append-only logs with CRC'd records, compacted by rename (over a `LogFile`); a record garbled mid-log is skipped on open where a sound one follows it, whatever is garbled: past a wrong CRC the lengths are followed, past a wrong length the next sound record is looked for byte by byte, so a tail is torn (cut without a word) only where nothing sound is in it (B2, `RecordFormat.read`'s `garbled`, passed by `RecordStore.open` alone; backups stop at the first bad record and a rewrite refuses such a log): the whole file is first kept aside as `learn.log.unreadable[.N]` (`RecordStore.isAside`), then rewritten without the bad records, so the next open sees a clean log; a header not known or damage that cannot be skipped is kept aside and cut as before; each of these is reported as `RecordStore.KeptAside`, which the app tells once (`learning_kept_aside`); `ReplaceFile` (a file written whole, put in place by rename) |
| `platform` | The ports by which the core reaches the platform, so that nothing in it opens a `java.io.File`, starts a thread or reads the system clock itself: `Blobs` (the data files' bytes by path), `UserFiles` (a directory of the user's: its files and directories, size, delete, rename) and `LogFile` (one file in it: read, map, append, create, truncate, rename; `exists` is a file there, `taken` anything at the path, a directory too), `Clock` (`LearnClock`'s wall time and UTC offset, and uptime for the tables' timings), and an `Executor` for every thread. The bindings hand in the platform's. ime-core keeps the same ports for its own files (`engine/platform`, `JvmFiles`, `replaceFile(File)`), its tests' in `MemoryFiles` |
| `user.imports` | Words as text (`WordText`: a text's readings, a dictionary line) and libime's `.dict` read without libime (`libime_files::pinyin_dictionary`: its trie by `LibimeTrie`, zstd), for importing |
| (`engine` itself) | `InputMethodCatalog` (the input methods by name, the tables, `LISTED`, the keys each reads, which glide; the data files' names) |
| `runtime` | `Engines` (the keyboards over the sessions, made on first use; `invalidate()` has them all made anew; a setting, the sessions alone, the decoders' look-ahead kept while the user model's counts are as they were when it was made, `UserModel.counts_version`), its parts: `factory` (each input method's session as the settings have it; one word model with the user's side per user model and one list of coarse words per set of words added by hand, shared by the sessions made between two invalidates), `Engines::context` and the warm-ups ( made a piece at a time between keys, `Engines::warm_up`, so the platform decides when), `Learner` (the one holder of `learn.log`, opened at first use: backups, stashes, the user's acts, imports, U-93), `queries` (the words as the settings show them), `UserWord`, `EngineAssets`, `EngineSettings` (+ `ModelLevel`), `TableRegistry`, `background` (`Queued`: work handed off the keys, waited on by who needs it), `Lexicon` (the user model and the lists; its parts `Additions`, the words added from the user's dictionaries, and `word_import`, another input method's list read in) (with the English page's words, read from `learn.log`), `Keyboard` (the addon's event numbers) |

## What voice input gets from the engine

- **Hotwords**: 我的词 alone, the user's added and learned words, not one committed only once
  (`VoiceHotwords.ofUser`: added at 5, learned at 1.5, blocked none, 3000 at most), bias the
  recognizer; none of theirs while U-93's 「用我的输入习惯」 is off (`habits`).
- **Blocking**: a blocked word is kept out of a result (youmo-voice's `blocking`), found by the model's word
  boundaries (`Engines.wordBoundaries`, `TextWords.boundaries_split_long`).
- **生僻字屏蔽**: a hypothesis with a character held back is passed over for the next without
  (`VoiceChoice`; all with one, the first as the recognizer wrote it); a user word with one is
  neither a hotword nor a homophone's target (`Engines.rareHeld`).
- **Reranking**: the recognizer's hypotheses are rescored by the word model (`Engines.logProbs`,
  `voice/rerank.rs`).
- **Homophones**: on the stretch reranking chose, before the polish, a
  stretch reading exactly as a user's word (toned, char by char, `CharReadings`/`ToneTable`) may become it
  (徐静→徐婧; `VoiceHomophones`): added words, learned ones typed more than 3 times. Never the user's own
  word (a 0.7.3 table word no reading could be found for among them: `UserWord.table` set, nothing writes it now; voice never writes those, not as hotwords, homophones nor in the 「记住」 judgement, but leaves them as heard. A word learned in a table is the user's like any other), one across a common word's edge (unigram log10 P ≥ -5.5: 和瑞 of 和瑞典), nor inside a longer
  dictionary word (徐静 of 徐静蕾), nor holding a dictionary word read otherwise (那个 of 是那个, not the
  user's 是哪个). Where they allow, the word model decides (`VoiceHomophones.pick`): each way of writing it
  (each stretch alone, then those not overlapping together, 16 at most; the places past them left as heard) is scored log10 P after the stretch
  before it plus a bonus per word put in, added 1.5 and learned 1, and the best wins over the stretch as
  heard only if higher (公式→攻势 after 敌人的, not after 推导这个). Added words marked 「总是换」
  (`UserWord.voiceAlways`, the file `words.voice-always` beside `words.added`, a text a line) go in unasked.
  None that makes a blocked word. One engine call a stretch (`Engines.voicePick`: the gates and the scores),
  none where nothing reads alike; null or late (1 s), the stretch as chosen. What shows while a stretch is
  said is picked the same way but never waited for (`VoiceChoice.Live`): each place is answered once for
  the same four characters each side and the word, a text with a place not answered shows those known
  (the place's last answer this stretch meanwhile), one ask runs beside the decoding at a time, for the
  latest text only, and is shown only if that text still shows; none asked after a failure in the talk.
  The stretch, closed, is picked anew (`VoiceChoice.Talk`). The polish sees the user's words. Marks go
  with a deleted word and come back with its undo; one left by an older build's delete is dropped at
  start, so the word added again is not marked.
- **Asked, then remembered** (0.6.1): `VoiceEdits` (`core/src/voice/edits.rs`, pure;
  `VoiceGlue` of `runtime/voice.rs` binds it to `Engines`; ime-core's `VoiceEdits` is only the values that pass, `Ask` and `Reply`) follows the text of one talk,
  told whole by `Engines.voiceSaid(text, before, hinted)` once it is in, with the field's text before the
  cursor then; only where the app asks (its switch on, a field that learns), else it calls `voiceEditsEnd`
  and the engine never sees voice's text (review S6). A window, one per talk: Backspaces the app takes
  (`EngineEvent.BACKSPACE` not handled) and commits of pinyin, 双拼, 九键 and handwriting not picked from
  联想 (r13 U-30; tables, English, 联想, paste, and any commit with a character not Chinese, a mark or a
  digit, end it, Q5) are followed by cells, a pinyin commit with the syllables typed for it
  (`CommitRecorder`'s record, `reading_of` of `runtime/voice.rs`; review S2); what goes in otherwise is reported by
  the app (`voicePutIn`), and the context (`Engines.context`) ends it where what happened is not sure (the
  field cleared, the cursor elsewhere, text before not as expected). A selection of the window is a gap
  that what is typed next replaces, as Backspaces make one. A stretch of 2+ characters deleted whole and
  typed again, the same length, each character sharing a syllable with the one heard
  (`voice_word_readings`; Q2), is asked about once a window (Q6); one of another tone (homophones never put it
  in, the recognizers listen for its syllables) always, without 「总是换」, unless added already; else only if voice's own homophones, the
  word added as the settings add it (one this window added at the place left out, review M4), would put
  it in at that place, judged by `voicePick` on the stretch voice judged after the one kept before it (the talk's stretches as
  kept, told by `Engines.voiceStretches` at its end, only where voice's text is followed (询问 on, the field not sensitive, 输入习惯 on; `VoiceAsking.asks`; the talks kept in memory only, 4000 characters at most, the oldest dropped, none kept with 输入习惯 off or in a field that does not learn, all forgotten when input ends or the field no longer asks (`voiceEditsEnd`; HarmonyOS's `voiceAskReset`), or learning is cleared); the clause after what is before it where none is found,
  as the polish wrote it otherwise) (`Words.takes`; so a
  word blocked, inside a longer word or across a common one's edge is not; a common word is). Where only
  「总是换」 would (the word model does not take it there; `Takes.IfAlways`), or a word added already is
  corrected again where voice left it (whatever the model would say now), it asks 「以后总是把『公式』写成『攻势』？」 (`Ask.always`):
  taken, the word is added if not yet and marked (`Lexicon.set_voice_always`), its 撤销 unmarks it and
  takes it off only if the ask added it (`Ask.added`); a word marked already is not asked about. A sentence's mark
  deleted with it, the stretch is judged once its Chinese is typed again (review S5). A word asked about
  is not asked again that window: one typed at the place after it is, but the first typed back again is
  not (Q6). A syllable typed that none of the character's readings in the tables has asks nothing (voice
  could not hear what would be added as typed). One character typed
  again is asked about where a learned word of the user's covers it (§3 (a)); else it says once how to
  have it remembered (`Ask.hint`, Q3; `hinted`, the app's word that it was said, stops the looking, S7).
  The user's words are read and voice's table built once an edit (S7). `voiceConfirm(before, after)` reads
  the field again before the notice. `voiceRemember` adds it by hand (`Engines.add_word`), then takes
  off one this window added at the place (review M4/S8, `Lexicon.un_add`); `voiceForget` (its 撤销) takes
  it off the added words only, nothing forgotten in the learning record (review R1), typed again learned as
  if never added (S3). Nothing is followed while U-93 is off (turning it off ends the window, S4), a commit
  is not learned from, or input finished (`voiceEditsEnd`). Memory only, the last 256 characters.

## Pinyin, from keys to candidates

1. **Segment.** A `Segmenter` turns the input into a `SyllableGraph`: nodes are positions, each edge
   carries every syllable that stretch may stand for, with `SyllableMatches` flags saying how it
   strays (fuzzy (off by default: all 13 pairs on, 2 to 3 points of the sentences typed right are lost; a point a syllable, `Penalties.fuzzy`; `FUZZY_EVEN` with 模糊音和精确的一起排), typo, slipped onto a neighbouring key, initial only = 简拼, partial = still being
   typed, a Latin letter, raw). Unlike libime, every cut is kept and the language model chooses.
   `PinyinSegmenter` (全拼), `ShuangpinSegmenter` (双拼, same graph; where a key and the next make a
   syllable it reads the key alone too, an initial flagged `SyllableMatches.ABBREV`: 简拼 in the
   middle, as Rime's `abbrev`, at `Penalties.abbrev` (−2) on top of the initial's −1, the least that
   left input in whole syllables reading as before;
   over such a key, there or before on the path, the decoder offers only the words the user typed
   or chose, `UserWords.typed`: a count, which the learning record's 30 typing days give,
   `chosen`, or pinned under any keys (`LearnState.pins`, `UserModel.set_pinned`: typed while pinned); of the dictionary, the merged ones and the imported alike, and none with no user
   model or the habits off. `UserModel.typed_below` keeps the dictionary's and the merged file's
   nodes to them (`TypedNodes`), at each reading a word was typed at: a word that comes has its nodes
   marked there and then, and all are marked anew when asked after one went (a count to 0, a forget,
   an unpin), not on the key after each new word's first commit;
   `LatticeBuilder.step` leaves the other nodes be, and looks no word ahead over such a key. A key read
   as its neighbour is no key read alone (`Path.alone` counts the first, `Path.abbreviated` both): a
   slip reads the whole dictionary. The user's decision (DECISIONS.md 「0.6.1
   双拼中间简拼改 U」): every word behind a score of
   syllables a key doubled a key's time on a phone;
   `youmo-eval pinyin --sp-abbrev off` reads without it, `--history <words.txt>` types words before
   the run (`history` makes a file of the likeliest), without which a run reads no key alone; what asks how the user typed reads the
   graph without them nor slips onto a neighbouring key, `SyllableGraph.without_other_readings`: whether `;` ends a syllable (`reads_after`), and whether a code `reads_whole` (`Retype` reads a code
   so as whole syllables: on purpose, a word typed before read there by keys alone, second, is learned when picked
   as any pick, but a delete and the same keys again is no correction to it). The words a key alone reads are placed by `HabitOrder` and `habit_ranker` (`Tier.ALONE`): one word typed, read exactly as whole syllables then two or more keys alone
   (`HabitOrder.alone_shape`), goes first where the code reads no whole syllables to its end (`ufmuh`, `umuh`,
   `x'm`) and right after the first where it does (`ky` kuai, `xm` xian), or where a word typed reads whole
   syllables then the last key alone (`yr|y` with 原因 typed: the gate, §3.4, decided once a decode over the
   start's words typed, `HabitOrder.gate`, not by the candidates read so far, so a page further on never swaps the
   first two); up to three, the pins and the first learned here before them, `FLOORED` still second (after the
   first of them, or before them all where the code reads whole), never `LIFTED`, and none past the three lifted
   either (`spellings` leaves a word read alone where it is); such a word takes a slot of the order though
   `ranks_here` fails (its reading has no slip); `HabitOrder.level` puts the three in at the first read (the user's own
   first, then the decoder's score), else one past the decoder's first 64 words came only as the list was read on. The review's M3 (no word typed under a code read whole) is gone.
   With the settings' 简拼 off (`EngineSettings.abbreviations`, `Segmenter.initials_alone` false) no segmenter reads a
   key as an initial alone short of the input's end (a separator's end counts as the end), the `ABBREV` keys included;
   a key taken off the bar still reads as taken. The last key alone still reads (`zhongg`), so no word shapes as
   `Shape.ALONE` (`HabitOrder.alone_shape` says so outright too), 长句联想 reads no initials but the last, and a
   common word's `INITIALS` key goes unread (`CommonWords.Index.found`); 码表's 拼 lookup keeps its own.
   `GroupedShuangpinSegmenter` reads the keys alone too, `T9Segmenter` (digits; with 连按
   on, off by default, a key pressed again soon is its next letter and nothing else, `MultiTap`: the
   session puts it in as a letter typed as itself, upper case, in place of the digit, so `4 4` fast
   is `H`. The 2026-10-12 hybrid, read as keys too with a `Penalties.tapped`, went 2026-10-19: a
   learned 广告 overrode the h the key's preview showed). A syllable or initial taken off the bar and a
   letter typed as itself (连按 or a glide on the nine keys, a symbol long-pressed on 注音九键) still read the fuzzy pairs on, priced
   fuzzy as typed (0.6.3): both segmenters build,
   with the pairs on, what a taken spelling or initial reads (`picked`, `picked_initial`), and `T9Segmenter` which
   spellings typed each table's keys (`Ways`), a letter typed as itself kept where one of them has it, at the
   fewest flags of those that do (JIN's jing stays fuzzy, JING reads jin~); with all off, the old reading, as
   allocated. As an initial alone, the key of z, c or s stands for zh, ch or sh too (`zg` 中国; nine keys, 14, 18 and own
   groups), but s not on a key that types `a` as well (the 14 keys' AS: 对啊心疼 would read 对手心疼). A z, c or s taken
   off the column reads zh, ch or sh too, at the same flags (`z_reads_zh`; 乱序17's likewise where the next key makes no final of it), s on AS
   as well. A taken 双拼 syllable shows as its own keys (`keysShown`) whichever partner is read. The 14 keys (拼音 14 键) are the same
   segmenter over a grouped layout: see [The 14 keys](#the-14-keys-grouped-keys) below.

   **Keys tapped off-centre** (错拼和按偏的键). A typing key's
   tap carries a `Touch` (pinyin/Touch.kt): where it fell across the key (`dx`, `dy`, ±0.5 its edges),
   the key's size in dp and the keys around it (`Near`: what each types, its centre and size in the
   tapped key's units). Where it fell is where the finger came down (`KeyGesture.fellAt`/`fellDown`),
   for a tap that slid past the slop or out of the key too (the 14 keys' place on the key, `clickAt`,
   stays NaN for those). The app measures it (`withTouch`, TypingKeys.kt, for the keyboards that are `TypingKeys`, from the keys drawn, by
   `KeyBoxes.touch`: the next keys in the row and those of the rows above and below overlapping it; a key over two rows (a layout's rows="2") is in both rows;
   a key on both halves of a split keyboard is the copy nearest), `HostKeyAction`/`SymAction` carry
   it, the host passes it on as the key's payload (`Action.Key.touch`), `PressedKeys` keeps it by
   place and `Segmenter.segment(input, taps, touches)` reads it. `SlipCost.of` scores reading a key as
   one around it: the log of how much likelier the tap is under a finger aimed at it than at the key
   hit (round Gaussians of σ 10 dp), never above 0, −2 more where the keys as typed spell a syllable
   too (a legal slip, `ta` near `y`; on 双拼 any two keys are legal while 简拼 reads each key alone, so with the
   user's opt-in `ShuangpinUnpairedSlips`, which reads only with 简拼 off, a pair that is no syllable and whose first
   key is no a/e/o alone costs the tap alone: `xo` read as `xp` mid-key), none below a floor of each keyboard's. −3 on the nine keys' digits (pinyin's and
   双拼's): below it they cost the 6T more than 061-neighbour-correction §7.2 allows, below. The rest by the user's
   2026-11-16 rule, the loosest floor that turns no sentence typed in the keys' middle (σ 0.15, both halves × seeds
   1–3) wrong (061-neighbour-18key-impl-report §5): 全拼 −1.75 (`PinyinSegmenter.SLIP`) and 大千 −1.75, with tones or
   without, so neither reads a legal slip; 双拼 on the full keyboard −3.75 (`ShuangpinSegmenter.SLIP`); the pinyin
   18 keys −4; the pinyin 14 keys −6; 双拼's 18 and 14 keys −5 (to −6 none turned wrong, but past −5 a key on the
   18 keys took a sixth more arcs, over the tenth allowed: `youmo-eval key-work`); 注音九键 −2. So a tap in a key's middle reads as typed and
   one at its edge reads the neighbour too. 全拼 (`PinyinSegmenter`: `SpellingIndex` has every
   one-letter substitution, the segmenter keeps those the touches allow; never a syllable still
   growing at the end of the input, nor consonants alone where tapped in the middle, 简拼 being
   read), 双拼 on the full keyboard (`ShuangpinSegmenter`), 九键 (`T9Segmenter`, 1 and 0 no
   neighbours) and the pinyin 14/18 keys (`T9Segmenter` over the groups, a tap put onto the key
   meant at its edge nearest the key hit, its letters weighed by where it lies there, the 18 keys' too
   since 061-neighbour-18key, the user's 2026-11-16), 双拼's 18, 14 and nine keys
   (`GroupedShuangpinSegmenter`, by the same groups) and 大千 (`T9Segmenter` over `ZhuyinKeys.DACHEN`, a symbol
   key's neighbours the symbol keys around it, a tone key none) read slips (061-neighbour-groups), and 注音九键
   since the user's 2026-11-16 (`T9Segmenter` over `ZhuyinKeys.NINE`, a group key's neighbours the group keys
   around it, floor -2: past it every slip that also spells as typed, so it reads only where the keys spell
   nothing; the loosest that turns no sentence typed in the keys' middle (σ 0.15) wrong, with tones or without,
   where -2.5 turned one with no tones; 061-neighbour-18key-impl-report). A key with no place (a hardware keyboard, TalkBack's double tap): 全拼 reads a
   slip only where the keys spell nothing (the 0.6.0 rule, `SlipCost.fixed`) and never consonants
   alone; the others none.

   **A key pressed twice, one left out, two swapped** (`Fuzzy/KEY_TWICE`, `KEY_MISSED`, `KEYS_SWAPPED`, off by default;
   pinyin/corrections.rs). Every pinyin, 双拼 and zhuyin segmenter adds them with
   `corrected`, over keys typed by hand only (`Typed::by_hand`: pressed for themselves; not glided, picked from a long
   press, multi-tapped or pinned), with a place or without, so a hardware keyboard's and TalkBack's keys too; tables
   none. Each edge holds one fix and says in its `Slips` which key it was, so it is shown paler, learned as meant and
   picked over the keys pressed. Two keys swapped across two syllables are two edges, `SWAP_OUT` and then `SWAP_IN` in
   the same word. A word holds one fix at most: whatever walks the edges asks `flags::goes_on` (the lattice's `collect`
   and `collect_start`, `reading.rs`, `habit_order.rs`; `retype.rs` for the swap's two halves). Where only a `SWAP_OUT`
   edge ends no word starts, so no other edge is made there; where nothing but a swap's halves starts, the key is kept
   as typed too, as the other half may not follow. The last syllable is never read as short of a key while the
   end is being typed. 双拼 reads them an even number of keys into the run: past an odd one any two keys pair up.
   Costs (log10, `FULL`, `SHUANGPIN`, some keyboards' own): pressed twice −4 (−3 more where the second press is a
   syllable alone, jiao o), left out −4, swapped −4.5 (双拼 −6: any two keys the other way round are most often a
   syllable), 1 more for the last two where the keys spell as typed: the least by halves that turns no sentence of 2,090
   typed right (σ 0.15) wrong, but one with the sentence model on 拼音 14 keys. An arc over a fix is searched after the
   others of its end (`Lattice::sort_by_end`), when the beam is most often full of better;
   readings of equal score may change places by it.
   The decoder adds the slip's cost in the arc's score where it scores the
   syllable (`step`,
   `start_words`), so `Lattice.same` sees it and a kept lattice is dropped where it changed; an arc over
   a slip is marked `SLIPPED`, apart from one over a key alone (`ALONE`; `Lattice.mark`: `Path.abbreviated` past
   `Path.alone`), and what reads a code read whole leaves out only the slips (`takes()` where `holds_slips`, as
   `without_slips` does in the graph: a key alone is the user's 简拼, 061-sp-abbrev §3.6); a code shows the syllable as meant (`Reading.slips`),
   its places read through a slip or a misspelling (not a fuzzy sound) in `Snapshot.preeditMarks`, which the host
   turns into `TextFormatFlag.Corrected` pieces and the bar's code draws in the candidates' comment colour; and a word read
   through a slip is learned under the keys meant (`CommitRecorder`, `PressedKeys.keys(…, slips)`),
   so what the keys typed read as typed is not raised by it (user's N1-A).
2. **Decode.** `Decoder` puts every dictionary word along every path into a lattice (`LatticeBuilder`) and beam
   searches it (`BeamSearch`), scoring each step by `WordScorer` (the n-gram model, through `UserScorer` with the
   user's counts added; a word of the user's whose text the model has, added by hand or typed at a
   reading of the user's, is that model word to it (one only imported, from a dictionary or a pack,
   is the model's unknown word, plus its pack score, till picked), scored and as context, in every input
   method: `UserModel.model_word`; one test, `UserModel.chosen` (added by hand, or owned: the user's word in the learning record), says whether a word is the user's, for
   its score, its layer's prior, the context of 联想 and the words 联想 offers after it, and the
   reading handwriting takes it at) plus the `Penalties` of how the input was read. It keeps whole sequences
   (a real N-best, not trigram-merged), and reuses the beams of the unchanged prefix so a key costs
   only its last syllables; the words collected from a position whose collecting read no edge where
   the graph changed (`SyllableGraph.same_until`) are kept too, which 双拼's 简拼 in the middle needs:
   every key read alone made collecting from every position grow a key's time with the input. Of a
   position whose collecting did read there, the arcs ending before it are kept and only the steps
   that crossed it are taken again (`collect_on`, from the steps `collect_from` and it keep a
   position: those onto where the graph changed or past it, at least the last key; not while a tone
   is typed, a word's tones being asked of the whole path).
   The first words keep their scores and order while the arcs from the start are the last decode's
   and none reads to the end. Each state's scorer context (the bigram looked up, the trigram run) is made
   once a beam and kept with a kept beam: arcs from kept positions that reach where the graph changed are
   scored again each key, over 双拼 keys read alone from a dozen positions back.
   `Decoder.work` counts what a decode took (arcs; steps, which guard `collect_on`; words scored
   in the search; first words scored anew, which guard the scores kept), the same on any
   machine: `youmo-eval key-work` (run by `:lib:ime-eval:uatTest`) holds a 小鹤 key on the app's data
   under ceilings by it, and each key's reading to a decoder's made afresh, and
   holds the keys read by where they were tapped (full pinyin, 小鹤, 九键, 14 keys, 双拼's 18, 14 and nine keys,
   大千, clean taps) to a tenth over the same input with no place, the 18 keys to 12% (061-neighbour-correction §7.2; it was 3.5% at most; 小鹤
   with the 3000 likeliest words typed, 8% of the arcs: with none typed a key takes so little that
   the slips' two hundred arcs are 12% of it). `youmo-eval sp-abbreviations`, run beside it, holds 双拼's
   abbreviations to a reading without them: every chat sentence on every keyboard, every syllable alone, and a session
   that learns (SP-31).
3. **Rank.** At `ModelLevel.MEDIUM` and up, `Reranker` adds the 4M sentence model's score of the
   decoder's best five whole-input readings (after the text before the cursor) to the decoder's score,
   every reading scored to its end. At `HIGH` a pinyin session's picker is `GatedPicker`: the 4M
   model's pick stands unless the gap between its first two combined scores is under the margin;
   then the 25M model decides among the 4M model's first `sub`, in the decoder's order. Full pinyin and
   双拼 (grouped ones too): margin `Float.fromBits(0x3f98fb50)`, `sub` 2. A `T9Segmenter` (nine keys,
   14/18 keys, 注音): margin `Float.fromBits(0x3dc54800)`, `sub` 5, and only where the 4M model's first is
   not the decoder's. Tables and handwriting at `HIGH` run `MEDIUM`'s. The 25M model loads in the
   background once a high-tier pinyin session is made where the 4M model reads; the first key that needs
   it waits for it, so no result hangs on load time. One it cannot read leaves every key with the 4M pick,
   as `MEDIUM`, until the level is changed. Each model reads the text before by one rule, from that text
   alone: all of it if it fits beside `<bos>` and `SentenceModel.ROOM` positions for the readings, else
   from `SentenceModel.tail_start`: of the starts leaving 1/2 to 3/4 of what fits, the one whose two
   tokens about it hash highest (murmur3's finaliser, the last of equals). That start is the last tokens'
   alone, whatever came before them, and stays as text is added until it leaves the range or the start just
   let in hashes higher, so most commits read only what they added (the start moved with every commit
   before, re-reading half of what fits each time). A move re-reads at most 3/4; the range was measured:
   one centred on that half (3/8 to 5/8) re-reads at most 5/8 but picked fewer first candidates at both
   tiers, a wider one (up to all that fits) re-reads all of it after a long commit. The session keeps the last 128 code
   points (`read_tail`), the models' tokens, so text of emoji still holds more than they read whole; never
   "from where the last read stopped", which would make a pick depend on what was read before.
   A key's decoding and picking run within the kernel's `CorePin` (`EngineAssets.pin`), so nothing in
   them hands work to another thread. After a commit and as the text before is told, `prewarm` hands
   the text to be read ahead between keys (`Engines::read_ahead`, a budget of time each turn, on the host thread and
   pinned there), so a commit does not wait for the read (past the
   window a commit mostly reads only what it added; when the start moves, 20–29 tokens at 4M, 52–77 at 25M); a key waits for a read begun
   and does one not begun itself, so it scores the same either way. There too, after the read,
   `Scorer.readNext` reads the chain from the start the tail moves to next once that move is due within a
   quarter of what fits (26 tokens at 25M, 10 at 4M): the range being narrower than the shortest tail, that
   start is already in the text whatever is typed (`SentenceModel.next_start`). Only pinyin sessions prewarm,
   so only their text is read ahead. The chain is a second one on its own lock, read `NEXT_STEP` (8) tokens at
   a time. Between steps it waits while a key is scored, and on the lock it looks at two counters that only
   go up: the scorer's, moved by every context a key or read takes, and the `Reranker`'s, moved by every
   prewarm; either moved ends it. So a key that needs the chain waits for the step being read and no more,
   however the lock is handed over. The key takes the chain
   only where it holds more of the key's context, so it changes the time, never a score; the chain it lets go
   is emptied at once. Two chains at most: the second is up to 77 nodes of 32 KB at 25M (2.5 MB), 29 of
   10.5 KB at 4M.
   A key's result is a pure function of (the text before, the keys), given the user's data, the
   settings and the date: never of typing pace, a pause or what ran before; nothing changes after a
   pause. Adding to, not replacing, the decoder's score was the measured choice (replacing lost
   2.2 points).
4. **Present.** `PinyinSession` lists the readings of all the input, then words the start may be;
   after the first, those reading more keys go first (`by_keys_read`, after the habits and before phrases, emoji,
   常用词, coarse words and 往后排 are placed, so learned order holds only among those reading as many and those keep the places they are given; tables,
   strokes and handwriting keep theirs); picking a partial one keeps it and reads the rest after it. Committed text becomes the context
   of what follows; `Predictor` offers next words (联想) until a key is typed. The input keeps a
   cursor (`Action.Cursor` from a tap on the preedit, `Action.Step` from an arrow): keys go in
   and backspace deletes there, and the input is read again whole, as if typed so (the decoder
   searches again from the first syllable that changed). A piece picked whose keys that changes is
   dropped; `PreeditPlaces` says where each place of the preedit is in the input, syllables
   spaced or spelt out (双拼: the first key's letters are the initial, the second's the final, `Segmenter::first_key_letters`;
   a zero-initial key that is not the vowel shows none, so the place after it is right before the syllable; a tap within
   an initial or a final goes to its nearer end, one right before a syllable before its keys); a step passes the input
   places no preedit place is (a trailing `'`, the second `a` of `aa`) or that the start is drawn at too. On the nine keys a syllable taken puts the cursor past it if it was in
   or after its digits, and backspace gives it back as the keys pressed (below). A tap on a piece picked, or a step
   left past the input's start (`PinyinSession::hold`), goes back to it: the pieces from it on and their keys are
   set aside in `Held` (the preedit drawn as it was), the piece's own keys read alone with what it is now first, as
   nothing learned (`pinyin_read`, after `by_keys_read`). A pick there as long keeps the pieces after it, a shorter one
   leaves their keys to read; Backspace there, or at the input's start with no hold (`pieces.pop`), takes the pick
   back with no key deleted; a key typed goes in after the piece, the later pieces back to keys (`let_go`). A pick
   there is learned as a correction of the engine's own first for those keys (`Read::offered`), not of what the piece
   was. What a table's lookup hands back (`LookUpSession::hand_back`, 拼) puts the held pieces and keys back first. The stroke filter keeps what
   a pick used through it (`Cursor`, `Step` keep `used`); a pick made again replaces what the old one used
   (`Filter::unpicked`, `Session::piece_held`). The code row's tap, its growing
   while the cursor is amid the code and the magnifier of a finger held on it are `youmo_board::code_row`'s
   (`tap_at`, `enlarged`, `magnified`, `magnifier_top`, `magnifier_left`), the same on the three platforms.
   **A syllable changed alone** (0.8.0, `session/marked.rs`): `Tap` puts the cursor where `Cursor` would and lists the
   syllable there: its characters, and on keys of several letters its other readings. What is chosen is a `Fixed`
   (its span of the input, the reading, the character), and the graph is read narrowed by them (`Hold`: no edge across
   the syllable, its own cut to the reading and its fuzzy partners; a word over a chosen character must have it there).
   With none fixed the graph is the one of before, so nothing typed without a tap reads otherwise.
   On keys of several letters (`Segmenter::bar`) a syllable typed whole lists the characters of every reading its keys have
   over the same span, as those keys typed alone do (`Mark::mixes`, `read_any`: its own reading may come of a key
   corrected, the others only of the keys as typed); one typed by its start, and 26 keys, list its own. The order is one rule for
   all of them: the character shown, then by what stands on both sides. The decoder's first 64 are weighed anew
   (`Sides::order`: the n-gram over the text with three characters each side, on top of what the keys cost the word,
   where the finger fell and a fuzzy sound among it) and the small model picks among the first five with the same
   three after (`read_after`: with more it takes longer and picks no better); the rest follow as the decoder has them.
   The character shown is put first though it is rarer than all that is read yet: Space picks the first, and must
   change nothing. What habits put first and pins are placed after that where the syllable is the input's first, as nothing is filed
   after a syllable not committed (`ranked_after`). With no small model (低档) the decoder's order stands: it looks before only, and is the
   better of the two there. No places are kept for the shown reading, since the wrong character is of another reading
   as often as not: its own characters alone are the first reading at the left, which tapped keeps the syllable
   listed and changes nothing (`Mark::own`, kept as the cursor moves in it, and by the strokes and tones drawn; a zhuyin syllable of one key
   stands there in place of the initial that shows alike; under a fuzzy sound the first is the reading typed, `own_reading`).
   Another reading taken there is what its keys read from then on. A character chosen keeps the reading shown if that
   has it, else brings the first of its own (`read_of`), which is what is learned.
   Measured by `youmo-eval mark-readings` (where the character meant is listed, each keyboard; run it before and
   after a change to the order). Shells draw what they are given and know nothing of this. Tests: core
   `pinyin_typing::mixed`, `pinyin_typing::marked`.
   Backspace takes a
   change back whole while nothing was typed since (`fix_log`, a reading taken off the left column too); a key or a
   Backspace within a fixed syllable lets it go.
   After that a Backspace with the cursor at the end of a reading taken, or past the separator the engine put after
   it, gives the reading back (`NineKeys::give_back`): the keys as pressed in its place, its separator gone, the
   cursor at their end, no key deleted. Without it the only way back to every reading was to delete and type again, as
   the engine's `'` deleted alone left the letters. A character chosen there goes first (`take_back_fix`); a letter or
   an initial taken is the same; where the readings leave their keys in place (双拼's groups, 乱序17) one taken over
   another goes with it. `Taken::stands` says whether one is still as it was taken: not one with an edit within its
   letters (`cut`), which are deleted one by one, nor one with another taken over it. What comes after stays: readings,
   characters, tones, keys put in order with a syllable since taken or held. A 分词 pressed is the user's, and so is the
   engine's own once 分词 is pressed on it (`keep_added`): it goes alone. The segmenters read a taken syllable's
   letters up to a separator, so there is always one between two: a 分词 deleted after a taken syllable stays in the
   input as the syllable's own, drawn as a space (`own_deleted`, `unseen_at`), and a key typed right after the letters
   goes past their separator (`past_taken`). Letters left by an edit within one have no such care. At the input's end
   the last reading taken goes back first wherever it is, if the input is as it left it, but not over a 分词 pressed
   there; the pieces picked over it go before it, one a Backspace, the reading staying taken
   (`last_start`). One given back is no longer in `NineKeys::takes`, so the bar's habit does not learn it. All shells
   send ⌫ as it is; a ⌫ held ends at nothing typed, each giving back one thing done or one key. Tests: core
   `pinyin_typing::marked` (T9-121–123).
   It lives with the session, so a keyboard made anew (a turn) keeps it, as it keeps a pick.
   What it commits is recorded as corrected against what stood first before the first correction of the input, by
   syllable (`session/stood.rs`), taken at the tap: once one is listed or fixed, the first candidate is what the user
   made of it. The same for a reading taken off the left column, piece picked before it or not; one edited within stays
   taken while letters of it are left. Typing on after a reading taken that changed no character of the first
   candidate (the one that stood there, or its initial) lets its note go: what is typed may still change its characters,
   and nothing was corrected. A syllable typed after that
   counts as it stands now. Such a pick never has `Row.OWN_FIRST`: the first of what a change left is not the
   decoder's own.
5. **Learn.** Each commit is a record in the learning record (`learn/LearnLog`, `learn.log`; the
   reducer `LearnState`): rows by code (the keys typed, per input method) and the word before
   (`LastWord`: the last word of the model's reading of the text, `TextWords.boundaries` as 联想 reads
   it, or a word of the user's ending it at one of those starts; the same for a commit and a lookup). The
   candidates are ranked by them (`habit_ranker`, through `session/HabitOrder`): the user's first
   under (code, word before) after two corrections, a word corrected to twice and used more than
   the decoder's first across the words before, then the words used there, the user's own words,
   the decoder's; a pin in front. Text kept as letters (`Item.letters`: a Latin word, keys as typed) is put first by no
   correction, so use brings it to second at most; where the decoder has it first, only the user's first there passes it. What deleting,
   屏蔽 and 往后排 do is under [Long press on a candidate](#long-press-on-a-candidate); that a deleted word stays away, and what
   brings it back, under 笔画's [After](#笔画-the-stroke-input-method), pinyin's rule too. A glided input (`PressedKeys.glided`) has no keys: its picks are filed under the
   words' full pinyin (`CommitRecorder.code`), and its levels, pins and demotions under the full pinyin its letters
   spell exactly (`HabitOrder.code`; 双拼's and the nine keys' glides too), so a glide ranks as tapping that 全拼
   does; a fuzzy-read word picked there is filed under its own reading. A word demoted there (往后排, `LearnState.demoted`, event `Demote` 18, row
   `DemoteRow` 50; pinyin's by text and reading under the keys pressed, a table's and the strokes' by the
   simplified text alone) leaves the first page once, as a list is made (`session/Demotions`: what was handed
   out never moves, a custom phrase at its order keeps its place), till a PICK row of it under that code
   (`LearnState.commit`, `habit_ranker::matches`; undoing that commit demotes it again) or a pin of it there
   lifts it; the first page alone offers it (`offer_rules`), English, handwriting and a glide's other readings never. Text of none's (2–4 Han characters) committed twice within 30
   typing days becomes the user's word (`Mine`, never expiring). The decoder's and 联想's counts
   are the words' uses in the last 30 typing days (`user/HabitCounts` fills `UserModel`: all anew
   on a new typing day, a forget, a word no longer the user's or a rewrite; a commit's words and a word formed, with
   its pairs, alone; an undo's words and pairs, with whatever else a count from scratch would then change:
   `HabitCounts.undone` keeps `behind`, the words before a pair held to their old count, and the model's ids given since,
   and counts all anew where an id went). 联想 is ranked the same way, for every input method (`session/prediction_order.rs`: the
   predictor's best 30 under the code `pred:<the word before>`, nothing before it), its picks filed
   by their text alone, so they move neither pinyin's order nor the decoder's counts; a word put in
   right after another 3 times (`Predictor.PAIRS`), any way, is offered after it (`UserModel.for_each_predicted`,
   counted apart from the decoder's pairs, which leave out words of no reading), one turned off
   there (不再联想) never. A whole commit of 3 to 12 letters (`learn/Phrases`) is counted as a phrase
   (`LearnState.phrases`, snapshot row `PhraseRow`, type 49; a 联想 that went on with one counts it through
   `Commit.continued`, appended); not one of Chinese numerals alone (`Phrases.NUMERALS`: 一二三, 幺三八,
   贰仟伍佰; a number put in as words, user 2026-11-02), one with other words in it is (三个人). Used whole 3
   times, the rest of it (2 characters or more) is offered first
   after the text before ends its start from a word's start, covering the last word put in
   (`user/Continuations`, kept in `UserModel.continuations` by `HabitCounts`; U-73): at most 2, in front of
   the words but a word the user put first there; two phrases of the same rest, once (the one used most).
   After a word the model has not (the user's new word, a rare one: `prev` `NO_WORD`), the phrases alone,
   filed after the text put in last (`Predictions` keeps it while the text before ends with it; pinyin its
   own word), so a pick of one is learned. A backup (`learn_backup::backed_up`) leaves out a phrase used once
   (user 2026-11-02, C54): most whole commits are never put in again, and the tables and handwriting kept no
   sentence before (S8), so a file the user hands around holds only those used again; the phone's snapshot
   keeps them, as the count must reach 3 across days and a fold keeps only the snapshot (the tail is the
   last hour's commits), and a merge leaves the phone's own as they were. 退回恢复前's copy
   (`BackupHead.BEFORE_RESTORE`) keeps them: the phone's own file, never listed nor in 备份全部
   (`Backups.DIR` is left out), laid over the learning whole by a revert. A 备份全部 where
   the engine gave no backup (`PortableBackup.export` with no `learning`: the record unreadable, say)
   carries `learn.log` itself, all of it: kept so as not to lose the learning, as a parse of the file
   would fail as the engine's did. Only the start is looked at, not what is before it (C51):
   a sentence never typed that starts with the same word gets the phrase first, in place of the word it
   wanted. Measured by `predict-learn --continuations on|off` (top1/top5 on held-out sentences after the tune
   half is typed three times): pinyin-chat 12.9/28.5% → 6.1/25.3%, pinyin 20.4/40.9% → 14.0/37.1%; the
   sentences typed, 36.4/62.0% → 55.8/74.8% and 58.9/83.8% → 73.6/90.2%. The user kept it first (D-C3,
   2026-11-02) at that cost. Turned off everywhere as `NoPredict("", phrase)`; deleted as a
   `PhraseForget` (event type 16), its count alone: a word of the same text (added by hand, imported, a
   table's saved, learned) is not touched, nor do the tables forget anything, so the undo chip takes it
   back (a `Forget` would take the words with it, past an undo). A word's `Forget` leaves the phrases (C52). It takes, beside the text's own rows (its stats, uses, firsts, pending, `Mine`, pairs into and out of it), its pieces' habits of following each other in it (`LearnState.within`: a pair `prev→next`, or a first's or correction set's word after `prev`, whose `prev + next` is a stretch of the text): 莫 then 猴 picked apart made 猴 the first after 莫 and paired them, so the next round's pieces were no correction and counted apart, and a deleted 莫猴 came first again. Each piece's own rows (its uses under its keys, its uses, firsts after other words) stay; a pair of the text's stretch learned elsewhere goes too. No new record: a `Forget` replayed means this, an older build's (or a downgrade's) less. Where nothing is learned (`Session.learning` false) the habits still rank, after no
   word, and nothing is recorded. A pinned sentence the model has not as one word is put in as
   the fewest of its words. `Session.why` (为什么排在这, U-81) says a candidate's tier and uses
   under the code of the level that ranked it, a prediction's under its `pred:` code; a candidate
   no level ranked says nothing, and its menu has no WHY.

### Sentences of the user's dictionary (长句联想)

The decoder reads no word past the input's end, so a sentence the user added (or owns, or imported) of
`LongWords.MIN` (5) syllables or more is found apart: `LongCompletions` (`UserModel.longs`) keeps two
`LongWords`, each an `IntArray` of entries sorted by syllables (a start is a range, the next syllable a narrower one by
binary search; sorted by the first four packed into a long beside the index, ties by all), the user's own (`chosen`, or a
dictionary word added by hand, `TypedNodes.added_by_hand`; rebuilt only as such an entry comes or goes) and the
imported-only (places alone, the text and reading read back as found; as `ImportedWords.version` moves those come since
are sorted and merged in and those gone let go, all sorted anew when a gone place is taken again (撤销, a file imported anew); skipping one the dictionary, a merged file or the user has as another
word, as `ImportTrie`, as found). `UserModel.completions` walks
both from the graph's start along every edge and match but `RAW`, a slip (`NEIGHBOUR`) and, in the imported one, an
initial alone (`INITIAL`, `ABBREV`); at the graph's end it takes the entries below the node, not at it (those are the
decoder's). At least `LongWords.TYPED` (3) syllables, one more where an initial alone came before the last; an import
on a keyed keyboard 4 (`long_placing::imports_typed`; 大千's one symbol a key counts as letters). Each tree's walk is bounded
(`MAX_WALKED`, 512 steps; 64 taken, those turned down not counted); 2 000 added and 100 000 imported cost some 10 µs a key
(random readings of 20 syllables, far denser than real ones), 420 KB, a build of 5.5 ms warm (7.5 cold) and 3–4 ms a
batch merged in on a desktop (`a_keys_search_for_a_sentence_is_bounded`; at 20 000: 3–6 µs, 100 KB, 3 ms). Both are made or brought
up to date whenever a pinyin field that learns reports its text (`Engines.context`: its start, and the report after a long
sentence is learned or a list imported; unchanged, they are reused; on the fcitx thread, only where the user model is made
already: making it reads pinyin's data), not at its first key: 99 583 imported entries of 5–12 syllables cost the first key
27 ms on an arm64 emulator before, 79 ms at the field start now (medians of 15, the warm-up reading pinyin's data alongside);
with no model made yet the first key makes them. Each is checked again
as found: still the user's or imported, not blocked (`blocked_entries`, a dictionary word at its node); one text in two
readings is offered once, the user's or the most used.

`PinyinSession.decode` asks for two where `learning` (none in a field that learns nothing; with the habits off the
user model is fresh), the keys not glided and `long_phrases` (off for a table's pinyin lookup). `long_placing` puts them
after the first `HabitOrder.order` read (or its pin), before the custom phrases, emoji and 常用词 replacements are
placed, so those keep their places; first where `Habits.pinned` or `Habits.first` under the level's code and prev
names the text (`HabitOrder` cannot walk a reading longer than the graph, so it never ranks one). They are never the
preedit's reading. `entries`/`entries_and_slips` give the entry itself, so a pick learns it as any word at its full
reading under the keys typed, and pin, forget and block work as on any word; `why` says `Why.long`
(`LearningMenu.Reason.LONG`), and the copied report (`learning_ops::report`) says it as its length alone.

Since a sentence added by hand is read with no pinyin given, `EngineAssets.MAX_WORD_CHARS` is 32; the pieces looked up
stop at `MAX_PIECE_CHARS` (8, no dictionary word is longer), so an import of thousands of long lines makes some hundred
short pieces a line, not every piece of it.

### Kept in sentences, taken back when deleted (U-08, U-03)

- **Kept in sentences** (`session/Enforced`, from `HabitOrder.enforce`): pins and the user's firsts
  of two or more characters (a first only after its word), and a word added by hand that is the only
  word over its keys (`Decoder.arcs_between`; where those keys read whole, 双拼's arcs over a key read alone
  are not counted, so a word typed so read leaves the added one alone there), are put into the decoder's sentences where the
  sentence has word ends at both of theirs; two that overlap, neither. Of `more_sentences` (the beam's),
  those that hold one, put in or there already (`Enforced.holding`; the decoder's 张小明|同学 goes as the
  word 张小明同学, the same text, since a commit learns that reading), go first, at most `PUT_FIRST` (2), the
  beam's first of those split into syllables as the decoder's own first sentence is (`syllable_ends`, the
  user's 「切分得和解码器第一一样才提前」: guo xi an waits on guoxian where the decoder reads guo xian, and leads
  on guo'xi'an); one put into a sentence and split otherwise goes after the sentence it was made of. The rest
  of those that hold one and those that do not show one follow as one, in the beam's order, each text once
  (the one holding the words where both read the same), as many as there were texts with every sentence put
  in, at most as many as the decoder gave: the first word or character moves down by the two put first, no
  more. Where the decoder's first sentence holds them as it reads, with the same words, and no kept word
  missing from it goes into another of its sentences (`Enforced.others_go_in`), `enforce` changes nothing
  (the user's 「如果解码器本身就会把它排到第一个，那我们为什么还需要加额外的步骤？」). `enforce` returns how
  many go first. A kept word is the user's choice, no ban on its keys' other readings (「油墨后」 added by hand
  once left 「幽默后」 nowhere on youmohou, nor 「幽默后了」 on youmohoule). The two stay ahead of every other
  sentence: the sentence model picks once over the decoder's order and its pick goes first of its block
  (`rerank`; the large model's count and its agreeing with the first go by the whole list), and after the
  habit order, then again after the rare-character hold-back (`CoarseCandidates`), the common words'
  replacements and the aside candidates, the two blocks are put back into the places they hold
  (`Enforced.in_blocks`), each in its order there; within the rest the habits and the hold-back rank those
  with the word and those without alike. A demotion, the user's word on that very candidate, still moves it
  past the first page. A pin or first over the whole input is not put in (it is first already, however it
  splits: 西安 picked twice on xian is the user's reading of those keys) and its sentence is one of the two.
  A word added by hand over the whole input is put in (U-65: first on its own keys).
- **Taken back** (`session/CommitJournal`, held by `CommitRecorder`): a session's last 16 commits as
  written, and how much of each is left. A Backspace the app took takes a code point while the
  journal is verified; a commit gone whole goes to an UNDO (`LearnLog.undo_recent`, the tail only)
  at the next action that is no context, and the next commit typed again for it at the same place
  is a correction there (`Retype`). A host context checks the journal: it verifies it if it places
  the cursor exactly, and may show commits deleted whole (a cut, a selection's Backspace, read with
  `after`), which are taken back the same way; anything else drops it all. The rule is "in doubt,
  no UNDO": an UNDO cannot be repaired, a missed one costs little. So the host tells `started`
  (another field, by `FieldPolicy.focus`'s name), `after` (the text after the cursor) and `selected`
  (`Action.Context`); an empty `before` is not known; text read in full is all there is; an
  unverified journal reads no deletions; a field emptied (`cleared`: read empty on both sides, with something written
  in it that no Backspace or cut took, however long ago) takes back only
  what Backspaces deleted one by one. 拆字's lone U put in with the key after it is the app's text: the field unverified.
  `LearnLog.rewritten()` (a rewrite) changes `rewrites`, and every journal drops.
- **The same for handwriting and the tables** (F2655): `session/FieldJournal` is the journal with
  its plumbing (dropped on a rewrite or learning off, the UNDO, `simplify` on both the commits and
  the host's text), held by `CommitRecorder`, `HandwritingSession` and `TableSession` alike;
  `FieldJournal.before` is what every action tells it first. A 联想 pick is journalled with its
  record (`Predictions.picked`). Handwriting's retype is `Retype.match_keyed`: each deleted commit's
  pick rows in turn, a character each, taken where it is among what that character's ink read as
  (kept by the commit's record, not its seq), under the deleted code with no word before; a run
  ending inside a deleted commit goes on at the next commit. Tables need no matcher (形码看键): the
  same keys again are the same code, whose own pick row is the correction; other keys are new
  input. A table's pinyin lookup is journalled with the lookup's record (`Session.lastCommit`); a
  glide's held-back word as text of its own (`TableSession.heldBack`), nothing to take back.

### Rules in the decoder worth knowing

- **Counts and short input.** The user's counts apply on paths of two or more words (`UserScorer`,
  MULTI) and never on an arc with a short edge (简拼, a partial or extended syllable, look-ahead):
  under 简拼 the first is the model's alone, what was typed in full never moves it (D32). The
  user's own words come next to it there by the ranking, not by the scores. Do not add per-case
  boosts or global penalties for "my word should win" (both were tried and lost on the sets).
- **Keys read alone** (双拼, all four keyboards). An arc carries
  `ALONE` where its path reads a key alone and `SLIPPED` where it reads a slip too (`Lattice.mark`); `takes()`
  holds back only `SLIPPED` under a code read whole. The words from the start are the best `DEFAULT_WORDS` (64) by
  score and, where the graph reads keys alone, up to `TYPED_SLOTS` (8) more of the words typed read with no slip
  (`ranked_words`): on the grouped keyboards a word typed is otherwise not among the 64. The slots stay right after
  the first 64 whatever more is asked, so a list read further (`PinyinSession.read_until`) begins with the one before. Over a key alone the
  decoder walks the dictionary node's children that have a word typed below (`LatticeBuilder.collect_typed`,
  `UserWords.next_typed_below`, `TypedNodes.next_below`) instead of looking up each of the key's 20–60 syllables;
  a reading (`Spelt.steps` in `session/reading.rs`) walks a node's children the same way where they are few (`WALKED_PER_MATCH`),
  over every edge, each match with its child. The lattice is
  the same either way.
- **The code row's readings, kept** (`PinyinSession.Shows`, every pinyin, 双拼 and 注音 session). A dictionary
  word's reading is only the graph before its end (what `SyllableGraph.same_until` compares: each edge's end, kind,
  matches with their flags, slips, the weights against it (`edge_against`) and the input under it) and the session's fixed settings (`keysShown`, `spell`,
  the keyed keyboard), so it is kept from key to key and dropped from where the graph changed on; a user's word,
  read through the user's dictionary, is read anew each time. Whatever `shown()` or `reading()` comes to read
  `same_until` must compare too (`readings_kept_from_key_to_key_read_as_read_anew`: random keys, places, edits, cursor moves and picks
  on eight keyboards, held to a session reading every word anew).
- **Across one keyboard's spellings** (U-20, D32 B; the user's rule in docs/pinyin.md 完整拼音和简拼).
  Not in the scores but in the ranking (`habit_ranker::spellings`): `SpelledForm` tells a code's keys
  as the full spelling, the 简拼 (a key a syllable) or a part of a word of two syllables or more, by
  their count alone (fewer keys than syllables: none). A word used ≥2 times spelt in full on the same
  keyboard (`Kinds.keyboard`: 连按 is the nine keys') and not under the code goes up to third under
  its 简拼 or a part (fourth behind a pin, after any floored word; one already in the first three stays);
  one corrected to under a 简拼 is no lower than second spelt in full or in part (right after a pin),
  the floor before the lift. A word moved so, or held at its place so, shows `Tier.FLOORED` or `Tier.LIFTED` (为什么排在这, and `kept` holds it
  in a sentence's first page). Counted from the STAT rows as they are: `LearnState` keeps them by word
  and, for full and 简拼 codes, by keyboard and first key (`SpelledForm.filed_under`: the nine keys by
  the reading's first letter, so 连按's letters and digits meet), so nothing is rebuilt after a commit;
  the map of the rows and the three indexes share one `Arc<StatKey>` a row (each its own copy was most of the record's
  memory); no record of its own, no format change. `HabitOrder` walks in such words the decoder lacks, where
  `SpelledForm.spells` says the keys start each syllable in turn.
  Measured (2026-10-24, on the JVM, the Kotlin engine's `ime-eval learn-log-bench`, in v0.7.3 and not ported, 200,000 commits over 365
  days): a key typed with the record 0.81 ms before and after (v0.3.2: 0.81); the words of one first
  key and their counts, as the first key after a commit finds them, 0.13 ms (an index rebuilt per
  commit, as first written, was 2.2 ms; both timed `spelled_from` then `spelled` per word). The two indexes hold only rows of words of two syllables or
  more spelt in full or by 简拼: on the bench, where every row is one, about 1 MB of heap for 4,865
  rows (state 10.7 MB with them, 9.7 MB without). `youmo-eval learn` held-out was unchanged by the rule (90.3 / 91.1 / 90.7 before and after),
  as it reads only the first, which this never moves; learn-ux `spelled.txt` passes 9 of 9.
- **Layers.** The dictionary has layers (`WordLayers`: the base from libime, `new` from
  `lexicon/add.tsv` via the word pack, `latin`). Imported dictionaries are merged into the base only
  (`ImportedDictionaries.migrate` moves those an older build listed in `.new-words` there and
  deletes the list); the settings show the built-in new words as part of 基础词库. `LayerPrior`
  adds one log10 value per layer: the app's is `NEW_WORDS` (+0.5) for `new`, wherever a word is scored, so in
  sentences and among single words alike; picks do not move it. The layers are no tiers: the new-word lexicon's, the
  base's and the merged ones go by score together. The numbers: `youmo-eval ksc` with
  `--user`, `--merged`, `--imports`.
- **Imported dictionaries: analysed, then compiled** (D5, D6). A file for either dictionary is read
  through by `DictionaryFormat.analyse` before a word is imported: charset (`text::picked`: UTF-16 by its BOM or
  plainly without one, else strict UTF-8, else strict GB18030), Rime's `---`…`...` header, and from a sample of ~2,000 lines spread over the
  file which column is the text, how the pinyin is spelt and what the numbers are. Anything unsure is
  `Refused` with a reason (格式不支持), never imported half right: a second layout or kind of number
  over 2% (1% for numbers), initials only, more than 2% of all lines unread, the sample's characters
  mostly not having their pinyin as the base dictionary reads them (`MISMATCH`, GB18030-decoded files only: Big5 decoded as GBK,
  or no Mandarin readings), more words than `DictionaryCompiler.MAX_WORDS` (`TOO_MANY`). `analyse`'s
  `write` callback gets every word read with its pinyin, in the one form the sources keep (`text pin'yin weight`);
  with `guess` (the app's: `HostApi.pinyinsOf`, i.e. `EngineAssets.pinyinsOf` with a stray first, as the user
  dictionary's import reads words alone) a line that is a word alone gets the reading guessed for it,
  `GUESS_BATCH` words a call, and one it has none for is skipped (`Detected.unguessed`, said in the dialog, not
  held to the 2%; a batch whose guess throws, but for a cancel, is skipped so too). A GB18030 file whose words
  alone the guess reads fewer than `AGREE` of is `MISMATCH`, and with a guess too many lines of no word are
  `UNREADABLE`, not `NO_PINYIN`. The app guesses only for a file that may go into the base, its wait on the
  host stopped by Cancel or the page going and given up after 15 s (`PinyinDictionaryFragment.guessing`);
  the app writes them to the file `PinyinDictManager.Prepared.lines`, which the import reads. The app (`PinyinDictManager.prepare`/
  `importPrepared`) keeps the texts in `dictionaries/` gzip-compressed (`<name>.txt.gz`, off
  `<name>.txt.gz.disable`; rime-frost 84.5 MiB of text to 23.6) as sources only and compiles those on into
  `merged.ymd` (`MergedDictionary`, `DictionaryCompiler`) on one thread for the process; the engine
  maps that file and never parses the texts (0.3.1 did, at each focus, and ran out of heap on 1.9M
  words). The compile runs in the keyboard's process, so what it holds is bounded whatever the words (`BUDGET` in
  `dictionary_compiler.rs`, some tens of MB): words past it are sorted in runs written beside `merged.ymd`, merged,
  and the file is written a section at a time, its bytes the same at any budget. `merged.ymd` is a cache of the sources: out of backups, free to change layout (bump
  `DictionaryFile.VERSION` and `MergedDictionary.REVISION`), made again from them. A stamp of the
  sources' names, sizes and times says when to compile again; a stale file is
  used until the new one is made, then the engine is reloaded (once the host is ready, where it is still starting:
  its engine may have read the additions before the file was there). A plain `<name>.txt[.disable]` (0.3.1
  and 0.3.2 kept them so, a restored older backup brings them) is converted to `.gz` on the compile
  thread at the top of the next compile, shown as its first stage (`MergedDictionary.Step.CONVERT`);
  a `.txt` is always whole, so it is converted again over a same-name `.gz` (a kill between the
  rename and the delete, an older backup restored over this build's files). Every create, rename and
  delete of a source is under one lock (`ImportedDictionaries`'), gzip and deflate outside it into a
  `.tmp`; see [pitfalls](pitfalls.md) for its order. The user dictionary holds at most
  100,000 imported words in total (`USER_MAX_WORDS`): the file's words plus those of earlier
  imports still kept (`ImportLayer.Batch.left`), as its imported words are in the heap. A file
  refused for the base (`Refused`, imported line by line) counts its non-blank, non-comment lines.
- **Imported words** (U-101, U-102). Another input method's list read into the user dictionary
  (`word_import::import_words`, `Lexicon.word_import`; the user's own export, `word_list_files::export_mark` with `old`, is added
  as before) is a batch in the learning record (`ImportBatch`/`Imported`/`ImportUndo`, rows
  `BatchRow`/`ImportedRow`; `ImportedWords` in `LearnState.imports`, `plan` orders a batch by the
  file's count, `import_files::frequency`, a .scel's by its own via `import_files::Scel`; a list's word
  the dictionary has in any reading, or a line of no Chinese, is not taken). `ImportedWords` keeps
  them packed (text, syllables, batch and place in arrays; a place never reused, a word taken out
  only marked gone, so 撤销 puts the same places back from the record's own bytes), one instance
  shared by `LearnState` and `UserModel` (`attach_imports`, from `HabitCounts.attach`, so a model made
  again has them). A rewrite of the record (an undo, a clear, a restore) makes them anew, their places
  numbered again: the model is made again, and the sessions (`Engines.invalidate`; review-G M1). A
  restore (`backup_merge`) puts every batch first, the phone's of an id before the backup's (renumbered
  unless the same file, day and count), then the phone's words, then the backup's. A word more than one
  batch brought has an `Imported` record, and a snapshot row, of each: it counts as the earliest's (its place, `left`), and
  goes only with the last that has it, or as the user deletes it. The batches past a word's first are a list beside the
  places, `imported::MAX_SHARED` in all; past it an import leaves such a word out, and undoing the earlier batch takes it. An
  import tells how many words are new; a file imported again as it is makes no batch. Builds before 0.8.1 read the first
  record of a word alone, so one that folds the log after the earlier batch was undone loses the word till it is imported again. U-86's 全部清空 drops the batches with the rest. Their ids are `UserModel`'s past `vocabulary.size + 2^28`, one per place; they are
  not in its trie but in `ImportTrie` (`UserWords.start_words`, packed arrays, made again when the
  imports change: by the warm-up between keys where the field types pinyin, else at the first pinyin key; sorted as the long
  ones are, `long_words::sort`, and the dictionary's words left out in one walk down its nodes, the sorted readings
  sharing their starts), which `LatticeBuilder.collect_start` walks from the lattice's start alone: arcs
  flagged `START_ONLY`, which `BeamSearch.extend` skips, so such a word is never inside a sentence or after a
  word, nor in handwriting's sentences (C19), scored as the model's unknown word and
  `Penalties.imported` (-2) below. Owned, added by hand or listed it is a whole word in the trie
  (`UserModel.settle`) and out of `ImportTrie`; out again as that ends, never dropped while
  imported. `habit_ranker` puts the `IMPORTED` tier before the dictionary's words of the same length
  (`Item::length`; a table's compare whatever their length) where the keys spell every syllable whole as typed
  (`Item::spelt_out`); one read by a lone key, a fuzzy pair or a typo goes
  after the last dictionary word spelt exactly as the code (`Reading.exact`) among the first `IMPORTS_AFTER` (16)
  of them, after those if none is (so its place does not hang on how many were read: `sj` spells hundreds). It is
  ordered by batch and place (D24), and never takes one as the original first (D23), nor where that is put back, blocked or held while another of the dictionary's (in a
  table, the table's, ahead of the user's words too) reads the same keys; `HabitOrder` puts in a
  page of them a level. Committed twice it is the user's (`Mine.FORMED_FROM_IMPORT`) and leaves the
  tier. It is no voice hotword (`userWords` leaves it out) and not in the test-only text export (the user's export is the FXLB backup, which carries it and its
  batch); the tables take it
  as a dictionary's word (`UserModel.listed_texts`, below). `ImportLayer` lists the batches (词库与短语
  → 导入的词) and undoes one (`dropImport`, the user's words staying), putting it back for 撤销
  (`restoreImport` by batch). With 100k imported: +23–27 MB retained heap, +0.3–0.5 s to open.
  Import records carry no minute; `LearnLog.fold` dates one as the record before it, so a tail of
  imports alone folds.
- **Coarse words** (`CoarseWords`, list `core/src/runtime/coarse.txt`): never predicted, `PENALTY` lower in
  the decoder, a candidate with one goes past the first page, English never corrects to one. Once
  the user typed one (committed it once) it is theirs and none of this applies: it is ranked and
  predicted as any word. A coarse character chosen for its syllable was asked for too, and is not held back; a coarse word with a
  character chosen is not only where nothing else reads all the input (`CoarseCandidates::asked`), so that choosing 你
  brings no such sentence first, and the code line, which reads by the first not held, shows no raw keys. What goes on the list, and what stays off (words typed on purpose, plain
  anatomy, words common in another sense), is the file's header; single characters are on it too (a vulgar
  character the web made common, such as 肏 or 艹 for `cao`). An `a b + c d` line spells out every pair (操 草 艹 日 with
  逼 美女 妹妹 …): the engine puts such spellings together from single words, so a run of a candidate's words that
  makes one holds it back too, and 联想 offers none that makes one with the word before it (你妈 after 艹) but where the
  user put it there (`Predictor::makes_coarse`). The model has no n-gram of them (`lexicon/apart.tsv`) but the pairs
  read and kept (`together.tsv`: 的 after 傻逼), so otherwise 联想 goes on neither to nor
  from one. A `= word` line
  (`coarse_alone`) counts only as the whole candidate: 鸡吧 waits, 买只鸡吧 does not; it is not
  predicted, and handwriting reads it lower as the whole of what is written.
- **Misreadings** (`lexicon/misreadings.tsv`): a word is also under its common misreading, a tenth
  as likely, and its candidate then shows the right reading with tones when the typed letters fit
  a misreading and not the reading, syllable by syllable, each by a start of it, the last ones
  maybe untyped (`xxxuez` → 莘莘学子 shēn shēn xué zǐ; `shu` for 说服 none); a misreading typed whole shows it
  even where it starts the reading too (`le` → 嘞 lei). A label only, in
  `hint()`: it ranks nothing; the misread entry itself is what offers the word. A character has them too (唔 ńg, typed
  `en`), its other readings as they were.
- **A character's readings** (`lexicon/char-readings.tsv`): each reading has its own weight (libime's third column,
  log10), added to the character's one frequency in the model, which knows no readings: `LatticeBuilder` puts it on the
  arc, `Decoder` adds the model's score after the text before, and the characters of a syllable come in that
  order (`youmo-dict` stores each syllable's words by the two summed). The sentence models then put one of the best five first,
  by the character alone: a rare reading of a common character may need a weight that leaves it out of the five (着 zhuo).
  The weights' codebook is fitted to those the dictionaries list, corrected or not, so a correction moves no other
  word's weight.
- **Tones** (`engine/reading/`, the tones sections of `pinyin.data`, `ToneTable`): each character
  read as a syllable has a usual tone and the tones it may have (Unihan's, the likeliest list first;
  a character alone in `lexicon/tones.tsv` sets its usual one, 谁 shéi); a word whose tones are not
  its characters' usual ones (爱好 ài hào, ~4,800 of them) has its own, kept by word id and reading.
  Later sources win: phrase-pinyin-data, then `tones.tsv`, then `misreadings.tsv`'s readings. Words of
  the dictionary and phrase-pinyin-data go through a rule (`PinyinBuilder.ruled`, `lib/engine-rs/dict/src/pinyin.rs`): a word no source lists takes the tones of
  the longest listed word it ends with and of the longest it begins with; where the two share a character the likelier
  split's by the word model (多少|年, 更改|为, 好|奇怪); a final 为 is wéi (but 因为, 正因为). Held out, 92.4% of
  phrase-pinyin-data's 26,688 words of three characters or more come out as listed, 91.2% by the ending alone. `tones.tsv` is curated and taken as
  written. Then no word keeps a 轻声 (the user, 2026-11-02: every reading in its characters' own tones):
  a syllable any source reads neutral takes its character's usual tone (东西 dōng xī, 桌子 zhuō zǐ,
  记得 jì dé), unless that is the neutral one too (的, 吗, 们: no other to take). 一 and 不 are always yī
  and bù (no sandhi). `ReadingTable` is the interface (one table
  now, `mainland`), `Zhuyin` the syllables in zhuyin, `ToneMark` the written forms (hǎo, ㄏㄠˇ, ˙ㄗ).
  `youmo-eval readings` measures it on `lib/ime-eval/data/readings/chat.tsv` (500 hand-checked words; a
  release needs 98%), read by text or, `--typed`, by the syllables the list gives. That set is the test
  set: nothing in `tones.tsv` is taken from it. The sets are simplified text, so the measure reads them
  without the app's traditional-to-simplified step. A syllable the list reads neutral is right in any
  tone of it: which tone is the character's own is the data's to say.
  候选词注音 (`EngineSettings.candidateReading`, off by default) puts `readings` on each `Snapshot` and
  `Choice`: one string a code point, by `CandidateReadings`, from `Session.readingOf` (pinyin's words as
  typed) or else the text. A character whose tone is not known is its syllable toneless in pinyin and
  left empty in zhuyin (where it would read as the first tone); a word's last 儿 is 儿化's r (哪儿 nǎ r) but in the
  words where it means child or spells a name (`CHILD_ENDS`: what 女儿, 婴儿, 宠儿 … end, 孙女儿 not; `CHILD`: 幸运儿,
  香奈儿 … whole), ér there; read by its text, a character takes a
  dictionary syllable of known tone first; with readings on in the pinyin style, every cell keeps the
  reading line above, so one without a reading (an emoji, English) sits on its neighbours' baseline; the
  zhuyin style, drawn to the right, adds no line, and a character left without one is on the same baseline. Engines adds them for every input method but English; pinyin's and 双拼's
  hints (all readings) go while it is on. The host keeps them only while the shown text (traditional)
  has a code point for each; the bar is taller for pinyin (`CandidateBarHeight.dp(textSp, style)`).
  A word's pinyin is one line over it (ime-core's `ReadingLine.place`, copied by iOS's `ReadingLine.swift` and
  HarmonyOS's `ReadingLine.ets`, all three held to the rows of `ReadingLine.test.ets`): the characters edge to edge as the font sets them, the syllables one gap apart
  (at least `GAP` of the readings' size), the gap fitted by least squares so each syllable stands as near its
  character's middle as one gap allows; a line wider than the characters widens the word evenly on both sides and
  stands centred. `ReadingSpan` puts a span on every code point of a read word, sharing one layout, so the padding
  is at the word's ends and a cut word's prefix is laid out again.
  While it is off, those hints become `readings` instead (`CandidateReadings.of_hint`: a misreading's
  toned syllables as they are, a part's or stroke lookup's toneless one toned by the character's table;
  a polyphone's several, `xing/hang`, as one: `ordered(cp, Session.looked_up)`'s first, A5; on or off alike),
  their hint emptied; the views draw them as pinyin above in the bar's own height (`ReadingSpan`'s hint
  mode, sized by `CandidateBarHeight.hintSize`, floor `HINT_FLOOR_SP`), the baseline unmoved. An emoji's
  or a table's hint, no syllable a Han character, stays a hint.
  Handwriting's candidates of one Han character (not what may follow) show all its readings instead
  (`CandidateReadings.all_of`): the first `MAX_SHOWN` (2) of `ordered(cp, before)` joined by `SEPARATOR`
  (`/`), `MORE` (`…`) after them for more; `ordered` is `PinyinData.charReadings`' order (`CharReadings`,
  compiled by `CharReadingsBuilder`), the reading of the word the text before makes with the character
  first (`Predictor.reading`: 银 then 行, háng); a traditional character by its simplified one's. The bar
  draws them by `ReadingSpan` (pinyin smaller to `CandidateBarHeight.readingsSize`'s 7 sp floor, then the
  candidate wider; zhuyin a column a reading). A settings change that touches only `candidateReading`
  keeps the sessions (`Engines.settings`); the host then sends `Keyboard.RECALL` (`HostCore.configure`)
  so what is composing is read again, and the app makes its views anew with `ViewRebuild.READING`, which
  does not end the composition.
  A held candidate's card (`Engines.card(im, index, text, paged, shown)`, a `CandidateCard`; the text checked
  against the candidate as the learning menu checks it, a traditional shown 銀行 taken for the engine's 银行
  and its characters shown): `Looked`, a character's full card at once for a candidate the session
  says was looked up (`Session.looked_up`: handwriting's characters, full pinyin's `u` parts and stroke
  lookup, not what was typed nor what may follow; `paged`, the index from the page shown), its readings
  in `ordered(card = true)`'s order with up to two words each (`CharReadings`: a dictionary's words only,
  phrase-pinyin-data's, `lexicon/tones.tsv`'s or `misreadings.tsv`'s, the commonest in the model; the card's alone, the
  dictionaries' neutral tones the candidates leave out, 和 huo, flagged `CARD_ONLY` and after the rest; a
  traditional character's words its simplified one's, `readFrom`), and `engine/charinfo.data`'s radical, strokes and parts (`CharInfo`), the
  parts' readings by `CandidateReadings`, the stroke order the mainland's (`CharInfo.Entry.order`,
  `lexicon/stroke-order.tsv`'s, each stroke a `StrokeShape`: 行 丿丿丨一一亅, TalkBack reading each shape's name) or,
  for a character without, the stroke table's one order (`Strokes`, `lexicon/stroke-kinds.tsv`'s: the five kinds
  only, a 折 `StrokeShape.ZHE`), the strokes counted as the
  order shown is (Unihan's count may be Taiwan's glyph's: 范 9 beside the mainland's 8); what is
  not known is null. Any other candidate with a Han character in it: a compact line of its reading and,
  a tap away, `Char` (one character: `CandidateReadings.lineOf`, háng / xíng…, and its card) or `Word`
  (two to `WordCard.MAX_CHARS` = 8 Han characters: `WordCard`, the word in pinyin and zhuyin, a row each
  Han character with its radical and strokes); more than 8, `Line`, the reading alone. The readings are the
  bar's: `Engines.readings_of` takes the same two steps as `reading_and_hint`, sharing its `above` (a hint
  that is a reading, drawn above it) and `read` (else the text as the session typed it), in both styles whatever 候选词注音 is; the line in its style (off: zhuyin on the zhuyin
  keyboards, else pinyin). A word's row reads `CardReading` (syllable and tone, null tone where none is
  known); `Engines.charCardOf(char, reading)`, stateless, makes that character's card with the reading first
  (`CharCard.of(first = …)`, `Row.inWord`; prepended when the dictionary's list has no such reading).
  Emoji, English, quick input's entries: none. The app shows it as the held candidate's menu head
  (`CardNav`, `CompactLineView`, `WordCardView`, `CharCardView`, laid out by `CharCardLayout`).
- **Strokes.** `u` with nothing typed starts `StrokeLookup` (`h s p n z` = 横竖撇捺折); any other
  letter turns it back into pinyin (`usb`, or `uan` as a slip for `yan`), typed at the strokes'
  cursor, which they keep as pinyin keeps its own.
- **辅助码.** The same filter's `aux` half, for the input methods of `im::takes_aux_code` (full pinyin, 双拼, their
  14, 18 and nine keys). 形 or `` ` `` (`FilterAct::Aux`)
  starts it and only then do letters go into the code, at most two (逐字: the first always, then one while a candidate still kept within the look-ahead has more
  characters than letters typed), so a key is never both a code's and the next
  syllable's: without 形 nothing is typed or listed otherwise. `AuxTable::fits` keeps the first characters with a code
  that starts so, a place any letter of its key. `AuxKeys` is how the keys type those letters: `Letters` themselves, or
  `Luan17`, where a letter goes by the initial it stands for (v zh, i ch, u sh; `ShuangpinScheme::initial_keys`) and a,
  e and o, which stand for none, by Q as 乱序17's syllables without one do (`LUAN17_KEYS`; a hardware key 乱序17 has
  not, v i u a e o k p r, is its letter); hints and the code line are then the keys' whole labels (`JKZh`, `ShCF`), so
  what is shown is what is pressed. Or `Nine`, the user's own letters of the nine keys: a place is a key, the hint stays
  in letters, which the keys print large, cut short at a letter on no key, and the code line writes the first kept
  candidate's; a letter picked by 连按选字母 counts as every key it is on. Measured on 2700 characters by frequency after a whole syllable: a median of 178 candidates, 13 after
  one key, 2 after two, the wanted one first 52%, 85%, 95% (自然码 on 26 keys 144, 7, 1; 56%, 90%, 97%). On the
  nine keys, over 49,793 typed characters weighted by use, the wanted one is in the first three 66%, 90%, 98% with no, one
  and two keys (past the 500 commonest 19%, 70%, 93%; 双拼's nine keys 2%, 43%, 87%), and `LOOK_AHEAD` loses none. An imported
  table types on 乱序17 only where its letters stand for initials (`AuxTable::by_initials`: at least half of the
  characters of `NAMED_PARTS` it has start with their part's initial: 91% and up for 自然码, 鹤形 and 墨奇, 11% and
  less for 五笔 86 and 仓颉; a table with fewer than ten of them, `FEWEST_TOLD`, is let through rather than refused for
  a wrong reason); the doors' `on_luan17` tells the settings pages, which say why not to one whose 双拼 is 乱序17.
- **辅助码直接接着打.** `session/direct_aux.rs`, wherever 形 is and on a layout's own groups (`im::reads_aux_direct`; the
  user's own 双拼 schemes too, 注音 never), while 形 is not lit. The keys are read again: all as pinyin, and those before
  the code as pinyin whose last character has the code. The code is another reading, never typed text: ⌫, Enter and the
  cursor act on keys alone, and with the cursor inside the row, or a syllable held as shown (a tap's pick), taken off the
  bar or glided over the code's keys, there is only the pinyin.
  - *Where it starts* (`codes_at`), of the keys after the last `'` and what is picked. 双拼: odd, from three, the last key;
    even, from four, the last two. 全拼 (`spells_full_pinyin`), whose syllables have no fixed length (`pin` and `g` are
    `ping`): the last key and the last two, each only where whole syllables may end before it (`ends_whole`); the two are
    weighed alike, the best of the likelier listed first. A candidate picked by its code is
    read again as it was listed, more keys following (`Direct::goes_on`): 漏按的键 fills in a last syllable only there. Each has its own decoder state and `HabitOrder`, as
    both grow by a key at a time; one reranker serves both (`DirectParts::reranker`): what it keeps changes its time,
    never a pick, and both are read after the same text.
  - *What a key types* is as with 形 (`DirectParts::keys`, `factory::direct_keys`): any letter on a grouped key, 乱序17's
    by its initials and only with a table of initials; the code row writes the first candidate's.
  - *A tap in the code row* (`plain_place`) is read on the pinyin's row. On what is picked, and where both rows are the
    same up to the code, it does as with the setting off; on the code, or where they differ before it (corrections read
    otherwise), it only moves the cursor: another syllable may stand there, and none is listed in its place.
  - *Which is first* (`leads`): by the decoder's log10 score, one letter where its text is what the plain first starts
    with or it scores ten times better, two where it scores no worse. A plain first that is no plain decoding (used or pinned under
    these keys, a phrase, a Latin word) stays first. One letter is as likely the next syllable's first key: always first, 58% of keys
    would change a character already shown, against 21% without and 23.5% so.
  - *How many* (`merged`): `LEADING` 2 where it leads, `SECOND` 1 behind the plain first. A word typed one key short is
    the same keys: with three, it was in the first three 63% of the time, with these 75%, without the setting 80%.
    Its first place is 60% against 64%.
  - *What is recorded* is the pinyin's: a pick drops the code's keys, reads the rest again and picks there
    (`pick_direct`), and the menu's acts ask `decoded_for` which keys the candidate was read off. Coarse words and
    those put back (往后排) are not put up front by a code.
  - *The decoder* is its own (`DecoderParts::last_fits`: which characters a word over the last key may end in), with its
    own state, reranker and `HabitOrder`, made only while the setting is on, so off it costs nothing. The code is no
    part of the graph, so arcs onto the last key are made anew at every decode and the rest are kept.
  - The filter tells the session whether 形 is lit (`Session::aux_by_key`) and gives the codes over its candidates
    where the filter has none (`codes_over`).
  Measured by `youmo-eval aux-direct` (one who types no codes, one who does, slips by `--touch`; `--scheme` any of the
  keyboards), which on 双拼's 26 keys fails past 3.5 points more keys changing what is shown or 1 point fewer sentences
  right: run it after a change to the scores, the decoder or the penalties. The other keyboards were opened by the user's
  choice, without that measure and with no bounds: the more letters a key has, the more characters fit. Slips lose next to nothing by it (55.5% of sentences right with a key tapped beside, 55.2% with it on).
  A key takes about twice the time (medium, odd keys, on the Mac: 0.7 to 1.3 ms; with every correction on 1.1 to 2.5),
  in full pinyin, which reads with both codes, 0.28 to 0.44 ms on 26 keys and 0.8 to 1.9 on nine (the 95th of a hundred
  0.95 to 1.5 and 3.3 to 5.0): the sentence model reads only the sentences that fit the code, and the second state and reranker some 4 MB at 中档, 7 MB at 高档; full pinyin, with a third state but no third reranker, some 8 MB at 高档 (56 MB against 48 at most, on an iPhone simulator; `LEVEL_LIMIT_MB` of `sim-test.sh` is 60). Rust alone: the platforms have the row in their settings and nothing else.
- **Lone characters only** (展开候选's 单, `FilterAct::Singles`; `Snapshot.singles_only` tells the bar). Keeps the
  candidates of one character, with the strokes and tones chosen or with none. It looks through up to
  `SINGLES_LOOK_AHEAD` (30 000), not 2000: one key of a table lists over 20 000 (二笔's z). No lone characters are lifted
  meanwhile (`singles`). It lasts as long as the input: nothing typed, or a commit (a table's 顶字 too), turns it off,
  and what is typed next starts with every candidate. × (`FilterAct::Clear`) drops strokes and tones and leaves it on. The
  bar's keys are codes of their own (`FILTER_STROKES`, `FILTER_TONES`, `FILTER_SINGLES_ON`/`_OFF`, `FILTER_CLEAR`,
  `FILTER_AUX`, from U+F0120), apart from a drawn stroke's `STROKES`, as 笔画 types with those.
- **An imported 辅助码 table** (`auxcode.txt`, `AuxTable::parse`) is text in any charset of `text::picked`'s, kept as UTF-8, a character and its codes a line
  (`字=码`, `字 码1 码2`): the fields up to the first that is not 1 to 4 letters, so a weight or the parts' names after them
  are no codes; of a code the first two letters are kept (`KEPT_LETTERS`), so a third typed filters nothing away. `#` lines,
  blank ones and a BOM are skipped; other lines that do not read are left out and counted. Refused whole: `TooLarge`,
  `TooMany`, `NotText`, `Empty`.
- **候选栏显示「形」** (`AuxCodeButton`) off, `factory` gives the filter no table: nothing is offered and `` ` `` is the mark it is.
- **Tones without a reading typed.** A session that knows its candidate's reading gives it (`Session::typed_reading`: pinyin's,
  a table's lookup, 五笔拼音's entry spelt in pinyin); any other candidate (a table's, 笔画's, one 笔画查字 or 拆字 found, a phrase) goes by each character's readings
  as the bar lists them (`CandidateReadings::tones_of`, `with_char_tones`): any of them fits, one with a neutral
  tone fits every tone, a character without a reading fits none.
- **The three ways.** `StrokeMode` (`Head`, `PerChar`, `Any`) is given for strokes, aux letters and tones apart
  (`StrokeMode`, `AuxCodeMode`, `ToneMode`; defaults Head, Head, PerChar; an unknown value is the default). `Any`: strokes
  and letters all of one character, tones of characters in a row from any, one of a word's met by a
  reading that is not neutral; each filter fits on its own, so with `Any` two
  need not mean the same character.
- **笔画/声调筛选.** `StrokeFilter` wraps every Chinese session outermost (the runtime's `factory::make`; strokes go
  through it but for 笔画, whose own they are: `im::filters_by_strokes`, which Kotlin's
  `InputMethodCatalog.filtersByStrokes` is held to), over its glide too (`Engines.glide` reads through it). A
  stroke drawn on the keyboard comes as `Keyboard.strokeKey` (0xF0110 up, `Keyboard.STROKES`, one
  per `h s p n z`; `KeyRouter` swallows it in English, 笔画 and a temporary mode, so it
  is never typed), `Action.Stroke` to the session. While something is typed it keeps, in the
  inner session's order, the candidates whose first character starts so, by its one order in the stroke table, the
  one 笔画 types and the card draws (`Strokes.startsWith`, a sorted code point → entries index made on first use; a
  character the table lacks goes); an emoji or mark goes
  as the one before it, a Latin word goes. The next stroke is that character's next. Then `singles`
  (首页至少几个单字, `EngineSettings.strokeSingles`, 0–5, 2 by default) of the kept characters alone (one
  ideographic code point, an emoji after one going with it) are put right after the kept first, the
  words they passed after them in their order; a first that is one alone does not count. `inOrder`
  is the kept list as filtered, `keptAt` the order shown, indices mapped through it. It looks
  through the inner candidates 32 at a time as a page asks, at most `LOOK_AHEAD` (2000); indices
  (`Select`, `Pick`, `Forget`, `Pin`, `offers`, `why`) are mapped back to the inner session's.
  Backspace takes the last stroke, then the pinyin; a key it reads ends the filter and is the inner
  session's, and so does a pick that ends the input. A pick of the start alone (`StrokeFilter::picked`) uses up,
  逐字, a tone, stroke or aux letter for each of its characters, the rest filtering what is left; what is 首字 or 任意字
  ends with it. What it used is held by `Session::picks_held` and chosen again once a Backspace takes the pick back
  (`picks_stand`), unless a key was typed, the cursor moved or × tapped since. A key that ends the input
  (`Session.endsInput`: punctuation, the nine keys' 0, 双拼's `;` where its `readsAfter` refuses it)
  first picks the kept first candidate, then goes to the inner session; if that pick read only part
  of the pinyin, the rest stays typed and the key is swallowed (`Keyboard` keeps a key not read
  handled while something is still composing, so the app never types it before the rest). Nothing kept leaves the bar
  empty and Backspace takes the stroke back; space then commits nothing, a table's key past a full code (`Session::tops`)
  is swallowed with the code as it was, as every key ending the input is after an aux code, and any other such key
  commits the inner session's own first. What goes in for the user before something else (`event::COMMIT_FIRST`, the
  app's `commitAndReset` and `Typist::commit_first`; handwriting's first stroke alike, `InkOver::put_typed`) is the first
  candidate, then the first of what it leaves to the end (双拼's U or 全拼's u with nothing found under it goes
  in as typed; space or a digit leaves the code there); after a pick of the start, strokes and tones that keep none of the rest are dropped alone and the picked text never is. The preedit is the inner one, a space, the strokes
  (`Strokes.shown`). `youmo-eval strokes <pinyin.data> <stroke.data> <set> [--first-char] [--scheme t9]
  [--tier low|medium|high --models <dir>]` times it (the first character typed by
  the sample's exact reading, samples without one left out, an untimed warm-up first): on
  pinyin-chat.tsv's first characters alone (a syllable's homophones, 1941 samples) a stroke's snapshot
  is 0.05 ms p50 / 0.27 ms p95, the look through to 2000 0.31 / 1.54 ms, first right after 0–4 strokes
  71.8 / 86.3 / 92.0 / 95.1 / 97.1%; on the nine keys 0.06 / 0.42 and 0.73 / 2.12 ms, 61.8 / 78.7 /
  86.3 / 91.3 / 94.6%. With the sentence models the snapshot is the same, first right within 0.6
  points (one desktop core, 2026-11-01).
- **Latin words** in pinyin (`iphone` → iPhone) come from the `latin` layer, spelt in letter
  syllables; full pinyin and 双拼 (every scheme and keyboard), not 注音 nor the tables (their reverse
  lookup neither), setting `EngineSettings.LATIN_WORDS` (one toggle on 通用输入's page for both).
  Each has one form in the data (lower case for an everyday word, a name's or an abbreviation's own:
  `lexicon/tools/latin_case.py`, lexicon/README.md); the engine has no rule for a sentence's start here, as English has.
  Another form is typed beside it where the user pinned it under an older pack (alone or in a longer pin, 我的Store: `UserModel::list_pinned`, for as long as the pin stands; deleting the word, in
  English too, unpins it) or
  has it in English's dictionary; one only picked is not.
  In 双拼 the letter edges cost each key, bare (no sentence models, `youmo-eval pinyin`, p50 median of three runs):
  0.10–0.11 → 0.11–0.13 ms on the full keyboard (within the runs' spread), +11–20% on the 18 keys,
  +20–24% on the 14, +24–33% on the nine (0.43 → 0.55 ms); with the sentence models the nine keys' is
  within noise. The first choice is the same on every keyboard and scheme (1946 chat sentences, 429 common).
  The user's gate was for the nine keys alone (+10% p50) and the user then chose the switch over it (D78),
  so none holds 双拼's keyboards back.
  双拼 takes them as full pinyin does: `ShuangpinSegmenter`'s and `GroupedShuangpinSegmenter`'s
  `latin`/`userLatin` add the same `LETTER` edges at 0 (`LatinWords.marked`, `markedOnKeys`), the
  language model ranking a word against the 双拼 its letters also read (小鹤 `vs` 中 before VS); Enter
  commits the word's letters, the rest as `keysShown` says. Its letters make no code whole (`SyllableGraph.readsWhole`,
  `lettersTyped = false`): among pairs they need not spell the word (`ufmuh`'s h of some `uh`), and 简拼's
  typed words would go after the first reading. The keyed keyboards (nine keys, 14, 18, own groups) take them too: `T9Segmenter`'s
  `latin`/`userLatin` add a `LETTER` edge at each place inside a word the keys could spell
  (`LatinWords.forEachAtKeys`, a trie over the words' keys per keyboard; a fixed letter, `'A'..'Z'`,
  only that letter), every letter of the key a match at 0, no penalty beyond the full keyboard's.
  The preedit and Enter (`PinyinSession.shown`) give such an edge its letter in lower case.
  Each trie is built at its keyboard's first key, under half a ms on a desktop core
  (nodes in one list, first child and next sibling; no map a node). A keyboard with letters on several keys holds every word by its
  letters' first keys, its other typings only while the trie is under `LatinWords.MAX_KEY_NODES`
  (100 000: each letter on three keys, 375 000 unbounded and 100–165 ms to build, 25–75 ms bounded).

### Long press on a candidate

`Session.offers(index)` says what a long press may do (an op names its candidate by index and text, as shown: a list the host shows converted, 繁體 by chttrans, names it so, and `Engines.learning`'s `shown`, `HostCore.shownText` from `KotlinHost`, matches it to the engine's text for the menu (and the report); the menu answers with the engine's text, and an act must name that, else `Unavailable` (the list changed under the menu to another candidate shown alike). The simplified word is what is blocked, deleted or pinned, and a block or delete takes every candidate of the list shown alike too (国家 and a dictionary's own 國家, either pressed), the last first, each acted on by the host at its index of all with the engine's text, which `HostCore.actOnCandidate` checks against what it shows there (an act sends the list back to its first page: a page's index would name another candidate); undone together, only those done; a pin only the pressed one); `LearningOps.menu` turns that into the
`LearningOp.MenuItem`s and `LearningMenu.rows` into the rows shown: `DELETE` (删除 on the user's or an
imported word, its pins going with it (`LearnLog`, a `Pin` off each beside the `Forget`, so 撤销 puts both back);
忘掉学到的 on a dictionary's: what was learned of its text, everywhere, its pins kept), `BLOCK` (屏蔽,
its scope stated first: everywhere, or for a table under the code typed alone; into the block list,
which the settings can undo; it unpins the text everywhere; a sentence of several words, 啊之 at a zhi, is blocked whole as it reads, its text and syllables one entry (`WordLists`, `UserModel.blockedEntries`) that no id stands for, which `PinyinSession.place` leaves out (`UserModel.blocksSentence`), its words offered alone still; `PinyinLookUp` offers pinyin's block, not its pin; an emoji or a character by its parts among pinyin's is blocked as its text in a reading, the word it stands for's or its own (`PinyinSession.blocked`), the emoji left out for that word's reading alone; a pinyin glide's other reading's word as it reads (`GlideSession.blockOther`, a table's word the same, its character under its code); a character of 笔画查字 under the strokes typed alone, filed as a table's block of table `strokes` (`StrokeLookup.BLOCK_TABLE`, `Session.blockScope` says UNDER_CODE for the menu; a table's 拼音反查 says EVERYWHERE, the pinyin word it blocks, where the table's rule would say UNDER_CODE); handwriting's candidate is the last character shown, blocked alone in its likeliest reading, each character of a sentence when it is the last; English's words in a list of their own, `words.en.blocked` in the user directory a word a line as written (`EnglishBlocks`, `UserLexicon.englishBlocks`; the session blocks the data's or user's form of what it shows, The at a sentence's start as the): one written in lower case blocked in any case, one with a capital as written alone (US, not us); apart from pinyin's blocks of a Latin word, each list its own (review L2: the two read text differently, pinyin by reading, English by spelling): never offered, completed, predicted, glided or corrected to, listed among the blocked with no reading (`UserWord(text, "", BLOCKED)`), in a backup as a BLOCKED `ListedWord` with no code, which an older build drops; pinyin's `words.blocked` is unchanged. A long press's act reaches a session through the host's candidate actions (`KeyRouter.actions`), which a snapshot not `actionable` has none of: English's and 笔画查字's are actionable with candidates shown, or their 屏蔽 was dropped on the device while the menu showed it. Handwriting's decoder leaves a blocked character out of words too (`HandwritingDecoder.extend`), or 天人 shows 人 again), `PIN` (固定首位: first under the keys of
its own span, in the learning record; the custom phrases are untouched; not for handwriting), `UNPIN`,
`DELETE_PHRASE` (从自定义短语中删除, on a custom phrase: `PhraseBook.remove`, a built-in one turned off,
no undo), `DELETE_COMMON_WORD` (从常用词中删除, on a 常用词 replacement, the only row it has, learning or
not: `CommonWordBook.remove` takes that replacement off its word, the word gone with its last; no undo; both are in the typist's menu (`typist/src/menu.rs`) too, `MenuLine.listed`, saved by `Typist::keep_lists`: one not written stays and is said so), `NO_PREDICT` (不再联想, on a 联想), `WHY` (为什么排在这; not for English, nor a phrase alone). Each has conditions (`PinyinSession.forgettable/pinnable/blockable`), and none
are offered where nothing is learned (a password field, `Session.learning` false).

**Indexes stay put.** The host fetches a session's list a chunk at a time and acts on it by index (`PICK`, a long press's act, a page's digit), so a list read on with no key (the bar scrolled, the panel opened, a page's `hasNext`, `alike`'s 200) keeps every index it has handed out: `PinyinSession.readUntil` keeps what it read and puts only the words read past it after it, each text once (preedit, places and Enter's text as the first read had them); only `read()`'s own reads before any snapshot place all anew. The orders that would have moved a word in are taken at the first read instead (lone-key typed words, `HabitOrder.level`; imports among the first `IMPORTS_AFTER`), and what a later read places past them may differ from one read straight to that length. Both sides check too: `KeyRouter`'s `EngineWord.select` asks the engine's word at the index (`fetch(index, 1)`), else looks for the text among the first index + 32 and picks it there, else sends nothing; a long press's act goes only while the index still holds the word; each sends the text as `Action.Shown`, by which `Keyboard` takes the index where that text is now or does nothing; `PinyinSession.select` (a digit, space) takes the word the last snapshot's page showed.

### The 14 keys (grouped keys)

拼音's 键盘 setting picks the touch keyboard: the full one, or 14 keys of two letters each (iFlytek's
拼音双键: `QW ER TY UI OP / AS DF GH JK L / ZX CV BN M`). The engine does not read the setting.

- **Codes.** A grouped layout is a `NineKeyLetters` preset (`G14`), not made through `normalize`:
  each key is one code character, U+F8DA + its first letter's place (BMP private use past the
  syllables' and `G18`'s; R16 F4356, ⒜–⒵ before: text a user may type). The three grouped blocks are
  `G18` U+F8C0–F8D9, `G14` U+F8DA–F8F3, `NINE_SP` U+F8F4–F8FC (`NineKeyLetters.CODES`; U+F8FC its `;`, 微软's ing, which 1 sends while typing), U+F8FD is 拆字's marker on the nine keys
  (`NineKeyLetters.CHAIZI`, shown as U), U+F8FE–F8FF free. The eight-key layouts (STANDARD and the user's 按键字母) keep the digits 2–9 and the
  separator `'1'`, their `tag`, `serialize`, `parse` byte for byte (a contract test). The touch
  nine keys do not send those digits: `Keyboard.pinyinNineKey(digit)` (plane 15, 0xF0400+,
  `Keyboard.PINYIN_NINE`) for 2–9 and for 1 while typing, which `KeyboardPair` routes to the
  nine-keys session. 0 stays a plain `0`.
  `NineKeyLetters.grouped(tag)` gives a grouped preset back from its tag; `parse` reads the eight
  keys alone. What cannot be read is shown and committed by `asTyped`, each code as its key's
  first letter (UI alone is `u`): no code reaches the user's text. `PopupOverrides` (按键字符) takes
  none of them.
- **Sessions.** `InputMethodCatalog.PINYIN_KEYS` (`engine-pinyin#keys`, no fcitx input method; the name
  under which a setting says 「拼音 · 14 键」) is the grouped session: a `T9Segmenter` over
  `G14`, no abbreviations, `spell = true`, no
  glide, no `u` stroke lookup (笔画筛选 wraps it as every pinyin session). It is made at the first code. `PINYIN_KEYS18` (`engine-pinyin#keys18`,
  「拼音 · 18 键」) is the same over `G18`, fed `Keyboard.pinyin18Key` and its taps `Keyboard.pinyin18Tap`; `T9` (`engine-t9`) survives only
  as pinyin's nine-keys session (「拼音 · 九键」), fed `Keyboard.PINYIN_NINE` — never a listed input
  method (0.4's 九键拼音 in a profile is dropped as any input method not known: an upgrade straight from
  0.4 is not supported). 0.6.0's handwriting input method (`engine-handwriting`) is
  dropped from every group by `HandwritingRetire` (`host/`, through `Profile.retireHandwriting`,
  run from `KotlinHost.retireHandwriting` at each read): first of a group, pinyin takes its place (moved, or
  added); its 繁体 in chttrans goes to pinyin there, else is dropped (`HandwritingRetire.traditional`); once
  (`Internal.handwritingRetired`) the toolbar's 手写 is pinned and, where it was first, turned on, and the user
  told (`Internal.handwritingRetiredUnseen`, said on the keyboard as 九键's notice is). On
  the nine keys every digit is a `PINYIN_NINE` code while typing: one the engine doesn't read (0)
  ends the input with the first candidate and goes in after it (`Keyboard.char`), as 0.4 did. A digit, letter or mark a swipe or a long press picked (`KeyStates::PICKED`) goes in after the first candidate on every keyboard, picking none. The router's IM is `engine-pinyin` on every pinyin keyboard;
  `ImKeyboards.session(im, keyboard)` names the session. `KeyboardPair` stands for 拼音's keyboard: a
  code or a syllable key goes to its grouped session, an ASCII letter (a hardware keyboard) to
  full pinyin; while nothing is typed everything else goes to full pinyin (Esc to the app, digits
  pick). Switching sessions mid-input ends the one typing with ENTER, committed as its composing row
  shows it (unread keys by `asTyped`). Both
  get `context` and RESET. So a hardware keyboard always types full pinyin, whatever
  the setting says.
- **Accuracy** (top-1, default reading, both sentence models; full pinyin, the 14 keys (`g14` and
  `g14-strict` alike), the nine keys (`t9-strict`), each on the same subset: the samples
  `youmo-eval t9 --keys 14 --same` keeps): pinyin-chat held out (983 samples) 73.4 / 61.3 / 53.6%;
  pinyin.tsv (429 samples) 97.0 / 94.6 / 88.8%. The 14 keys sit between the nine keys and full pinyin.
- **Tap position**. A tap on a key of two letters is one
  character of `Keyboard.TAPS` (U+F0200 on, supplementary private use, after `AGAIN`):
  `tapKey(code, at) = TAPS.first + (code − G14_BLOCK.first) × 17 + round(at × 16)`, `at` clamped to [0, 1] first
  (just past 1 would round into the next code's places), NaN refused (the code itself is sent).
  `Keyboard.char` decodes it whatever the session into `Action.Key(code, at = n / 16)`; the input
  keeps the code, the place goes on `PressedKeys`' run (NaN for a syllable taken, a letter typed
  as itself, a text of several), through every edit, and `taps(from, to)` gives one value a place.
  Never learned, kept or backed up: `qk:` codes and every row are the same wherever a key was
  tapped (uatTest `Keys14UatTest`). `T9Segmenter.segment(input, taps)`
  (grouped layouts only; `Segmenter`'s default ignores taps) gives each edge, per match,
  `against = Σ max(0, ±2(at − 0.5))` over its keys of two letters, the sign by whether the
  spelling typed for that syllable (a fuzzy partner's, üe's ue: a table beside the index, three bits
  a key, ties none: `letterTies`) has the key's first or second letter. The decoder adds
  `Penalties.tap × against` (−1, no dead zone) in `collect` and `collectStart`; at the centre, or
  with no place, the graph and the scores are byte for byte as before (both sets: 0 won, 0 lost).
  The bar (`NineKeys.offer`) puts after the rest of its length a syllable one of whose keys was tapped at its
  other letter's centre or further (against ≥ 0.5), a yes or no so a tap near the middle moves
  nothing. Habits stay above it (user, 2026-10-25). The bar's order (every keyed keyboard's: the nine
  keys', the 14 and 18 keys', 双拼's and 注音九键's; owner 2026-11-26 and 2026-11-28, 070-pending-decisions-ui
  D45–D47): the best reading's syllable (the code line's) first; then more keys read first; of a length the
  most taken for its keys (`Habits.bar`, counted as before), then no tap against it, then the commonest
  character's score; the first key's initials last. Simulated hands (`youmo-eval pinyin --taps
  <hand>:<α>`; hands perfect, sigma0.2, sigma0.3, right0.15, left0.15, right0.1, middle, uniform),
  `g14-strict`, both sentence models, the `--same` sets, held-out, top-1: chat (983) untapped 61.3,
  perfect 69.0, σ0.2 67.3, σ0.3 65.9, right 0.15 67.3, left 0.15 66.1, right 0.1 67.3, near the
  centre (unaware) 59.9, uniform 58.3; pinyin.tsv (203) 95.6, 96.6, 96.1, 95.6, 96.6, 95.1, 96.6,
  95.1, 93.1. α was swept on held-out first and the tune-half rule written afterwards; it gives 1
  too (see `Penalties.tap`). Simulated, for choosing α only.
- **Learning.** The grouped session's codes are kind `qk:<tag>` (`Kinds.keys`), apart from `qp`
  and `t9:*` as the nine keys are from full pinyin; the words and their counts are shared. The kind
  and the codes are the record's format: never changed once in a release. 「已学条目」 names `qk:` as
  「14 键」 and shows its keys as letters (`bn ui`, `NineKeyLetters.shown`).
- **What does not apply**: typos (keys tapped off-centre are read, see Segment above), glide; 中英混输 and 拆字 (the
  key list's U, as 双拼's grouped keyboards below) do apply. Fuzzy pinyin, u↔v included, does; so do `rq`/`sj`/`xq` and the custom
  phrases' keys, typed as their letters' keys (`PhraseKeys`, A1).

### 双拼 on 18 keys and on the nine keys

双拼's 键盘 setting (`AppPrefs.keyboard.shuangpinKeyboard`: `Full`, `Keys18`, `Keys14`, `NineKeys`, stored by
name) picks its touch keyboard; every scheme is open to each but 14 (not for 微软). The engine does not read the
setting either: it reads the codes.

- **Codes.** `NineKeyLetters.G18` groups `q,we,rt,y,u,io,p,a,sd,fg,h,jk,l;,z,xc,v,bn,m`, each key
  U+F8C0 + its first letter's place in the alphabet (BMP private use, freed by `Action.Syllable.IDS`
  going from 100 to 99; not braille, which blind users type as text). `NINE_SP` groups
  `abc,def,ghi,jkl;,mno,pqrs,tuv,wxyz`, codes U+F8F4 + (digit − 2), always the standard letters.
  Neither is normalized and neither has a separator; `;` (微软's ing) is on L's key.
  `NineKeyLetters.ofCode(c)` names the grouped keyboard a code is of (G14, G18, NINE_SP; null for
  the nine keys' digits). `InputMethodCatalog.readsCode(im, c)`: pinyin reads G14's, `PINYIN_NINE` and `PINYIN_18`; 双拼 G18's, NINE_SP's, `SHUANGPIN_14`, `SHUANGPIN_OWN`, `SHUANGPIN_PLACES`, `SHUANGPIN_TAPS`, `SHUANGPIN_TAPS_18` and `SHUANGPIN_TAPS_NINE`;
  `KeyRouter` swallows any other code an input method gets (the old keyboard still on screen just
  after a switch), so a code is never read as another keyboard's group.
- **Sessions.** `InputMethodCatalog.SHUANGPIN_KEYS18`, `SHUANGPIN_KEYS14` (`engine-shuangpin#keys14`, the 14 keys'
  groups sent as `Keyboard.shuangpin14Key`; none for 微软, `ImKeyboards.has14`) and
  `InputMethodCatalog.SHUANGPIN_NINE` are the grouped sessions'
  ids and the names under which a setting says it is no use there (「双拼 · 18 键」, 「双拼 · 14 键」, 「双拼 · 九键」).
  `SHUANGPIN` is a `KeyboardPair` as pinyin is, a grouped session made at the first code of its
  range; a hardware keyboard still types the full-keyboard scheme (it reads `;`). The segmenter
  reads each syllable as the scheme's two keys turned into their groups' codes; the graph has one
  path, the ambiguity in each edge's syllables.
- **Segmenter.** `GroupedShuangpinSegmenter(scheme, letters, fuzzy)`, built as
  `ShuangpinSegmenter` is (pairs, a key alone as PARTIAL/INITIAL, a/e/o alone, fuzzy, and 简拼 in the middle:
  a key that makes a syllable with the next read alone too, an `ABBREV` initial for the words typed only,
  061-sp-abbrev §3.1; `abbreviations = false` for measuring, as `youmo-eval --sp-abbrev off`), but no
  spelling slip, not even ü typed with its own key (the user's 2026-11-03). With `neighbours` (纠错 on,
  061-neighbour-groups) it reads a key tapped by its neighbour's edge as that key, as `T9Segmenter` does
  over pinyin's groups: each key's touch onto the key meant (`slipped`), its cost `SlipCost`'s (floor −5 on the
  18 and 14 keys, −3 on the nine keys' digits as on pinyin's; above); a pair read through a slip carries its slips,
  its arc marked `SLIPPED`, as 全键盘 双拼's are.
  A pair also goes against where its taps fell (`weighed`): each
  letter of a key as many dp farther from the tap than from the key's middle, less 21, at 0.3 (log10) a dp and 3 at
  most, so a tap in the middle, or that near it, weighs nothing and one who aims there loses nothing; in dp by the
  touch's size, as a share of the key would misread narrow keys. A syllable goes by the best of its codes with the
  fewest flags. The key slipped to is weighed by the place on it nearest the tap (`place_on`) at a tenth of that: a
  slip lands by its near edge whichever letter was meant. A slip onto a pair that reads as typed costs 1 more, not
  2. No side is read of a key with `lean="off"` (it sends no place), of `l;`, nor for the key after an initial taken off
  the bar. At σ 0.15 this turns 1 of 23,352 chat sentences typed on the 18, 14 and nine keys wrong; with every tap aimed
  at the letter's part of the key the first choice goes from 59.4 to 60.8 % (18 keys, 小鹤), 47.0 to 55.9 % (14 keys)
  and 29.0 to 39.9 % (nine keys).
  It and `T9Segmenter` are `KeyedSegmenter`s: `letters`, `isKey`, `asTyped`, `initialsOf` (the
  bar's initials: the scheme's initials on the key's letters, 自然码's v zh) and `started` (a
  syllable not whole yet shows as its initial in 双拼, as many letters on the nine keys).
  `PinyinSession` and `NineKeys` use the interface, never `T9Segmenter`. An initial taken off the bar
  binds the key after it as its final, read by group (owner's decision (b), 2026-10-26): XC IO with
  c taken is ci, cuo …, and the bar offers those from the initial on.
- **Routing.** A `KeyboardPair` may have several keyed sessions, picked by the code (`keyedOf`);
  turning from one to another is as to full: what was typed committed as shown, both reset. A hardware
  char that is no letter reaches 双拼 as `EngineEvent.HARD_CHAR` (KeyRouter, `!virtual`): full 双拼's
  while a grouped session types where the scheme types it (微软's `;`), else the grouped
  session's mark; the screen's `;` (L;'s long press, the symbol page) is always a mark after what is
  typed (你；, never ni；).
- **Collisions** (design §1.5, each scheme's taught spelling of 418 syllables): on 18 keys 244–272
  codes, 253–301 syllables sharing their keys with another, 12.4–16.6% wrong for a syllable alone
  with no context; on the nine keys every syllable shares, about 46% wrong alone. 九键双拼 ships
  anyway (owner 2026-10-25), its summary saying so.
- **Top-1** (E2, 2026-10-26; both sentence models, the samples `shuangpin <scheme> --keys 18 --same`
  keeps, every keyboard on the same ones; the 8 schemes 0.4 had, range): chat's held-out full / 18 keys / nine
  keys 73.8 / 61.2–64.4 / 30.4–31.5%, pinyin.tsv 97.0 / 92.1–93.9 / 70.9–76.7%. For comparison 九键
  拼音 53.6% on chat, the 14 keys 61.3%. Table per scheme: design §1.5.
  微软 nine keys after `;` moved to 1 (2026-11-09, `shuangpin ms --keys nine` then `pinyin --scheme ms-nine`, both
  models, the app's pinyin.data, all samples typed rather than `--same`'s): chat held-out 31.5 → 33.0%, pinyin.tsv
  73.7 → 75.3%; against the old run 4 won, 1 lost of 827 shared.
- **The code as keys** (issue #5; setting `ShuangpinKeysShown`, off: the pinyin spelt, as before).
  `PinyinSession(keysShown = true)` (`SessionFactory`, every 双拼 session, the hardware one too) shows
  each syllable as its edge's keys (`Shows.keysOf`): a slipped key as the key meant (`Slips.meant`, as
  the pinyin shows the syllable meant); on a grouped keyboard `KeyedSegmenter.keysShown` gives the
  scheme's letters each key was read as, of the syllable's codes (fuzzy partners' too) the one whose
  letters the keys pressed hold, never the group nor its first letter; a syllable or initial taken
  off the bar its scheme keys (zhong `vs`, zh `v`). A typo read (ü typed with its own key, `TYPO`) is no slip:
  its key shows as pressed. `PreeditPlaces` maps the text to the keys as it does the spelt pinyin,
  so `'`, a pick's rest and 编码行 in the field follow; a taken piece shown shorter than its keys has its letters all at its start
  (`Builder.add(whole)`; not while an edit left the cursor inside it, nor once what is left of it
  shows letter for letter; Backspace right of it takes its last letter, as with the switch off), and `Action.Step` passes the places no preedit place is (`PreeditPlaces.shows`),
  so the cursor never stops inside the keys of what shows shorter than them; Enter on a grouped keyboard (`CommitRaw`, `restShown`) commits the letters shown. The
  misreading hints stay off as `spell` keeps them. 拆字 on every grouped keyboard, 全拼's too: the key list's U sends
  `Keyboard.CHAIZI_U`, one code a grouped session (so `KeyboardPair` routes it where its keys go; the letter U where 拆字 is off),
  read as `NineKeyLetters.CHAIZI` in the input, a marker no letter, tap or bar pick can be, shown and committed as `U`; the keys
  after it looked up in `KeyedParts` (a tapped-again letter and a bar-taken syllable keep the spellings with them there),
  the preedit `U` and the first character's full-pinyin syllables (`KeyedParts.spelling`); a U while typing ends the input
  and goes in after it, a space or digit right after U goes in with it (`U17`); Enter commits `U` and the keys as read
  without the parts (`Read.restShown` from the preedit with no aside first); after U only a dictionary word is learned (U盘,
  as after 双拼's U), the marker's place filed as the keyboard's u key, so no record holds the marker; the marker sent as a
  plain character (a user's list item) is the app's (`Keyboard.onEvent`), never 拆字. The bar and the nine keys' column show each offered one as the code shows
  it taken (`KeyedSegmenter.keysOffered`: a syllable `keysShown`'s code, an initial its taught key; 自然码 sha `ua`, sh `u`),
  `Snapshot.syllablesSaid` the pinyin for TalkBack (`SyllableStrip`, `ScrollColumn`'s `said`); a pick goes by index, as ever.
- **Learning.** Kind `spk:<scheme>:<tag>` (`Kinds.shuangpinKeys`, the scheme as
  `EngineSettings.SCHEMES` names it, no colon in any), apart from `sp:<scheme>` and from each
  scheme's: the same keys read other syllables under another. `Kinds.isShuangpin` is true for
  both prefixes, `Kinds.keysTag` gives the tag, `Kinds.takeLayout` keeps a syllable taken from the
  bar under `<scheme>:<tag>`. 「已学条目」 names an `spk:` pin 「双拼 18 键」, 「双拼 14 键」 or 「双拼九键」 by its
  tag, its scheme after, its keys as letters (`bn io`).
- **Schemes.** Three since 0.5 (the user's 2026-11-01): 自然码 `Ziranma`, 微软 `MS`, 小鹤 `Xiaohe`
  (`EngineSettings.SCHEMES`, `ShuangpinScheme`'s tables, libime's); 0.7.0 adds 首道 `Shoudao`
  from its public key table, not libime's. Its initial-less
  syllables are written out (`ShuangpinScheme`'s third argument: `ay` ang, `ue` e, `uf` eng; `aj`, `ad` taken
  too), as no rule of libime's makes them; its K is en and ia, so `dk` reads den and dia, the code table holding
  both as any code does. 乱序17 `Luan17` too (百度's 新17键乱序双拼, every published copy of its table alike): two
  initials a key (p on H, k on J, r on N, s on M, z on W, c on F, ch/zh/sh on C/Z/S), `q` leading the initial-less;
  `initialKeys` no longer reads a letter as its own initial where another initial took that letter (its C reads ch
  alone; 自然码's, 微软's, 小鹤's, 首道's initials read as before, a test comparing each). It is typed on its own
  keyboard only (`ImKeyboards.ownKeyboard`, specs/keys.md); its D's key list adds U, the capital as 26 keys' ⇧U, so
  拆字 by `ShuangpinParts` (Shift+U on a hardware keyboard too), with no `StrokeLookup` after it: the screen has no P.
  Its bar (`Keys::Pinned`): the session stays full 双拼's, its input the letters typed, its learning `sp:Luan17`, but
  `NineKeys` offers over it what `NineKeyLetters::luan17` prints: the syllables two keys make, the first key's initials,
  its letters (none on Sh, Zh, Ch). One taken is no edit of the input as on the grouped keys, where a letter stands for a
  letter: it is a pin on its run of keys (`PressedKeys`), which `Keyed::segment_pinned` reads as that syllable (and its
  fuzzy partners) or initial alone; an edit inside the run drops it. A taken letter stands in the input as
  the full-width capital (`pinyin::taken_letter`): the plain one is Shift's, which reads as a word's letter.
  `ShuangpinParts`, a phrase's code and 常用词 keep to the pins. The bar and what is pinned show as pinyin with the keys
  shown too, Enter still commits the keys pressed, and what was taken is counted under `Luan17:17` (`take_layout`). The option's default is 小鹤 (`EngineOptions`;
  `EngineSettings`' own stays 自然码, the engine's tests'), so a new install, direct boot and a value
  reset get 小鹤 with nothing written. `SchemeMigration.settle`, run by `EngineOptions.load` at every
  read (startup, the module files read again, so a restore too): on an upgrade (`KotlinHost.loadOptions`:
  not the first run, not `Internal.schemeSettled`; a 0.4 backup's prefs restored have neither) none
  stored is 自然码, 0.4's default, written explicitly, nothing said; the five 0.4 had besides (紫光, 智能ABC, 中文之星,
  拼音加加, 国标) are ready-made schemes under the ids they had, so they and what was learned under them (`sp:Ziguang`,
  `spk:Ziguang:…`) go on. Settled where a read says the same again: a scheme kept at once, the 自然码 pin once its write is
  on disk (`ConfigWriter.write`'s landed), so a config held as unreadable, not writable or a failed write is pinned again at
  the next start; direct boot settles nothing.
- **The user's own 双拼 schemes** (081-shuangpin-import). `pinyin::scheme_file` reads any text of `拼音=键` lines, whichever
  sections it has (fcitx5's `sp.dat`, 百度's, 搜狗's, a pasted list), and writes one form. `SchemeKeys` is that form without
  name or id; the first import's id is `own-` and 8 hex digits of its hash, so **the form never changes** (a test pins the
  hashes). `pinyin::own_schemes` keeps `<user dir>/shuangpin/<id>.youmosp` and `known.tsv` (which id each set of keys had,
  the deleted ones' names too): importing again what was deleted takes its id, so its learning, back; an edit, a rename and
  替换 keep the id. The id is the scheme's name everywhere the built-in ones have theirs: the setting `ShuangpinProfile`, the
  learning's kinds (`sp:own-…`), the boards' rules. `READY` has the six ready-made ones, typed by their id even with no file.
  - The engine reads the file as the settings are set and again at each reset, by its size and time (`Engines::scheme_again`);
    one that does not read is typed as 小鹤, the setting left alone. A process that asks the boards' rules without an engine
    (the settings app, a keyboard before its first key) calls `scheme_page::in_use` first: `ShuangpinScheme::named` knows an
    own scheme only after that.
  - Only the app writes the files (part and rename); keyboards read. 乱序17's own board, bar and aux code are the built-in
    scheme's alone (`is_luan17`), an imported copy types on the others.
  - `;` is a key where a scheme uses it (`types(b';')`): no 14 keys, and no nine keys where an initial is on it.
- Pinyin's 18 keys' taps (061-neighbour-18key, the user's 2026-11-16) are a block of their own,
  `Keyboard.TAPS_18` (U+F0500 on, `pinyin18Tap(code, at) = TAPS_18.first + (code − G18_BLOCK.first) × 17 +
  round(at × 16)`), not `TAPS`' indices 26–51 the design left (k14-tap §1.4): 双拼's 18 keys send the same G18
  codes, so a tap there would read as 双拼's; as `PINYIN_18` is pinyin's alone (`KeyboardPair.pinyinKeyed` →
  `PINYIN_KEYS18`), so are its taps. Decoded, typed letters and quick phrase as `TAPS` (`Keyboard.isTap`,
  `untapped`, `typedLetter`). 双拼's 14 and 18 keys' taps (the user's 2026-12-23) are `SHUANGPIN_TAPS` (U+F3400 on) and
  `SHUANGPIN_TAPS_18` (U+F3600 on), numbered alike, and its nine keys' `SHUANGPIN_TAPS_NINE` (U+F3800 on, 2 to 9), all
  `shuangpinTap(code, at)` and 双拼's alone. Every key sends one where the layout leans; only a key of two letters a–z
  (`NineKeyLetters.weighs`: WE RT IO SD FG JK XC BN; not pinyin's L, the group `l;`) has its own letters weighed by it,
  and the engine, the app and the eval count alike. A key of one letter's place is for a slip from it alone: the key
  slipped onto has its letters weighed by where the tap lies on it (`T9Segmenter.slipAgainst`, `placeOn`; the code
  review's S1). Measured (youmo-eval `--touch k18:…` with `TouchSim.placed`, held-out py18, the then 高档,
  s0.2/s0.3 × seeds 1–3): 58.2% of the slips at s0.2 read as meant, 54.7% at s0.3.
- **A layout's own groups** (060-render-p3 T9a, the engine part; T9b, the app's: keys.md, grouped keys).
  `NineKeyLetters.custom(groups)` (each a key's `letters=`, rows apart by a space): `problem` refuses
  groups that leave a letter of a–z on no key (ü as v), a key of 0 or more than 5 letters (a–z, `;`), a
  letter twice on one key, or more than 30 keys. Groups whose letters are G14's or G18's, in any order
  (as many, the same set: 061-custom-layout §6, L4), are those keyboards (their codes, a group's code its first
  letter's wherever its key is; their `qk:`/`spk:` record and 双拼: the built-in keys moved about move no data;
  written in rows, the rows put in the built-in order, `rowsOf` the app's GroupedKeyboard hands its taps,
  its `Grouping.letters`, for where a tap falls on a key stacked: review L4 S1; the engine's G14/G18 have one row a key and
  read a place along it: a stacked key's tap is sent with where down it fell, a slip onto one placed down it,
  `Near.stacked`, `T9Segmenter.placeOn`).
  A group is its letters in their order: `wq` is not the 14 keys' `qw` (a tap's place goes against the first letter on
  the left), a grouping with it one of its own (docs/settings.md); any other gets
  codes `NineKeyLetters.CUSTOM_BLOCK` (U+F840 + its key's index, freed by `Action.Syllable.IDS` 98 → 97,
  so `Keyboard.SYLLABLES` ends at U+F83F): a stable encoding, kept in its `qk:<tag>` record (and backups),
  never to move; the record filed under its `tag()` (the keys' letters, commas between;
  `NineKeyLetters.filedAs` reads one back, G14, G18 or a layout's own, never NINE_SP; a tag of G14's or G18's
  groups in another order is still read as one of its own, as 0.6.0 filed such a layout, its learning no longer typed on). Making,
  comparing (`SceneGroups.letters`, `mismatch`, `leaning`) and filing are pure; `ofCode` reads a
  custom code as the keyboard `NineKeyLetters.inUse` last named (the session typing on it, T9b), none
  past its keys. Rows are where a tap falls, not the keyboard: with or without them it is equal. Pinyin reads them (`readsCode`), never text (`isCode`).
  A tap is `Keyboard.tapKey(code, x, y)`: `Keyboard.PLACES` (U+F1000 on, 30 × 17 × 9), decoded into
  `Action.Key(code, at = NineKeyLetters.place(x, y))`, x and y packed into the one value the taps carry
  (`2 × (1 + y step) + x`; a one dimensional place, the 14 keys', is x alone); a custom code's
  `tapKey(code, at)` is its middle row, and a G14 code's `tapKey(code, x, y)` its `TAPS` character as always.
  Against: `NineKeyLetters.against(code, index, place)`: a key of one row of two by the halves' rule above;
  any other by `against(index, x, y, rows)` = the distance from the tap to the letter's cell (rows share the
  key's height, a row's letters its width) over the distance from that cell to the key's farthest corner,
  0 to 1 (a row of two equals the halves' rule at every place, `NineKeyLettersCustomTest`). The segmenter
  keeps three bits a key for which letter (five letters a key). `typedLetter` gives the letter the tap went
  least against. `lean` stays the layout's (`Key.leans`; `lean="off"` sends the code alone).
  Typed in pinyin by its own session `PINYIN_KEYS_OWN` (`engine-pinyin#keysOwn`; `KeyboardPair.pinyinKeyed`
  routes `CUSTOM_BLOCK` and `PLACES` to it): a `T9Segmenter` over `EngineSettings.ownKeyboard` (the
  groups the app tells, `ownKeys`, rows kept, so a change of rows makes it anew; a change of `ownKeys` alone
  drops that session alone, `KeyboardPair.dropKeyed`, the field's last context told the new one), no
  abbreviations, `spell = true`, its letters `inUse` as it is made; learned under
  `qk:<tag>`. Settings naming no keyboard (none, or groups `problem` refuses):
  `Engines` swallows those codes, what is shown left as it is (no `picked` carried), never typed as characters. The learning
  report and the learned list show a grouped kind's keys by `Kinds.keysOf` (`filedAs`; a `spk:` tag of the nine keys' groups first by the
  codes of those, `learning_ops::shown_keys`).
  双拼 types them by `SHUANGPIN_KEYS_OWN` (`engine-shuangpin#keysOwn`), on codes of its own, `Keyboard.SHUANGPIN_OWN`
  (U+F04E0 on, by the key's index), read as `CUSTOM_BLOCK`'s (`keyedChar`): a key sent just before a switch is never the
  other input method's. A leaning tap is `Keyboard.shuangpinOwnTap(code, x, y)` (`SHUANGPIN_PLACES`, U+F2200 on, 16 places
  across and 8 down as `PLACES`; weighed below under Segmenter). A scheme fits where every key it types, a–z and
  微软's `;`, is on the layout (`NineKeyLetters.types_all`), however few the keys (the user's 2026-12-23; five letters a key make six the
  fewest, and nothing bounds the decoder itself: on three letter keys a key takes 12 ms, 47 at p95, on two 84 and 200 with
  117 MB, so allowing more letters a key needs a bound there first): the first choice of the chat set in 小鹤 is right 63.6 % on a 17-key layout, 59.0 % on the example `k17`,
  63.4 / 51.1 / 32.1 % on 18 / 14 / nine keys, 29.0 % on 8 and 17.6 % on 6. An initial spelt by another letter and a zero initial need nothing
  more; 乱序17 has its own keyboard. `GroupedShuangpinSegmenter` reads a letter on two keys by each of them. Learned under
  `spk:<scheme>:<tag>`, codes from `CUSTOM_BLOCK` as pinyin's `qk:` rows: a version before 0.8.1 keeps the rows, lists them
  as 双拼 18 键's with the codes unread, and types on none. Both sessions are dropped where `ownKeys` changes; the glide
  and 辅助码 are not on them, 拆字's U, a stroke drawn and English words are.

### 注音 on the nine keys and on 大千

拼音's 键盘 setting also offers 注音九键 and 注音全键盘 (大千, keys named by their QWERTY place); the engine reads the codes.

- **Codes.** `Keyboard.ZHUYIN_NINE` (0xF0450+: 11 groups, 分词, the tone key and its five tones, the 37
  symbols) and `Keyboard.ZHUYIN_FULL` (0xF0490+: 37 symbols, 5 tones), routed by `KeyboardPair` to the
  sessions `InputMethodCatalog.ZHUYIN_NINE` / `ZHUYIN`. `Keyboard.keyedChar` turns them into the input's
  BMP characters (`ZhuyinKeys.BLOCK`, U+F880–F8B5, freed by `Action.Syllable.IDS` going from 99 to 98).
- **Segmenter.** `T9Segmenter` over `ZhuyinKeys.NINE` / `DACHEN` with a `KeySpelling.Bopomofo`: each
  syllable spelt by `Zhuyin.of`, a symbol a fixed key, an initial its zhuyin initial. A tone is a separator
  (`SyllableGraph.isSeparator`); `SyllableGraph.tone(edge)` reads it after the edge. On 大千 a space after a
  syllable with no tone is tone 1 (`KeyedSegmenter.tonesBySpace`), else it picks the first candidate. With 纠错
  on 大千 reads a symbol key tapped by its neighbour's edge as that one too (`ZhuyinKeyboard` a `TypingKeys` there,
  tone keys none; 061-neighbour-groups); so does 注音九键 a group key by the group keys around it (its group
  codes, since the user's 2026-11-16).
- **Keys and bar.** 注音九键 has the tones ˉ ˊ ˇ ˋ a key each down the left (˙ on ˉ's long press and
  swipe); the key after ㄖㄥㄩ's group is 分词 (tone 0) while something is typed, else a comma as punctuation
  maps it. A tone with nothing typed is not read (`PinyinSession.reads`): it types nothing. The bar's
  syllables are shown in zhuyin (`KeyedSegmenter.shownOffered`; an initial as its symbol, r as ㄖ), and one
  taken off it as well (`T9Segmenter.asTyped`), though its pinyin is what goes into the input. An initial
  taken goes in as its symbol typed as itself (`KeyedSegmenter.keyOf`), no separator: a final typed next
  goes on from it, and alone it reads its whole syllable (ㄓ is zhi). So a whole syllable shown as an
  initial is (zhi, chi, shi, ri, zi, ci, si) is left off the bar for the initial (`NineKeys.offer`).
- **Tones.** Optional. `PinyinDecoder`'s `toneAllows` (`PinyinData.tones.allows`) adds `Penalties.tone`
  (−4) for each word whose character cannot take the tone typed: soft, a word is never dropped.
- **Learning.** Kinds `zy:nine`, `zy:dachen` (`Kinds.isZhuyin`), grouped, no spellings linked (U-20 is
  pinyin's). A tone is no key of a code, as `'` is none (`PressedKeys.keyOf`): typed with tones or without, a
  word is one record. With a tone typed, a pin, first or used word of the code that a typed tone disagrees with
  (`HabitOrder.toneOff`, the decoder's `toneAllows`) is neither put in nor raised: it falls back with the other
  characters the tone puts after. `Retype` splits a record's keys without tones, so a word typed again without
  them counts as a correction. A code with a tone, written before 0.6.3, is never looked up again but kept (shown,
  marked 「旧记录，已不起作用」 in 已学条目, backed up, forgotten, unpinned as any). Custom phrases match each symbol's pinyin fragments (`ZhuyinKeys.PINYIN_WAYS`).
- **Top-1** (decoder alone, pinyin.tsv / pinyin-chat.tsv, `youmo-eval zhuyin`): 全拼 93.9 / 70.0%, 注音全键盘
  93.2 / 69.4%, with tones 97.4 / 83.4%; 九键拼音 87.6 / 51.5%, 注音九键 86.0 / 48.7%, with tones 95.8 / 70.6% (tones as the app allows them: `PinyinData.tones`; the eval passed none before 0.5.1, so earlier "with tones" numbers were without).

## Tables

A table added is entered in: `TABLES` of `runtime/shelf.rs` (its file, settings group and `TableOptions`) and Kotlin's
`InputMethodCatalog`; `EngineDataPlugin` (the file made); host's `profile.rs`; board's `offered_layouts.rs` (Kotlin's
`OfferedLayouts`); the names a theme's `@im=` takes (`theme/selector.rs`, Kotlin's `Selector.IMS`); its keys in `table_keys::TABLES`; a
command 切到… ([keys.md](keys.md#the-commands-and-how-one-is-added)); HarmonyOS's `common/InputMethods.ets` and the iPhone's
`Shared/InputMethods.swift` and `InputMethodsView.swift`; `youmo-eval table`. Its data comes with a new text pack.

No English among a table's keys (中英混输 is pinyin's alone): a key that cannot go on commits by 顶字, so an English word never gets
to its fifth letter; the owner decided against it.

`TableSession` ranks entries whose code starts with the input: an input of one or two keys (`SHORT`) in the table's
order, a longer one's shorter codes first, the table's own before the words
from outside it of a code as long (U-28), then the habits (below). (`no_sort_input_length` says only how many keys of a
0.7.3 first the upgrade leaves behind, `learner.rs`.) Auto-select (`autoSelect`, 打满码只有一个字时直接上屏) commits a
lone full code; 顶字 (`topOnNext`, `TopOnNext`) the first candidate when the next key cannot go on, a lone
full code auto-select left too (`waits`: 五码顶字 with auto-select off); 空码 is dropped by the next
key. A config from before `TopOnNext` (its group saying AutoSelect, not it) reads it as AutoSelect, and
a save writes it beside an AutoSelect off; iOS and HarmonyOS, which hand the engine only what is set, store
it as shown before AutoSelect changes. A tap with a place (`Action.Key.touch`, 错拼和按偏的键 on: `factory` hands it
`TableSlips.SLIPS`, a `SlipCost` with floor −1.5) is read as a key around it only where the key as
typed leads nowhere (an empty code, or 顶字) and that one leads on (`TableSlips`, asked by `TableSession.slipped` before
anything else reads the key: the nearest, then the one whose first entry the word model weighs more;
061-neighbour-table): never a code's first key, one past a full code or an end key, one put in before
the code's end, the wildcard, the pinyin key, a selection key or an end key, nor a code with the wildcard,
nor as one of them. Where the key would commit something (`TableSession.topped`: the first candidate shown,
as `autoCommit` takes it, by 顶字 or for a code that waits, below; a 简码, or a part of a code that shows the
character first, then the next code's first key, typed so on purpose most often) only past
`SLIPS.toppingFloor` (−1: the loosest that changes no word typed in the keys' middle, σ 0.15, five tables, both plans, seeds 1–3, both halves, where −1.5 changed one; a looser hand changes a few, 覅 → 要饭; −0.1 read a third as many slips) and for a key whose code's first table entry is another text the word model
weighs at least as much (the table's first, not the order the session would show: that is weighed only for
the code typed). Codes read toward pinyin entries alone (五笔拼音) are not read. A code with a key so read
(`TableSlips.marks`, a bit per place, moved as keys are put in and deleted; `TableSlips.places` gives them as
`Snapshot.preeditMarks`, a key a place, as the roots spell a key a character, drawn as pinyin's are) never commits itself as it is
typed; where its one candidate would have (`TableSession.waits`), the next key that cannot go on commits
it through `autoCommit`, as a full code's next key does, so the space after it is the new code's (the
user's call, DECISIONS「形码临键纠错：改读出的唯一码自动上屏」); else it waits for a space or a pick.
`youmo-eval table-slips` measures it on whole codes and on the parts that show a word first (`--plan prefix`). A code with entries, and
typing on target, are as without a place. The code keeps a cursor as pinyin's input does; a key typed before its end is put in there and
never commits by the next-key rule (the code is being mended, not full), a lone full code still
commits. `pinyinKey` (五笔 `z`, 二笔 `[`) looks a character up by pinyin, showing its code (the
cursor then the pinyin's);
`matchingKey` is the wildcard (五笔 `z`, 仓颉 and 二笔 `*`; in 五笔拼音 a `z` in what some pinyin entry starts with is a
letter: the pinyin first, then what the wildcard finds, and picks, pins and blocks go under the keys typed). The keyboard's 拼 key (`Action.LookUp`,
`Keyboard.LOOKUP`) turns a lookup mode on and off for a table with `TableOptions.lookUpKey` (二笔, 仓颉,
自然码: the scene's `table-lookup` flag puts 拼 in ⇧'s place; 五笔 keeps `z` alone and 五笔拼音, whose pinyin
mixes in anyway, none, both showing ⇧ (分词 while a code is typed with 整句连打 on, on the grouped and nine keys in 拼's place, on 五笔拼音's, which have no 拼, whether typed or not: `TableKeyboard.keys` is `'` then, which `table_extra` answers `apostrophe` to), whose capitals go in as they are and end a code by 顶字; each
table's pinyin session is made as it first looks up: `SessionFactory.MadeOnUse`): on, every letter looks up
(`PinyinLookUp.start(first =)`), a pick leaving it on; a code of letters typed when it is pressed goes
into a lookup (one with a wildcard or `;` stays a code), a lookup it started back into a code (`drop`:
`LookUpSession::hand_back`, the pieces picked put in and learned as a pick, the code keys after them the code
as typed, up to the longest, nothing of them committed or learned).
The mode (`TableSession.LookUpMode`) is held per input method by the `SessionFactory`, so it outlives
sessions made anew; `Snapshot.lookingUp` marks any lookup and `KeyRouter` puts 拼 (`LOOKING_UP`)
before its preedit. A table's roots (`TableRoots`: 仓颉's one a key, 王码五笔 86's 键名 and roots, 98's 码元 by its own 字根图) show
on its keys as `TableOptions.keyLabels` (`KeyLabels`, the group's `KeyLabels` option, defaulting to the
preset's in a group an older config already has); 仓颉's preedit and hints are spelt in them
(`TableOptions.shown`, one character a letter, so cursors are unchanged). What the keyboard needs of
a table is `Engines.tableKeyboard`: the mode and its roots from the settings, its non-letter code keys
once its session is made (the table is not read to answer), the same answer while none of them changed. **0.8.0**: neither a table
nor 笔画 offers anything (逐字打出后给出组词 and its prompt are gone); a table's run is learned from as it ends, and in 笔画 a word typed split (分词) that no dictionary has
is the user's as pinyin's are, 2 to 4 Han put in twice (`LearnState::form`; `LearnLog` keeps no row of one in `buried`, so none forms again, while an older version's record reads as it was written), and one of 5 to 12 picked in pieces at its first commit (its whole row carries `Row.SPLIT`, formed at once, undone with the commit). Characters typed one by one make no
phrase by themselves (U-28 C46: 自动造词 and its two settings are gone; an older config's `AutoPhraseLength` and
`SaveAutoPhraseAfter` are read by nothing): `TableRun` (`session/table_run.rs`) keeps the run of one-character commits,
and as it ends the words it gives (`table_run_words.rs`: the word model's words and each stretch of 2 to 4 it leaves as single
characters, each `word_like`: no grammar's character at either end, not one repeated, not all numerals) are learned the first time, each under its rule code
(`PhraseRules`), as is the whole of a run of 2 to 4 typed alone (`TableRun::alone`: only marks, spaces, line ends or the field's edges beside
it, told by the `Context` where a `Reset` or a key the app takes, Enter, ended it, and nothing another input method wrote since), however the model splits it; they are taken back with the
commit that wrote the word's last character (the run keeps each one's seq: `LearnLog::make_mine_of_run`, `record_of_run`). The
run is simplified at once, as its characters convert by those beside them; a word typed otherwise than it is simplified is a use
where the table lists it as typed, else not learned: it would be the user's under a code it is not typed by.
A Backspace that cannot be checked against the field drops the run unlearned; nothing is offered or tapped, and the platforms
draw no offer. A word so
learned is the user's in every input method (a `MineRow`, as pinyin's own), may take a lone full code (D8), and ranks by the PICK rows as
pinyin's (`TableHabitOrder`). 删除 of a word from outside the table (`TableSession::forget` → `LearnLog::forget`) takes it
from every input method, a delete in pinyin or in the user lexicon from the tables too, and it is not learned back from a
run (`BuriedRow`). Only a 0.7.3 table word that no reading could be found for stays a table's alone, under its code: a
`TableWordRow` (`SavedPhrases`; nothing writes new ones). 忘掉学到的 of the table's own entry is `TableForget` (type 17): the PICK stats and firsts of
that text under that code alone, pinyin's untouched; an older build skips it. `Forget.older` marks a
0.6.2 FORGET read back (no trailing flag), which still drops the text's table words as that build did.
为什么排在这 on a remembered word is `Why.remembered` (`Reason.REMEMBERED`, its uses under the code). 空格上屏联想词 (`EngineSettings.spacePicksPrediction`, off) has `reads(' ')` true
while a prediction would be taken: past 0.3 s of its showing, never the space right after a table
committed itself or after a space that took one; `Snapshot.spacePicks`/`spaceMarks` tell the bar which
one space takes, drawn as the first (`HostEvent.Candidates.lead`, `KeyRouter`'s `cursorIndex` in the list of all: the page's first while typing, -1
when space is a space, so plain predictions have no first; `Snapshot.spacePicksIn` the ms of the 0.3 s left, `leadIn`, for the bar
to draw it only once a space takes it). The temp modes' lists lead with the lit one's global index, -1 with none lit
(`TempModeCandidates.lead`: space then types a space).
`SharedWords` gives every table the user's words from the other input methods, coded by its rules:
those made, added, typed, and every word of an imported dictionary (owner, 2026-10-19), ranked after
the table's own. A full code the table has one entry for, which commits itself, takes the user's own
alone (D8, `SharedWords.mine`: made, typed, added by hand, coded on the fcitx thread at a field's start
apart from the listed ones, so no background coding decides whether the code commits; an import's word
once committed twice, in pinyin or in a table, whose commit of it carries its imported reading, the one
pending from pinyin if imported at several, and `Row.IMPORTED` for that alone, is typed: from then on
pinyin ranks it as the user's word too, though no table commit counts among pinyin's uses): then it no longer commits itself, space or the next code's key committing the first. An import's
or a merged dictionary's never: however big an import, a code typed blind keeps it (F2328 had 搜狗标准
393k take 五笔's auto-commit on eval text from 22% to 9% before this). `TableRegistry.sameCode` tells the
user lexicon of a word a table cannot type, a shorter code of it lone (blocked there or held back as rare not counted) and self-committing
(「二笔：打不出，前面几码就上屏了 工」 for 八国联军).
The dictionaries' words are coded in the background (`InBackground`, on `warmUps`) at the first key
after a user model is made or reloaded; till then a table offers the rest.
The user's words are held flat for a table (`CodedWords`, some 25 bytes a word), changed in step with the model, and stay
with `TableRegistry` when the table is let go (iPhone, HarmonyOS), the last one's alone (100 000 words are 2.5 MB), so coming
back to it codes only what changed meanwhile, the dictionaries' and imports' all anew where one was added (its place among them is by id);
an import's under codes longer than typed are read as the list is (`SharedWords::by_length`), not for every key. Tests:
`the_users_words_stay_coded_for_a_table_left_and_follow_every_change_made_meanwhile` (random changes against all coded anew),
`words_read_lazily_are_all_of_them_sorted_by_length`.
Options per table are in the host's `EngineOptions` (`engineTable(...)`) and `TableOptions`; prediction and 性能档位
are the shared settings on the 通用输入 page (`InputMethodSettings.SHARED`, `SharedInputFragment`), page size
on the hardware keyboard page (`HARDWARE_KEYBOARD`); each table's group in `androidengine.conf` still carries them.

Every table's words follow one rule, set at build time (`table --remove --words --pinyin`, decided on 五笔
86 and kept for all, `lexicon/README.md` "Words in the code tables"): the table keeps every entry
it ships but the typos, broken pieces and variants of `lexicon/remove.tsv` (one list for all tables, whatever the code), only reordered, under each full code the commonest first; words added from pinyin.data go
when under a tenth as common as their code's commonest; new words (the pack's) never go and count
ten times; characters never go; 简码 (codes shorter than the longest) stay as they are.

At typing time a table has the five every Chinese input method has (`TableLanguage`, made in
`SessionFactory.tableLanguage`, over the one `ChineseLanguage` handwriting and the tables share for a user model). A code's 重码 — the candidates whose code is all that
was typed, longer than two keys (shorter ones keep the table's order till the habits move it) —
are placed: the table's entries by the word model after the text before (`TextWords.logProb` over
the user's scorer), one blocked under the code left out of the weighing. The small sentence model
weighs them again at each key (medium and high; tables never run the large one). The user's habits then reorder it under the keys typed
(`TableHabitOrder`, U-28, PLAN §2.7), short codes too: the 重码 as `HabitRanker` ranks pinyin's after the
word before (U-02: picked once, before those not used; twice running over the first, first), a word from
outside the table after the table's first: the user's own from pinyin (second from the first time on), then imported
ones, then the table's other ones, a merged dictionary's last (with none of the table's own, the first of these is
first), and
with them a longer code's candidate picked under the keys typed (`TableSession.withPulled`; with no whole-code one the first shown ranked with them, as a code's first; never a pinyin
spelt one, nor under a lone code). A first 0.7.3 learned with no word before (it filed none), where that
table's 调频 (`OrderPolicy`) was on, is the code's first after any word (`ANY_PREV`; event `FirstsMoved` 20 and
row `FirstsMovedRow` 52, once per record by the settings then, a backup without it by the settings restored with
it; 五笔's one- and two-key ones, those of a table left off, dropped), behind a first after the word before, till
another is picked over it or 30 typing days unused. The move waits for the user's stored settings
(`EngineSettings.stand_in`: what an engine starts on before them, or defaults for a file that does not read, moves
nothing, and a restore with old firsts waits in its stash till then), so every host that opens the engine tells it them,
the iOS app's word pages too. No page shows a table's `OrderPolicy` now, nor 笔画's; the option stays in `EngineOptions` and
the settings schema, so a phone's and an old backup's reach that move (dropped, 0.7.3's firsts would go with it).
With the move, the input methods it was off for that have anything learned are written to `learn.order-notice`
(`Learner::upgraded`; a backup of 0.7.3 restored where the move is done adds those the backup used and this phone never did, `Learner::order_changed`; both
before the record, whose moved firsts say it was done, and a restore whose record is not written takes its own back; 笔画, on by default, where the user turned it off). `order_notice_due`, asked as a keyboard shows
and as its input method changes, is true for those of them used (a 五笔 by its version, `table_of`) till the first is said: `order_notice_told`, after it was, drops the file. Never in a password or
incognito field (`HostCore::order_notice_due`; Android looks at the field again as it says it, the engine having answered from its own thread) nor with the habits off, which it waits out. The platforms only say it. Never under a wildcard nor where the code is kept in order. Then the
one pinned under the code (`Habits.pin` on `Code(tb:<im>, typed)`) first;
`Session.why` says each one's tier, uses and that code (U-81).
What is put in is learned into the learning record (`KeyedRows`): a PICK row under the code typed
(none under a code with the matching key) after the word before, and a WHOLE row under no keys after
the word before, for 联想 (its words' uses and pairs only: no STAT nor FIRST of its own,
`LearnState.keyed`); their words have no reading, so `HabitCounts` never counts them for pinyin's
order (D28), and a pair to one is 联想's alone (`UserModel.setPair(byText)`: `probability` has it,
`decoderProbability`, which `UserScorer` reads, does not). A 联想 picked, there as in pinyin, is
learned so too, under `Kinds.PREDICTION` (`pred:<the word before>`, by its text). A 拼音反查 commit is learned as
全拼 (the lookup's `PinyinSession` learns into `Kinds.FULL`), the table's codes untouched. A long
press: 删除/忘掉学到的 for a word from outside the table, or the table's own where
the record knows it under the code; 固定首位 under the code typed; 屏蔽 of a word of two
characters or more with a reading (`TableSession.blocked_everywhere`) into the shared block list, so nowhere shown,
the table's own entry too, else under the code typed alone (event 15 `TableBlock`, snapshot row 65 `TableBlockRow` in learn.log,
`Habits.blockUnder`), a character too, read through `TableLanguage.blockedUnder`: the record's whatever
the session's habits, so blocks hold with 「用我的输入习惯」 off (U-93, C26); a block made while it is off still unpins the word in the learning record (the block wins, review R11 F3021), and an older build's table phrases are converted into the record once even while it is off (F3066). D8 counts the table's
entries of the code as texts not blocked there: one blocked lets the words from outside in, a row
twice is one. A word blocked
in the shared list is hidden among the table's own entries too (and in a glide), but a code it leaves with one candidate
does not commit itself, nor does a code whose only word is blocked (words imported, merged ones and phrases still show under it); a single character blocked in pinyin still shows.
The user's custom phrases (A1; `TableSession.phrases`, the built-in ones not) come under a code that
is their key, at their order but never first (`Ranking.placeCustom`, at least index 1): a table's code
and a phrase's key are both letters, and space must still commit the code's own first, so a code
typed blind keeps it. None where the code's lone entry commits itself (D8), nor do they stop one that does
(`Ranking.only` passes over text); a key longer than the table's code length never shows (the code
ends first). A wildcard's letter in a key is the letter. A key counts for `leadsAnywhere`. A phrase is text: not learned, never committing
itself, its long press `DELETE_PHRASE` (`Action.Unpin` → `PhraseBook.remove`) learning or not.
0.7.3's 恢复码表顺序 is gone (清空学到的 clears the tables' orders, pins and blocks stay); its event `TableOrderReset` is
still read. 联想 follows a commit until the next key. A long press on a
联想 offers Predictions' forget and block (block only where the table could block the text as a candidate, `SharedWords.blockable`: never a single character, since `UserLexicon` blocks a text in every reading and a character blocked would go from pinyin and strokes too), as handwriting's does: forgetting one forgets that entry's
reading and the tables' copy of it, blocking leaves it out of 联想 from then on.
`youmo-eval table <t.data> <set> --preset <p> --pinyin <pinyin.data> [--tier <t> --models <dir>]` measures
the 重码 typed first after the text before, codes too short to be sorted left out.
On pinyin.tsv (2026-10-16), the table's order → the word model (low): 五笔 76.4% → 93.3%, 二笔
63.0% → 91.9%, 自然码 75.1% → 93.1%, 五笔拼音 79.9% → 95.0%. On the same set (2026-12-04) 五笔 98 (`wubi98`, wbx98.data) 74.5% → 94.2%, 五笔拼音 98 (`wubipinyin98`) 79.8% → 95.4%;
`table-slips` (s0.2) recovers 3.6% of 98's slips (19.4% of the empty codes) and breaks none, 86's 3.4% (16.8%).

**On keys of several letters** (N44; `TableOptions.grouping`, a `Grouping`): the input is the keys' codes
(`NineKeyLetters`), a letter told (`TableSession::fix_letter`) or a key of one letter as itself, so a lone `z` or `*` is the wildcard and `zx` is not.
`table/grouped.rs`'s `Search` keeps, a layer a key, the codes the keys may be that go on to an entry or a word from outside, each with its range of the table; a
Backspace drops layers, a key adds one. With no grouping none of it runs. `table/grouped_rank.rs` orders them: pinned, then the
codes as long as the keys (what was learned first; under one or two keys each code in its own order and the most frequent head first, past that all by the word model
after the text before, of a longer list its 1,024 first by frequency, shared among the codes, are looked at and the 128 most frequent weighed, and `picked_char` having the sentence model choose among the first five), then the longer codes' words (`Rest`), read as the bar comes to them, the shortest
first, 64 at a time by frequency. A wildcard finds whole codes of the table alone, read off a copy of its codes made at the first one (8 bytes an entry), at most 10,000 entries
as on the 26 keys, shared among the codes; a `z` that starts pinyin lists pinyin from its first key. `by_place` weighs a key's letters by where it was tapped (`NineKeyLetters::weighed`, 双拼's own groups' too).
The user's own words, learned ones too: the two of most weight before the table's second, the others after its.
Nothing commits itself; a key past the longest code, or leading nowhere, tops the first (顶字) as `top_on_next` says, the one setting for every keyboard; where pinyin goes on past the
longest code (五笔拼音), as on the 26 keys, a key tops only once no pinyin goes on by it: on few keys often not. Order, pins, 往后排 and blocks under a code are filed by the
keys (`TableSession::filed`) in a kind of their own, `tb:<table>:<the groups>` (`kinds::table_keys`), its keys the same codes whichever keyboard has the groups (`NineKeyLetters::filed_code`), so neither the 26 keys' records nor another grouping's are read or changed; 0.8.0 keeps such a record as it is.
A word typed a character at a time is learned as on the 26 keys: the user's by its characters, so every keyboard types it, or, the table's, a use under the keys against what they list first with nothing learned.
The page of pins and 往后排 names the table and its keyboard (五笔98 · 14 键: `LearnedItemsFragment.onKeys`, `ItemRow.form` `table_*`) and writes the keys as letters. The code row reads as the first candidate's code, a hint is its whole code, Enter puts in the row.
`youmo-eval table-grouped` measures it (specs/testing.md).

*Its keyboards.* Each table has one session a board (`im::TableBoard`: 18, 14, nine keys, a layout's own groups), `<table>#keys18`, `#keys14`, `#keys9`, `#keysOwn` (`im::table_on`), in the
table's `KeyboardPair`, made at the first key of several letters; the table's own name stays its 26-key session. A key is a tap: `table_tap(board, code, x, y)`
(`TABLE_TAPS_18` U+F0700, `TABLE_TAPS_14` U+F0900, `TABLE_TAPS_NINE` U+F0B00 of the digits 2–9, a layout's `TABLE_PLACES` U+F4000; 0.5, 0.5 where no place is known), a held key's letter `table_as_itself(board, c)`
(U+F5200), 拼 `table_look_up(board)` (U+F5400). They are codes of their own as pinyin's go to pinyin, and every table reads them (`KeyRouter`). A board turned to in the middle of a code puts the code in as typed.
The 18 keys file `l;` and `l` alone as one (`NineKeyLetters::for_table`), and a layout with the same groups with them. Groups edited drop the `#keysOwn` sessions.
A held letter goes into the code as itself while one is typed (`z`: the wildcard, as `1` is on the nine keys) and into the field otherwise.
`1` guesses in a code alone: after a full one it puts the first candidate in and then itself. With nothing typed the keyboard types its marks (`LetterBoard`), as on pinyin's. A character that is no board's code (the 26 keys', a hardware keyboard's), typed while these keys have nothing typed, goes to the 26-key session if it is a mark that starts a code or a lookup there (`[`, `*`, 二笔's `;`), the run typed before it left as by a letter there: whole only if the next context has a mark after it, nothing having come of the code; any other mark stays with the board's session.

*Telling a letter.* While typing, `Snapshot.syllables` is the strip: the letters the leftmost key still open may be, those that lead to something, in the key's order; a key of one is
skipped, `z` as the wildcard is never there. A tap is `syllable_key(index, syllables_id)`, as pinyin's strip; one on a list no longer shown does nothing. At the end of the code Backspace gives back the last letter told before it
deletes a key; amid the code it deletes the key, its letter with it. In a 拼 lookup the strip is pinyin's syllables.

拼 is on every such keyboard but 五笔拼音's (`table_keyboard(<session>).look_up_key`); the 18 keys' `z` starts one for 五笔 too. It reads pinyin off the same keys (`T9Segmenter`), and turned on or off amid a code
takes the keys over: as many as a code takes when off again, a sentence's with 整句连打 (its key is there while 拼 is lit), `z` left out of one. No glide is read over keys of several letters, and 你的词 warns of no word there (`same_codes`): nothing commits itself.
A run typed a character at a time is ranked, to see what its keys list first, after the word before the run and without the sentence model, which would cost the key that ends it.

*整句连打* (`TableOptions::in_sentences`; `TableSettings.sentence`, 五笔's and 五笔拼音's, 86 and 98: `Wubi/Sentence` and `WubiPinyin/Sentence`, each its own, off by default; 自动上屏 and 顶字 keep their values and do nothing meanwhile, their rows greyed by the settings schema (HarmonyOS: `inSentences`), `not_in_sentences`). Codes are typed on end with no space, on the 26 keys and on keys of several letters.
Nothing commits itself and nothing is topped. One code lists exactly what it lists with 自动上屏 and 顶字 off; past the longest code, parted by 分词, or leading nowhere, what is typed is a sentence (`TableSession::reads_sentence`).
`table/sentence.rs` is its word graph: the words of every run of keys up to the longest code, joined by the word model in a beam of 32, each key going on from the last, a change in the middle from there.
A run's words (`session_sentence.rs`, `words_of`) are the table's and the user's of that very code, those blocked, hidden or withheld left out, the likeliest 64. A word costs 2 (log10) more by a code that lists another first where it has a longer one; one the model has no word for is its parts;
a word a sentence never puts in unasked costs `CoarseWords::PENALTY`. Of the beam's sentences each word typed the other way than most, by its whole code among short ones or the reverse, costs 1. The sentence model chooses among the best five, a character worth 0.5: codes of as many keys read as more or fewer characters, and the model leans to the fewer.
Listed are three sentences, two whose last code is not done yet with what is left of it as the hint, then the words the sentence may start with; one of those picked is chosen, and once every key has its word all goes in. Its rows offer nothing to a long press.
What is learned is one record with single codes (`put_sentence`): each word is counted under its own code after the word before it, as the first where the sentence was put in as read, else as picked over what the keys alone read there; the words in order go to 联想. New words are learned by pinyin's rule alone, since one who types whole words at a commit says where they end: what is put in at one commit, 2 to 4 characters in more than one part, that the table has no code for and the user's words lack (`new_word`; a word 五笔拼音's table has in pinyin alone has no code, so it becomes the user's and gets one), is a whole row with its reading (`Row::NONE`), which `LearnState::form` makes the user's the second time, as pinyin's. Nothing is cut out of a sentence nor of characters put in one after another: `TableRun` is told nothing with the option on, being for tables typed a code at a time. It is one commit, taken back whole as the sentence is deleted, with no kind of row older versions lack.
A sentence reads by that record too (`run_of`): a word pinned under its code stands for all of its keys, one put last there is read only where no other is, and one put first after the word before it (`Habits::firsts_of`) adds 2 (log10), 1 where it was picked once, which counts only against other ways to part the keys. Words of codes shorter than 2 keys, 3 on keys of several letters, add nothing: they are the starts of too many codes. The model chooses among the readings that keep those of the first.
The code row is the first sentence's codes apart, a chosen word as itself, 分词 as `'`. A tap on one lists it alone, ranked after the sentence before it, and there a letter is told and a long press pins, blocks or puts last as for one code; a pick changes that part alone, and it stays whatever is typed after. The same tap, a key or Backspace goes back to the sentence, and so does a space, or a pick for the user (`COMMIT_FIRST`), once the part has no word left, its last one blocked or forgotten.
`'` is 分词 while something is typed, no word going over it. Backspace takes a cut or a choice before the key. `z` (the nine keys' `1`) is a wildcard in one code and does nothing in a sentence; a code with one becomes the word it shows as the next key comes, or, whole with no word, goes as that key starts the next. No tap is read as the key beside it inside a sentence. It takes 64 keys at most. A glide goes on with it, 分词 before what is glided, all of its keys or, past the 64, none (`Session::has_room`).
Where some keys have no word, a mark (and a space with nothing left to pick) puts in what reads, then the rest as letters, in the order typed: nothing is lost, and nothing goes to the app before it.
*整句连打 in 五笔拼音.* The table's pinyin entries are words of a run beside its codes, so a run is as long as the longest of them (`TableDictionary::longest`, 12 keys); a run past the longest code that spells none is not looked into.
A word in pinyin costs `SPELT`, 0.5 (log10): pinyin is spelt whole, so it stands for more keys than a code, and what a code and pinyin of the same letters read is the code's where the sentence likes both. No other charge of a code's is pinyin's, nor does it say which way most words are typed. The first 64 of a spelling are looked at, a word learned past those too.
Pinyin goes on past four keys, so what is typed is a sentence only once no code and no pinyin entry starts with it, or a part is cut or chosen (`reads_sentence`): one code and one pinyin entry, typed whole or not, list what they list with the option off.
Pinyin not done at the end is guessed as a code not done is, a last key alone too where no word is of it (`z`), by the first entries of each syllable it starts where there are more than are read one by one. Where no reading takes every key, the row is that guess's, so its last part stands alone.
`z` is a letter where pinyin starts with it, whole or as far as typed (`guess_waits`); elsewhere it is the one code's wildcard, as `1` on the nine keys always is.
A pick, a pin and what is learned go under the keys, pinyin's too, as in a code alone.

`youmo-eval table-sentences` measures it (specs/testing.md).

五笔 98 is not an input method of its own: `WubiVersion` (86/98, top-level in `androidengine.conf`, one for
五笔 and 五笔拼音) makes `EngineSettings.tableOf` resolve `engine-wubi` / `engine-wubipinyin` to the tables
`engine-wubi98` / `engine-wubipinyin98` (`InputMethodCatalog.VERSIONS`). Sessions are made under the resolved
id, so all a table learns under a code (its `tb:` kind, remembered words, blocks, the order reset, the merged
order file) is each version's; the listed id, settings group and keyboard stay 86's. The app sets 98 only
where the text pack lists both tables (`EngineBridge.configure`); a missing 98 table is no error to the
rare-character grid (`TableRegistry.beyondBasic`).

## 笔画 (the stroke input method)

`InputMethodCatalog.STROKE` (`engine-stroke`), its own session (`SessionFactory.stroke`, `StrokeSession`) over
`EngineAssets.strokeIndex()`/`strokeWords()`; not a table (a stroke string is no one character's code, and the
table's 自动上屏/空码/顶字 rules make no sense for prefixes). Its keyboard sends `Keyboard.STROKE_KEYS` (0xF04C0 up,
eight: h s p n z, 通配, 分词, 重输), apart from 笔画筛选's `Keyboard.STROKES`; `Keyboard.keyedChar` turns them into
`StrokeKeys.CHARS` (U+F860–F867) and only this session reads them (`readsCode`). A hardware `h s p n z` types the
strokes, `*` and `'` while typing.

The strokes (`engine/stroke.data`, a `CodeTable` of `h s p n z` codes) are one order a character, the mainland's
way, no other: `lexicon/stroke-order.tsv`'s shapes, then `lexicon/stroke-kinds.tsv`'s kinds for every other
character rime-stroke had in the BMP and the rest of the 通用规范汉字表 (27,863; `youmo-dict strokes`). 笔画,
笔画查字 and 笔画筛选 read only it, the card too where the tsv has no shapes, so all three platforms agree.

- **Pattern.** The keys make a pattern of `Strokes.KEYS` letters, `*` (any stroke) and `'` (between characters; a
  second in a row is dropped, at most 12 parts, `StrokeWords.MAX_LENGTH`). 通配 and 分词 with nothing typed type `*` and `、`, so no pattern starts
  with `*` unless edited so with the cursor (a later part may); 重输 clears, idle does nothing. A key no stroke commits each part's first candidate
  in turn, drops strokes that find nothing, then is the app's. Shown as stroke shapes with `＊` and `'`; Enter commits that, Esc clears.
- The cursor (`StrokeSession.cursor`, a place in the pattern; a shape is a key) moves by a tap on the code row, a slide on
  space and the arrows, as a table's: keys go in there, ⌫ takes the one before it, the candidates stay those of all the
  strokes. A 分词 never stands first or beside another: typed so it does nothing, left so by ⌫ one of them goes.
- Imported words (`StrokeUser::imported`, the places of each length kept, not the texts) are whole words of the parts alone, never
  in a sentence nor a first part's, as pinyin has them start only: right after the dictionary's first where every
  part writes its character out, else after its first `IMPORTS_AFTER`. Put in it is `Row::IMPORTED`, so the user's at the second time. The words of
  a dictionary merged into the base one (`StrokeUser::merged`) are typed by parts alone too, right after the dictionary's
  own, as 五笔 lists them: found in `merged.strokes.ymc`, `stroke-words.data`'s format over that dictionary's places.
- Emoji, symbols and the built-in phrases' dates (`place_asides`) by the tables' settings and closures (`factory::asides`),
  placed by `EmojiCandidates::placed`: the names are the first five that take all the strokes, and the characters written in
  just those strokes count as lifted, so that they stay before them. One put in is text: no row, and no word with it in it.
- A pick of the first parts (`Piece`: its text and its strokes) stays in the code row and goes into the field with the last one, in one
  commit: a whole row a piece, each after the word before it, then the word they make. A tap on it, or a step left past
  the strokes, goes back to it (`Held`) as pinyin's: its strokes alone are the pattern, the one picked first in the list;
  one of all of them keeps the pieces after it, a shorter one leaves their strokes, ⌫ takes it and those after it back, a stroke typed
  goes in after it. The last stroke after a piece deleted takes that pick back too. Picked again from its own strokes' list it is
  a use under them. At most twelve parts, the pieces' among them. What puts all in (Enter, a key of the app's) puts the pieces
  in first, a commit of their own, the strokes shown after them being no word's.
- **Characters.** `StrokeIndex.chars`: every character whose order the pattern starts, each once by code point (one
  past the BMP is two units of the table's text). With no `*`, the
  table's prefix range; up to `SORTED_MAX` (4096) entries are scored and sorted, more (a first or second stroke) walk
  `Strokes.order` (the whole table likeliest first) lazily. Up to `EXPANDED_MAX` (3) `*` expand into 5^w ranges;
  more, or a part's leading `*`, walk the order comparing each and stop at the first hits; the session looks through 3000 characters at most
  (`StrokeSession.MAX_LOOKED`), however many 生僻字屏蔽 holds back. The order, ranks and word buckets are made on the
  warm-up thread when 笔画 comes up (`EngineAssets.warmUp`); the ranks, and buckets
  held in memory (a mapped file stays open), are let go, with 笔画's session, as another input method comes up (`EngineAssets.dropStrokes`,
  `FieldContext.context`; the table's own `order` stays with it), and a warm-up still queued then makes nothing
  (`wantStrokes`). At most `MAX_FOUND` (300).
- **Order.** The first `RERANKED` (64) by the text before (`TextWords.logProb`, as a table's 重码), then the two
  likeliest characters whose strokes the pattern is whole of at places 2 and 3 (`WHOLE_PLACES`; one already in the
  first three stays where it is and keeps its place, the others moving down), then the uses (`TableHabitOrder`, always: 0.7.3's `[Stroke] OrderPolicy` orders nothing now; it stays in the schema and in backups for `order_notice_due` alone, above) and a pin, both under
  `Code(Kinds.table("strokes"), pattern)`, the kind 笔画查字's blocks use; a pattern with `*` is never learned under.
- **Words.** With a `'`, `StrokeWords.find`: the sentence model's words of 2–12 characters each of whose parts its
  character's orders start (an empty last part: not typed yet), likeliest by the `Score` given, asked once a word as
  the buckets are made: `StrokeWords.of` (the app's `EngineAssets` and youmo-eval's `stroke-input` alike, `splitScore`) scores a word the likelier of whole
  and as split (`TextWords.logProb` with no text before), as the model mostly splits some (是不是 whole scores
  −6.5); whole stays in the max as the 16 743 words past the model's score `<unk>` whole, often above their split. A
  2-character shortcut of the split gave the same scores but no time (about 330 ms on a Mac either way), so none. Bucketed by the characters' first strokes (775
  buckets; a character past the BMP in none, a word being held to its parts a UTF-16 unit each), each bucket likeliest first and merged; a first part fewer
  than `FEW_ENTRIES` (512) table entries start (a whole character typed) instead walks the words of each of its
  characters (`byFirst`: by length, first character, likeliest first). 40 000 words looked at most (`MAX_LOOKED`),
  5 000 where a part is empty or starts with `*` and the first part is not few (`MAX_LOOKED_ANY`); a word is held
  to the parts by `Vocabulary.length`/`char`, its text made only for a match. The buckets, `byFirst`, the long
  words' list and every score are a file, `WordFile` (`stroke/word_file.rs`, a `DataFile` of kind 5, 3.1 MB), since scoring
  every word takes 0.2 s on a desktop core and seconds on an old phone, which no key may wait for: `engine/table/stroke-words.data`
  in the text pack from v5 on (`youmo-dict stroke-words`, in `compileEngineTables`; under `engine/table/` because apps before
  0.8.1 refuse a pack with files anywhere new). With an older pack it is made once on the phone, in pieces as the
  keyboard idles (`StrokeWords::warm_up_some`, `Making::work`: 1 024 words scored, or 8 192 put in their lists or sorted
  there, a millisecond or so on a desktop), and kept as `stroke-words.ymc` in the additions' indexes directory
  (`StrokeWordFiles`; not where only the app may write there: made in memory each time then), written on the warm-up executor beside under a
  name no other build has and renamed; deleted once the pack brings its own. Either is told apart by the CRCs the
  headers of `pinyin.data` and `stroke.data` have (`word_file_key`) and by `WordFile::VERSION`, **raised when the scoring, the order or
  the format changes**; one that does not fit or is damaged is as none. A mapped one stays open through every switch
  (30 KB), one in memory is let go with 笔画. Tests: `word_file.rs` (random words against each list sorted by itself),
  `tests/runtime/stroke_words.rs` (made once, a full disk, a kill before the rename, a damaged file, another pack, two at once). Words of 5–12 characters (6 588) are in no bucket (5^n mostly empty): one `long` list likeliest
  first, walked whole up to `MAX_LOOKED` (`BUCKETED` 4 the longest bucketed). First, up to `TYPED_FIRST` (4) of what
  was put in whole lately (`Habits.typedWhole`: `wordUses` with no reading in the last 30 typing days, by 笔画 or a
  table, most used then last used, the 5 000 first of all lengths, gathered once a day and each commit's put in place, `habits::Whole`)
  that the parts match, however many strokes each character had then; the rest after the dictionary's first 64. The user's words come from a
  cache by length, in no order, a length gathered at its first use and then changed by the texts the model tells
  (`UserModel::own_texts_changed_since`, as a table's coded words); those the parts match (each first character looked up once, `FirstMatches`)
  are sorted by their counts at each key: owned words most typed first, then the hand-added ones (`added_texts`, read anew as
  `added_changes` moves, none while habits are off); two at most
  ahead of the dictionary's (`OWN_FIRST`), the
  rest after its first 64; a word blocked in pinyin (`blocksText`) is neither. Then sentences (`sentence.rs`,
  where the dictionary found fewer than `MAX_FOUND`), 10 at most: for every run of parts the words that fit it (the user's own, then the
  dictionary's 64 likeliest of the 3 000 looked at, of all of 5 characters and more; a part alone its 48 likeliest characters), joined in a beam of 48 by the word model after the text before; a
  character written in just its part's strokes counts `WHOLE` more, a coarse word `CoarseWords::PENALTY`. The runs and beams of the parts before the one changed are kept from key to
  key (`Spans`, let go as the user's words change), and the runs of those after it, moved with them: a key at the end makes those ending in the last part alone, one in the middle or a pick of the first parts the beams after it too; the counts bound it, no clock. No tier's sentence model picks among them: the
  small one was right at three strokes a character one time in a hundred more, written out less often, for slower keys. None of two parts where one starts with `*`. An empty last part: the sentences are of those before it. A word the dictionary lacks made of each part's likeliest character of just its strokes (`of_wholes`: 日'王; parts of 3
  strokes or more, none with `*`), not already among the typed or the user's words, goes second (`WHOLE_PLACES[0]`), as such a character is among
  characters (of 5 parts and more after the first page's words: seldom a word); the habits may still move it. Then those used (`Habits.used`) or pinned under the code that the parts match, wherever the model now puts
  them. The uses order all these; `why` then says 按每个字的笔顺认出来 (`Reason::Strokes`: `Tier::Alone` under the strokes' kind) of a word in `typedWhole`, 你的词 of an own one, where no use under these strokes does. The typed, own and hand-added words are held to the parts by code point (人𬌗 is two). Then the first part's characters (`charsFound`), a pick
  put in the code row as a piece and leaving the rest typed (none left, `p'`: a pick as any, 联想 after); not by the uses after words,
  whose ranks (`offers` FORGET, `why`) they would replace; alone, and by it, where no word is found.
  Of three parts and more, words of the first ones stand between (`first_words`: those the best sentences begin with, then by the word model and `LONGER` a character), `Found.partial` the parts
  a candidate takes. The order after what the lists above have (`FIRST_FEW`): a sentence, 3 such words, 2 characters, then the rest of each (3, 2 and 2 of up to 4 parts); with fewer than
  `TOLD` (2.3) strokes a finished part on average (all but the last, or the order would turn as it is typed) the words and characters go before the sentences. Of three parts and more
  with that few, where the best sentence is likelier than the best one word by more than `APART` (2, in the word model's log probability), the 3 words and a sentence go before the dictionary's
  words of all the parts, after the user's and what was used or pinned here. As 分词 is pressed the first `LEFT_FIRST` (4) of what the parts were stay first, longer words after. By `youmo-eval stroke-sentences` over the chat set, the sentence is
  first 26 % of the time at 3 strokes a character, 47 % at 4 and 94 % written out; at 2, put first, it would be 7 %, its first word on a page of seven 46 %.
- **After.** 联想 as a table's (`Predictions`). A word typed with 分词 that the dictionary lacks is learned by pinyin's own rule, so that pinyin and the tables type it too: 2–4 Chinese characters, a WHOLE row of no origin
  put in twice within the window (`LearnState::form`; once in pinyin and once here too, at the reading pinyin gave it: `pending_reading`), whole, part by part or by a key after them, not one deleted. Only characters the list showed count: pinyin's first candidate reads all that is typed, 笔画's need not.
  Alone in their commit (the rest unread, or back in the field as keys) the pieces count so; before what Enter puts in as typed 2 to 4 characters do not, as in pinyin. Pinyin learns none of 5 and more; here one of 5 to 12 picked part by part, none of the parts a sentence of 5 or more, is the user's at once (`Row::SPLIT`) unless deleted before. Such a sentence put in whole is a commit of its words (`TextWords::boundaries`), as in pinyin; what a key put in after picks is no part of the word where that is
  longer than 4: the pieces picked before it are, if 5 or more, and stay the user's when all that went in is then deleted (a key passed on to the app ends what a deletion takes back). A key, 0 or a panel's symbol puts in the first candidate that reads all the parts (`StrokeSession::whole`), unlearned where it is not the first; part by part only where none does. The parts from one that no character starts with are dropped, by all three alike and as handwriting begins; what is picked goes in. Under 首字 a symbol puts in what the filter kept, not `whole` (`Session::pick_kept`). At a pick gone back to, what goes in for the user leaves it as picked, unless the host names a candidate further down its list: that takes its place, and with the rest, never shown, makes no short word. A piece picked where nothing is learned (a private field) leaves the whole commit unlearned, as pinyin's. The word is undone with
  its commit; never a blocked one. A forget buries the user's words (theirs by the record, imported or hand-added;
  `Forget`'s last byte, always written) and here one only put in once: nothing typed learns them back. A dictionary's word has its uses gone, and is learned again. 0.7.3's `Forget` ends before that
  byte (`ForgetUnsaid`): `LearnState::apply` buries only what was the user's own then (`mine` or an import), not a word a table
  keeps (0.7.3 left it there), nor a hand-added word the record has not as theirs: the list it stood in is a file of its own, so the log does not tell
  its deletion from a dictionary's word's. `LearnState::replay`, by which every log is read, also has an `Absorbed` of 0.7.3's 记住 (`remembered`, a `TableWordRow`) lift a burial. An import of a buried word lifts that, so taking its batch back is no deletion. A block from a table,
  笔画, handwriting or a prediction, none of them read by keys typed, takes every reading of the text (`UserModel::however_read`). 忘掉 and 屏蔽 of a word (two characters or more) are the shared list's, whatever strokes it was typed by; a character's, or a word with no reading's, are the pattern's alone. Characters typed one at a time teach no word, as in pinyin (`StrokeSession` has no `TableRun`). 0.8.0 kept words of them
  as event `RunTyped` 19 and snapshot row 51 (`records::retired`): `Reader::decode` answers none for either, in a backup too, so they are gone from the file at a later fold or
  rewrite (`log_rewrites::spans`; a tail copied whole keeps them once more); the numbers stay taken. `WordUseRow` ends with the commit the text was last put in by, for the order of one day's. Picks are `KeyedRows` of kind `tb:strokes`.
- **Speed.** `youmo-eval stroke-input <pinyin.data> <stroke.data> <set> [--split]
  [--limit <n>]`: each sample typed a character at a time in its order with the text before as context,
  every key timed; how many strokes until each character is first (or on the first page), and with `--words`
  each dictionary word by 分词 with 1–3 strokes a character; probes time the keys the index helps least (a first
  stroke, a leading `*`, a word, 分词 right after a whole character). A key's
  allocation was held under 2 MB on a table of the size with 10 000 user words.

## English

`EnglishSession`: word-at-a-time, as Gboard. The candidates are the word typed and what it may be
(`EnglishDecoder`: spelt, started, or spelt with a slip); a key typed as one beside it costs by where
the tap fell (`Action.Key.touch`, kept a place each beside the input; 061-neighbour-english): pinyin's
`SlipCost` (σ 10 dp, never below 0), at most `far` (a tap in a key's middle costs about as much: 2.2–2.8 on
a phone's keys 32–36 dp wide), the fixed `near` where a key has no place (a hardware key, TalkBack); a word that is none is corrected and
space commits the correction; backspace right after takes it back and that word is never corrected
again; so is a word picked over its correction, and one whose correction a tap back takes back
(`Corrections`: the cursor put right after a correction of the field's last few, the word typed is
the one candidate). Space after a word adds a space and predicts; punctuation moves that space
behind it; double space is a full stop. Inside an address in a plain text field (`inAddress`: the
run of ASCII back to the last space has `@` or `://`, or is `www`/`www.`…, read off the session's
128-char edge, which a Context fills with only `HOST_CHARS`, 64), `.` is the address's as `@` is:
no space after, the session's own space before it taken back, none before a glide after it; its
words are neither corrected nor learned; nor is the rest of a word gone on with after its space was deleted or the
cursor put behind a part of it (`tail`: the edge ends in a letter, or an apostrophe after one). `EnglishUser` reads the words from `learn.log`, each word
committed an `EN_COMMIT` (prev, word, typed, how; its flags byte as `COMMIT`'s): counts over the last 30
typing days; never corrected (`EN_WORD` flag) and added words kept till deleted on the English
page, which gives a word back to correction. Typed twice is not enough (D11). A search walks the key order's runs of one
next letter down from the root, and nearly every word's first three letters are within the slips of any keys: those runs are kept
(`EnglishData::first_runs`, some 80 KB, made in the warm-up) and each letter's cost on each key worked out once a search, which halved a
full-keyboard key. `Misspellings` corrects common misspellings the web taught the model as
words. Auto-capitalisation is the keyboard's (`AutoCaps`), not the engine's, which is told the setting
(`EngineSettings.english_sentence_caps`, `HostCore::set_sentence_caps`, where it changed) for the words it predicts at a
sentence's start: off, only a name keeps its capital (`is_name`: the data has it with its capital alone, likelier so by
over `NAME_MARGIN`, or with one inside), and is learned with it from there too. On the nine keys with no Shift a word the
data has in both cases comes in lower case first, in the likelier one's place, unless the words before make the capital
likelier by over `CAPITAL_MARGIN` (from the US; tell us): `lower_first`. A field asking for capitalised words has Shift
pressed for the user, which the engine is not told: Street after Main is learned so.
The user's custom phrases (A1, the built-in ones not) come under a word typed that is their key, in
any case (on the nine keys as the keys' letters, `PhraseKeys`), at their order but never first
(`EnglishPhrases`, `CustomPhrases.place(from = 1)`): space commits the word typed or its correction
as before. Which candidates are phrases is known of the list it placed them in alone (by identity), so
predictions and a correction tapped back have none. Where the nine keys find no word, the guess
space commits (each key's first letter) is put first, the phrases after it. A phrase picked is
committed as it is, no space after, not learned.
Long press: `DELETE_PHRASE` alone.

Glide typing: the keyboard (Android's `GlideInput`; `board/src/glide.rs` deciding when a finger glides
rather than taps, swipes or holds) hands the path, in key widths across and rows down over where
its letter keys are (`engine/glide/GlideLayout`, a letter on two keys on the split keyboard), to
`Engines.glide`, which reads it as the input method does (a pinyin's or a table's readings found
then, `GlideSession.read`: a path the decoders slip on loses the glide, not the key), then sends
`Keyboard.GLIDE` carrying it (`KeyEvent.payload`, to `Keyboard.onEvent`), as handwriting sends
`INK`; `Action.Glide` commits the best word with the session's own space and offers the others: a pick replaces it, a
backspace deletes it. `GlideDecoder` walks the words' key trie with `engine/glide/GlidePath`: a
letter goes on only where the path passes near its key in order (first and last near its ends), and
a word is scored by the model less SHARK²'s location channel (the mean distance between the path
and the word's keys joined, each resampled) and how near its keys come. `youmo-eval english-glide`
measures it on simulated paths (key centres off by a Gaussian of 0.3 key widths, a touch point
every 0.05): 94.6% first, 97.5% in the first three, 0.7 ms a word on one desktop core. Besides
the shape and the keys, `GlidePath` costs where the path starts and lifts away from a word's ends,
and each turn of the path (by how far it turns) that none of the word's keys is at: a finger turns
on the keys it means. Words the user committed that the data lacks glide too: `EnglishSession` holds each to the same `GlidePath` and scores it by the user's counts less the cost. Whether a glided word needs a space before it is read off the
field's char before the cursor, as the host tells it (`Action.Context`), or what the session
put in itself; what was written in a field now empty (`Action.Context.cleared`) is scored after
but is not before the cursor: no space after it, and no Backspace takes any of it (`clearedAt`); a field not learned from tells nothing (user decision F2074: such a field's text is
not read at all), nor does what the keyboard typed there (`KeyRouter` sends no `TYPED` from a
PasswordOrSensitive field: a password shown is Sensitive, not Password, and so looks like an
incognito field), so there only the session's own glide counts; after typed text, a Backspace or
an arrow nothing before the cursor is known, and a glide gets no space before it (part of the
F2074 limit). A glided word always takes its in-sentence form (`inSentence`): the data's
sentence-start "Hello" is "hello" anywhere, a word the data or the user has only capitalised (London,
iPhone) keeps it; a capital comes only from Shift, as for a word tapped (`AutoCaps` turns Shift on
under 句首自动大写 in every field but a code one, the board's `english_field`: sentences where the field asks no capitals) and goes on no word with one inside (iPhone, `first_upper`, `NineKeyWords::in_case`), Caps Lock all capitals. Where English suggests nothing (`KeyRouter`'s
`suggestsEnglish`: a code field, a password, URL or email, or suggestions off) the keys type themselves.
A one-time code's field (`Typist::set_corrects(false)`: `Typing.codeField` on HarmonyOS, `FieldTraits.corrects` on iPhone; Android is not told
which it is, and takes it for a number's) has words offered, but a space or a mark after one puts in what was typed, and 句首自动大写 gives no
capital; words or all of them in capitals because the field asks so stay on iPhone (`field_capitals`). 快速输入 and Unicode input opened there keep both for
themselves (`Typist::types_english`).

On the nine keys English takes `Action.NineKey(digit, upper)` (the host `Keyboard`'s
`NINE_DIGITS`, 0xF0040 up, past `LETTERS`, clear of INK and GLIDE). The input is then digits
(`'` from 1, kept in place) and `NineKeyWords` reads it: an `EnglishDecoder` whose substitution is
`nineKeyCost` (a digit fits any of its `NineKeyLetters`, the same 按键字母 as pinyin's nine keys; a letter only
itself) and whose every edit costs `NINE_KEY_COSTS`' `NEVER`, the user's own words matched the same
way; a digit tapped with a place (`Action.NineKey.touch`) also fits the letters of the digit key next
to it that the tap leans to (`EnglishDecoder.nineKeyTap`: pinyin nine keys' `SlipCost`, floor -3: on keys
80–88 dp wide a tap within about a tenth of the width of that edge), 2
dearer where some word of the keys as typed is among the words (`legalSlip`, as pinyin's legal slip:
without it one word of 19669 typed on target went wrong, `not` read `you`), then words as long as the keys first, completions after, each by score, in the case Shift gave
each key. A letter a long press pinned (`Action.NineKey` with the letter, `Keyboard.NINE_LETTERS`
from 0xF0060; where English does not suggest the addon swallows the digits and types the letter) is
itself among the keys, and marks the word the nine keys' (`pinned`) though no digit is left: never
corrected, first among the candidates when every letter is pinned (a prefix of longer words too), and
a word so spelled the data lacks is learned and offered by its keys after (owner 2026-10-20). The
preedit and `typed()` are the first candidate, else each key's first letter
(`NineKeyWords.firstLetters`, a guess not learned), so space, punctuation, Enter and the
arrows commit a word, never the digits; the cursor stays at the end; `keypad()` picks the nth
candidate (`picksByDigit`). `youmo-eval english --keys nine` measures it (2026-10-20, english.txt:
95.9% first, 98.4% in the first three). `--hand s0.2` (TouchSim's hand, either keyboard) taps each key
with a place and gives rows as the session reads it (`-t`) and as with `readsTouch` off (`-0`):
clean, a slip a word (`slip1`, a key landing in one next to it) and, on the full keyboard, the
`--noise` slips (`slips`). 2026-11-15, english.txt, s0.2: full keyboard clean 87 → 71 words wrong
(26 put right, 10 newly wrong, as `rammy` → `army`), slips fixed 73.8% → 75.8%, a slip a word
80.2% → 82.7% (first three 93.4% → 96.2%); a looser hand (s0.3): clean 87 → 74 wrong, but slips fixed
73.8% → 73.4% and a slip a word 80.5% → 79.3%. Nine keys, s0.2: clean the same words, a slip a word 0% → 72.9%.
Each char a screen key types there is sent as `EngineEvent.TYPED` (`Keyboard` passes it on, then
`Session.typed`: the session's edge, and its known text if it knows the text before it). The
screen's Backspace there goes the same way as `Session.ERASED`, as does the session's own
Backspace with nothing typed: the last code point of what is known taken off, of the edge where
nothing is known; a CR taken or left last has it forget, a "\r\n" being taken differently by
editors (a key event both, an opted-in editor the "\n"). An opted-in editor has one code point
deleted directly (a surrogate pair as one; an unpaired surrogate goes as a key event, which
removes it); any other editor gets a key event, and what it takes is the editor's to decide (an
emoji sequence or a flag whole, perhaps). So where the code point taken or the char left may
belong to such a cluster (a combining mark, a ZWJ, a variation selector, a keycap, or any char
outside the BMP: an emoji, a skin tone, a regional indicator, a tag), all that is known is
forgotten rather than guessed; a glide right after may then add no space. So "abc",
Backspace, a glide gives "ab hello ". The edge keeps the last 128 chars before its trailing spaces
for Backspaces with nothing known: where the session forgot the text (a Reset: an Enter, an arrow,
a hardware key, the field left) and no Context was read since, even in a field learned from
(measured on redroid in the test page's 不要提示 field: a 1-char edge gave "abhello "). A
Backspace over a selection is one `ERASED` too, so the service reads the context then
(`handleBackspaceKey`; the cursor report, predicted, tells none). None from a password field, nor from a hardware key, which comes this way in fields that suggest too:
those, and keys no char, go as an Enter. The Glide char goes in with no Enter before it, and the
one key right after it, if Backspace or a char other than an ASCII letter, is the session's as
where it suggests (the word taken back, the space moved); the words that would follow are put away
by a `TYPED` of 0, so `Keyboard` knows the panel empty. Learning there is as anywhere: glided words
are counted outside password and sensitive fields (they are the user's words), while typed ones
never reach the session as words.

A Chinese session is sent `TYPED` too, for a space, digit or mark of the screen keyboard's that it passed on, once what the
app types for it is known (a mark, its full-width form; of a pair only the first half): `Session::rank_after` ranks what
follows after the text with it, where the key alone drops the text. Nothing is learned with it but what the session would
learn untold, and a context told next is read anew, as the app may have changed or refused it. Enter is not sent, nor a
hardware key (the app's cursor report tells of it), nor anything from a PasswordOrSensitive field.

Full pinyin glides too (`engine/glide/PinyinGlide`): the dictionary's syllable trie is walked as
English's key trie, each reading with a word scored by its likeliest word (the unigram, or its
characters one after another where likelier, as the decoder's best path takes 你好) less the path's
cost; one word a glide (chained, the readings ran to thousands). The user's own words glide
too: their trie (`UserWords`) is walked alongside the dictionary's, a reading in both one reading. Each pinyin glides its own keys
(`PinyinGlide.Spelling`): full pinyin the letters, 双拼 its scheme's two a syllable (微软's
-ing is on `;`, which a glide path cannot carry: `GlidePath` takes only a..z, so those syllables
cannot glide, though the unsplit letter keyboard has a `;` key for them), the nine keys
the letters too, on their digits' keys (`GlideLayout::same_key`: letters on one key follow without
the path moving). A table glides its codes (`engine/glide/TableGlide`): its entries walked in code
order as a trie, a code scored by its likeliest entry under the word model; with 拼 on, full pinyin. `GlideSession` wraps
each of their sessions (`InputMethodCatalog.glides`: all but handwriting, English its own): `Action.Glide`
types the best reading's keys (the nine keys' as `Action.Letter`, so 426 is not read as gan), after
`between` where something is typed already (pinyin's `'`, so glides chain into a sentence; a
table's first candidate picked), and a glide that starts the input puts the next two readings'
words after the first candidate, a pick of one typing its reading and picking it there, so it is
learned and followed as any word. `youmo-eval pinyin-glide` measures it per dictionary word of a
pinyin set (`--shuangpin`, `--keys nine`, `--table`): on pinyin-chat (each sample cut into the syllables of the words it is, 可能 not as ken eng; readings compared with their separators, xi'an ≠ xian) full pinyin 85.4% first,
96.5% in the first three, 0.4 ms; 双拼 (自然码) 82.4% / 94.2%; the nine keys 54.2% / 77.0% (a key three or four letters, the path reads far more; the weights moved it under a point); 五笔 70.3% / 90.0%,
仓颉 94.6% / 99.3% (the characters it has). These times are with no user model: with one, a glide works out again only the words the user has counts of, at the nodes (pinyin) or entries (a table) it reaches, the rest kept till a word gets its first count, is forgotten or blocked; unmeasured. A table entry with no count of its own keeps its score meanwhile, though a counted word is in its likeliest split (你们 as 你 + 们). The setting is off by default: a sloppy fast tap may glide.

Writing on the keys (the toolbar's 手写, designs 060-kbd-handwriting and 061-handwriting-toolbar; 0.6.0's
handwriting input method and 键盘手写 merged into it): `InkOver` (`engine/handwriting`) wraps,
outermost, the session of each input method that `InputMethodCatalog.writesOnKeys` (all but English;
over a `GlideSession` and a `StrokeFilter` where those are, which `Engines.glide` unwraps). An
`Action.Ink` goes to a `HandwritingSession` of its own, made at the first (`SessionFactory.handwritingSession`,
`Kinds.HANDWRITING`, no input method of the list); while that shows anything (what is written, its 联想) every
action is its, but a letter, which puts its best sentence in and is typed into the wrapped session in the
same snapshot; what it put in is told the wrapped session as an `Action.Context`, and a new sentence written
after the wrapped session put text in is told the text before anew. An Ink while the wrapped session has
input typed (from before 手写 was on, a hardware key, a swipe's command) first puts that in as space would,
its first candidate (a pinyin's a word at a time, more than its longest typed as it is), and is written
then, in one snapshot. One while it offers 联想 starts writing and drops the offer. A Backspace the app does
and a key passed on reach both, whichever took them, and the text before that `InkOver` keeps for them: a
sentence put in and deleted at once is taken back (U-03), and nothing is read or filed after what is gone or
before a mark. A reset (the field left, the keyboard hidden or made anew) puts the written sentence in as it
shows (DECISIONS A2). The last action the handwriting's (`lastInk`), what is read again is its though it
shows nothing (its 联想 turned off, then taken back). `Engines.ink`/`inkSent` take the input method (its
shown session, a pair's keyed one), and `inkEnded` and the pieces ended over a drop of the sessions count
every handwriting session made. Which touch is a stroke is the app's: with 手写 on (`HandwritingMode.writes`),
every touch on the letter area (`BaseKeyboard`), none elsewhere; no threshold, no taking a tap back.

## Handwriting

One character at a time: two recognizers, trained outside this repository on synthetic ink only
(fonts, Make Me a Hanzi's and AnimCJK's strokes; CASIA to evaluate and to pick the checkpoint, never to train) and shipped in the release
`handwriting-models-*` (`HandwritingDataPlugin`, its `manifest.txt`), read the character by its
image (9 × 64 × 64 planes) and by its pen path, weighed 0.7 to 0.3 with 0.2 × its log frequency.
Their dense and recurrent weights are int8 (the convolutions float): 121 MB → 43 MB, the
same on CASIA to a hundredth of a point (`handwriting-models-20261015` against `-20261014b`); since
`-20261214` (8,497 classes, the 通用规范汉字表's 8,105 among them) 28.6 + 16.8 MB in the text pack. They
are mapped from their resource-pack file where they lie (`OrtModel`: the model's bytes used
directly, prepacking off), so their weights are clean file pages, not the heap: on redroid after
writing, the app's private memory is the same with either, its mapped APK 173 → 96 MB.
The features (`handwriting/features.rs`) are held to the training code by golden data
(`parity/handwriting/ink-golden.json.gz`, the training sources' `gen_golden.py`; `core/tests/ink_features.rs`); the
app runs the core's recognizer through engine-binding's `InkRecognizer`, its two models (`InkNet`) its own. Lines and characters written over each other are not read: their
recognizers (CTC, in the first release, `handwriting-models-20261014`) read real handwriting far
worse (CASIA, characters wrong: a line 44%, an overlay 32%, against 9% for characters one at a time
read as a sentence).

`HandwritingSession` reads the characters written as a sentence, as pinyin reads syllables: each
one written joins those before it, uncommitted, and `HandwritingDecoder` finds the likeliest words
through their readings, by the pinyin dictionary's syllable trie (each reading followed by its
characters' syllables, `Predictor.charReadingsOf`) and the user's new words, scored by the pinyin
session's scorer (the model, the user's counts, the layer prior) plus `INK_WEIGHT` × the
recognizer's log-probabilities; after the words before the cursor. The best sentence is the
preedit; the candidates are the last character's readings, each as the best sentence ending with
it has it, and a pick commits that sentence. Measured with `youmo-eval handwriting` (rows from the
training sources' `lmdata.py`: CASIA's test lines, each character that writer's isolated sample;
the weight set on synthetic ink made as hard as real, `HARD=2.2`, where 1.0 was best, and 12
readings of a position for words): on 67,599 characters of the 51 CASIA writers never used to pick a
checkpoint (`HELD=1`), 74.7% first right by the ink alone, 91.4% once the sentence is written,
85.1% as each character is, the last in the first ten 95.7% (the first release: 72.5%, 89.2%,
82.5%, 94.3%). The words from each position are kept while its readings and the
next seven are the same (`HandwritingDecoder.arcs`), and the beams of the unchanged prefix with their
scores (`HandwritingDecoder.keep`), so a stroke costs the last characters' words, not the whole
sentence's; what is learned while a sentence is written counts from the next one. The 性能档位 is pinyin's: the decoder's best sentences (`Decoding.best`,
five, whatever they end with) weighed again by the small sentence model as each stroke is read
(medium; high is the same, by the user's decision), after the text before
(128 chars, none where nothing is learned); on 11,197 held-out CASIA characters, final 90.5% → 90.8%,
as written 83.9% → 84.5% (low, medium; `youmo-eval handwriting --tier medium --models <dir>`,
at pinyin's `Reranker.WEIGHT`, 0.4; 0.8 gave half a point more as
written, not worth a weight of its own). Once a sentence is put in, what may
follow is offered as pinyin offers it (`Predictor`, the prediction setting), a word picked learned.
Every sentence put in, the first too, is recorded as one commit (`KeyedRows`, U-29): each
character a PICK row under handwriting's code (`hw`) whose keys are the first three readings of its
ink sorted by code point (`KeyedRows.handwriting`), no word before it, the last one corrected where
the first shown was another and the ones before it as read; and the sentence's words, at the
readings the decoder gives them (the dictionary's likeliest, as 添加词 fills one in), a WHOLE row after
the word before, for 联想, of no origin where the sentence is no word of the model's nor the user's.
Counted by their text alone (`LearnState.heard`), never for pinyin's order (D28, `HabitCounts`); a
sentence of 2–4 Han characters that is no word, put in twice, forms the user's word at that reading
(U-06), typed in pinyin as any of theirs. The candidates for the character last
written are ranked by those rows under its code as pinyin's with no 前文 and no pin (U-29,
`HabitRanker`): used ones before those not, by uses; one picked over the first twice running,
first; `Session.why` says so. A long press on a candidate acts on the
character it shows (U-29, U-82): `FORGET` where something is learned of it (`Habits.knows`),
forgotten everywhere; `BLOCK`, into the block list at the reading `HandwritingDecoder.alone` gives
it, which hides it in every reading (the decoder's last search forgotten, `forgetSearch`); never
`PIN` (C18). What is written is read again after either. Its readings, for 联想, are the
decoder's (`Sentence.words` of `Decoding.endings`/`top`: a word or a character alone at the
reading the user has it at, whichever reading the search finds first; else a
word at the dictionary reading of highest weight found, a character at its likeliest,
`HandwritingDecoder.alone`): the user chose it over the ink's best. A dictionary word has one entry in
the user model, so of its dictionary readings the user's is the last typed; a reading of the user's
the dictionary lacks wins over the dictionary's, and of it and a dictionary reading typed too, the more
typed. The user has a reading while it is
their choice, owned or added by hand (`UserModel.chosen`, `UserModel.reading`; a dictionary word
typed at its own reading is no longer one); one only imported
has none till picked (its reading the dictionary lacks weighs -inf), and a word forgotten falls back to the dictionary's
everywhere, here, in handwriting's and pinyin's 联想 and in the tables (`Predictor.reading`), so it is not learned
back at the reading forgotten. The first is not, however put in: the
readings are often wrong, and a misread word not noticed, learned, would come back.
The sentence is shown in the field and kept there as the keyboard goes (`KeyRouter.composesText`), as English's word is; pinyin's and a table's codes show above the candidates.
The pad (`InkPad`: ime-core's `input/handwriting` on Android, `board/src/handwriting.rs` on HarmonyOS, the same rules
written twice, so a change goes in both; iPhone has no handwriting) decides when to read (each stroke ended), when a piece is done (the pen up
`InkPad.finishMillis`, the app's `handwritingPause` setting, `FINISH_MILLIS` its default: its ink
wiped, its reading kept), and that backspace takes back a
stroke. The reading goes to the session with a key: the app sends `Keyboard.INK` carrying it
(`KeyEvent.payload`, S13), which the keyboard turns into `Action.Ink`, so the two cannot come
apart (once the app had to offer it to `Engines` just before the key, an order nothing checked).
`Engines.ink` makes the session first, for a reading never to be typed as the key's character
where handwriting cannot load; with handwriting not the input method (a piece finished as the pad
leaves), it holds the reading for its next Ink (`HandwritingSession.hold`), no key sent. A key sent
that never reached the session (a temp mode, quick input or Unicode over handwriting, filters every
key; the field lost focus) is held the same, by `Engines.inkSent` after the key
(`HandwritingSession.took`): its piece is shown with the next stroke, not lost with its ink left on the pad.

Pieces are numbered, later higher, and every reading carries its piece: what a reading does is
decided in the session, on the host thread, in order with the keys. A reading of a piece written
reads it again (none takes it out); a later piece's adds a character, unless read as nothing (a
first dot); one of a piece already ended (committed, taken back, the cursor moved) or taken out
comes too late. The session's `ended` goes back to the pad, which wipes the piece it is writing once it is
among them. One rule instead of the pad guessing: a slow first read (the models opened), a key
pressed while a stroke is read, and a reading of nothing all come out right.

## Data files and compatibility

Every compiled file is a `DataFile` (`emoji.data` and `chaizi.data` aside: plain UTF-8 text): `"FCITXIME"`, container version, kind, kind version, then
numbered sections with CRC32s, little-endian and 8-byte aligned so it can be read memory-mapped in
place. Rules that keep old files and old users working:

- **`Syllables` is append-only.** Compiled dictionaries store syllable ids; reordering or removing
  one re-spells every word of every existing file. Files record the count and a checksum of the
  syllables they were built with; `matches` accepts a file built before later ones were appended.
- **Bump the kind's `VERSION`** (`PinyinData.VERSION`, `EnglishData.VERSION`, …) when its layout
  changes, and make the reader refuse what it cannot read (`DataFile.open` checks it)
  rather than misread it. A data file the app cannot load shows `engine_unloadable` to the user.
- **The user's logs outlive the data.** The learning record writes words as text and spelt syllables, never
  ids; a record whose syllables this build does not know is skipped. `RecordFormat` records are
  length-prefixed and CRC'd: a record cut short by a kill ends the replay, what came before stands.
  Add a new record type rather than changing an old one; an old build must skip what it does not
  know.
- **The learning record, `learn.log` (`core/src/learn/`).** FXLR
  version 1 for good: a change is a new record type or fields appended to a type's end. Type ids are
  never reused; the constants at the top of `learn/records.rs` are the allocation: events 1–20 (`RUN_TYPED` 19,
  `FIRSTS_MOVED` 20) and 28 (`EN_CORRECT`), 21–27 and 29–31 free (next: 21); snapshot rows 32–53 (`RUN_ROW` 51,
  `FIRSTS_MOVED_ROW` 52, `BURIED_ROW` 53: a word of the user's deleted, not learned back from a run), 65 (`TABLE_BLOCK_ROW`) and 80
  (`DATE_ROW`), 70–79 the backup file's (73 `ORIGIN` the one a log may also hold, 74 its END, 75–79 kept for the file: a backup drops every other row of 70–79 on write and read), never a log's; free rows 54–64, 66–69, 81 on (next: 54).
  `DEMOTE_ROW` alone of the snapshot rows names its kind in full, not by a `KIND` id: an older build keeps
  it as an `Unknown` written after the snapshot's own rows and KIND ids, which a fold may renumber. One reducer,
  `LearnState.apply`, serves the start's replay, the fold and the live commit, so what a start reads
  is what was learned live. A record this build cannot read is kept as it is (`Unknown`,
  `LearnState.kept`) and written back after a fold's snapshot; one whose apply throws is reported and
  left out (keeping it would apply what it half did again at each fold); a fold keeps the snapshot's
  KIND ids (`Reader.kinds`). `RecordStore` folds it in the background from the file's own bytes
  (`LearnLog.fold`): what is older than the cut becomes a snapshot, the rest stays as written. An
  opening counts the bytes up to the snapshot's CUT as compacted already, and all of them when no tail
  record is older than the cut (`LearnLog.Split`, the fold's own rule), so a log long past 1 MB (100 000
  imported words: 4 MB) is folded only when there is something new to fold. Rust's fold decodes the log
  twice, a record at a time, and its `ImportedWords` clones share the words (state and user model).
  A batch taken back on iOS also leaves the file at once (Rust's `LearnLog::purge_import`, run by the app:
  no 撤销 there, and the keyboard would hold the dropped words till a fold); Android keeps it for 撤销.
  Till 0.4 an older build's logs (`pinyin.user`, a table's `<im>.user`, `english.user`, libime's
  `user.dict` and `user.history`) were converted into it once; this build reads none of them (an
  install of 0.4 or before upgrades to 0.6.2 first), and the clears delete them, a
  table's log and its `<im>.user.told` with a clear of everything or once read into the record
  (`learn.table-logs-read`; `LearningControl.retired`). The tables' saved
  phrases are the record's `TableWordRow`s, offered in the order saved (`SavedPhrases`). A
  fault of the record's own turns learning off for the run (`LogHabits`, `CommitRecorder.safely`)
  and never loses the commit. The traditional text before the cursor is read simplified by
  OpenCC's tables (`assets/learn/`, `Simplifier`): text with a character simplified text never has
  is traditional, and only there are those simplified text has too changed (乾淨 to 干净, 由於 to
  由于; 乾坤, 哪吒 as they are).
- **The user's controls over learning (`learn/control/`).**
  One entry, `Engines.learning(im, op)` (`HostApi.learning` in the app), for every `LearningOp`:
  a long press's menu and acts, the undo chip, U-93's switch (`Engines.useHabits`: sessions made
  as installed but for the blocks and the turned-on base dictionaries, a setting, not a habit:
  pinyin's `freshUser` keeps them, and tables offer their blocks plus those dictionaries' words,
  `TableRegistry.dictionariesOnly`, never own, added or learned words; review F3412; a flip over what is typed or predicted waits
  (`habits_due`): what is typed goes on in the old session and is not learned, predictions give way to the next key;
  the sessions remade are told the field's text again at their first event (`owed`, `pay`, `KeyboardPair.owe`)), U-88 清掉最近 and U-86 清空学到的, the lexicon page's lists.
  A candidate's act goes as its long press always did, as the host's event, so the addon shows the
  list it leaves; what changes the list otherwise has the app send `Keyboard.AGAIN`, a private-use
  key the session answers by reading its input anew (`Session.reread`). `LearningControl` keeps
  the last act's records (`LearnLog.appended`) to take it back: by writing the opposite where
  there is one (a pin, a prediction turned off), else by `LearnLog.rewrite` without them; never
  once the log was rewritten since (`LearnLog.rewrites`). The clears are rewrites too
  (`LogRewrites`): U-88 drops the tail's commits from its cut on (never before the snapshot's cut
  or the last restore, unless that is still to come: the clock was ahead then) and writes 0.7.3's forgets as ones that say
  whether they bury, as the commit that made the word may be among those dropped, U-86 writes a new snapshot of what stays, HEAD kept so typing days and
  seqs go on; both delete the record's copies kept aside and U-86 and U-88 今天 the older builds' files (renamed `.cleared` first, so a clear killed midway finishes at the next open: `resumeDrop`). `RecordStore.rewrite` finishes a fold being written first and never writes a header
  alone. A word's last-used calendar day is `LearnState.dates` (`DATE` row 80: typing day to
  local day). Every field learns alike, a search, URL, e-mail or number field too (what is learned of
  numbers and addresses is the text's rule, `LastWord`, `Phrases`, English's `inAddress`, wherever typed).
  `COMMIT` and `EN_COMMIT` keep their flags byte, written 0: builds before 0.7.0 set 1 in an address or
  number field and 2 in a search field and counted no pair, phrase nor 联想 pick of those; now they are
  read and ignored, so such a commit in the tail counts like any at the next open (no format change, an
  older build reading a new record finds 0). Accepted edge: an older build's snapshot folded such a commit
  uncounted while its `UNDO` is still in the tail; replaying the undo takes its pairs and phrase off once
  more, at most 1 per key, floored at 0 and the entry removed
 . A clear that
  fails on disk says so (`LearningResult.Failed`; 全部清空 too where a word list stays there, which the next one writes)
  and still saves a backup if they are on. An undo
  (`LearningOps.undo`) whose rewrite of the record failed answers `Failed` too, saving no backup: the act on disk, the
  rewrite that drops it threw (the record took no rewrite, or the disk filled in it). An act's records are appended at once, all or none
  (`LearnLog.write_all`). An act the disk has not taken waits with all else it has not (rust-engine.md, `learn.log` off
  the keys), and its undo takes it from there, nothing else lost: `Done`, no disk needed. `Failed` too where more was
  learned than waits for the disk. `Unavailable` when the act can no longer be undone (its token stale), and for a
  forget on a record that did not open this run (`LearnLog.rewrite` writes nothing there), the word still deleted. `LearningOp.Saving` answers
  `LearningResult.Saving(saving, rewrites)`: `rewrites` false only while the record takes no rewrite till the process
  starts anew (a file there that did not open this run, `LearnLog.takesRewrites`), true when storage is full or the file
  could not be opened again after a write failed (each write tries anew), where the app tells to try again, not to restart.
  The tables (stream C) learn into the record too: a candidate's block is per code (`TableBlock`,
  listed as `Listed.TABLE_BLOCKS`), kept by U-88/U-86 but 全部清空, which also forgets the words
  remembered (the `TABLE_WORD` rows; U-88 drops those remembered from its cut on, `LogRewrites.clearSince`); 清空学到的 clears the orders learned under the tables' codes as any other. Tables and
  handwriting key their 联想 by `Predictions.why` (the predictor's `after`), as pinyin, and reread.
  Pinyin's 联想 goes on from the user's own word the record has last where the decoder made it of
  several (你好 of 你 好: `PinyinSession.ownWord`), so what was put in after it, keyed by its text,
  is offered and turned off there.
- **Learning backups (`learn/backup/`).** `Backups` keeps them,
  `BackupControl` makes, restores and takes a restore back (退回恢复前), `BackupMerge` merges one
  into the phone's record. An FXLB file is a head (70), the record as a snapshot, then the lists
  (71, 72), then always and once, last, an END (74) holding the file's length in bytes, itself
  included; a file without it, or whose END is not last or names another length (cut at a record's
  boundary, a record lost or added, a draft build's file), is refused. 73 is the record's (below);
  75 and 76 (0.5.0) the app's address bar's book (`AddressData`: its suffix counts, its remembered
  addresses, a string each, opaque here), before the END, which v0.4.0 skips; one without them
  (v0.4.0's) restores none and leaves the app's as they are (`Backup.addresses` null). 77 (0.6.3) an
  added word voice always puts in (`VOICE_ALWAYS`, its text), after the lists: 0.6.2 and before skip it
  and restore the words unmarked, a backup without it marks none; a restore marks them beside the
  phone's, 退回恢复前 puts the copy's back as they were. The version stays 1, as a bumped one an older
  build refuses whole. 78–79 a later build's of the file and dropped on read and never written (a kept row of 70–79 but
  73 is left out of `bytes`), any other type the record's and kept as it is (review-int-records M1).
  `ORIGIN` (73) rows say by how many typing days an install's backups were moved, so the same one
  restored again lands where it did; every install that opens the record writes one of offset 0
  (`BackupControl.claim`), so a record carried to another phone (D2D, a settings zip) restores the
  backups made where it was on its own days (S5). A backup's import batches new to the phone get
  ids past the live record's last, undone ones included (S3). The lists, `EnWordRow` flags, a
  table's blocks and 不再联想 merge as a union: an older backup brings back a flag removed since
  (U-100's 合在一起). U-86 (not 全部清空) keeps the ORIGIN rows, as it keeps the table rows they moved; a pin of a text blocked after the merge is dropped from either side, and a word on both of a backup's lists comes back blocked (C9). Automatic backups are kept two newest by typing day, are timed no earlier than the last commit's minute. Rows kept unread are written with the ids of `KIND`s of the build that wrote
  them: a later build must not put kind ids in rows it expects a backup to carry. `TABLE_WORD` rows
  are the phrases an older build saved in a table, as 0.4 converted them: merged, backed up and kept by
  清空, served by `SavedPhrases` (those the table lacks, oldest first); forgetting one writes it removed
  (`LearnLog.dropTableWords`).
- **`merged.ymd`, version 2** (`DictionaryFile`, `DictionaryCompiler`).
  Trie words come in the nodes' breadth-first order, so a node's words are the run between two
  entries of `WORD_START` (nodes + 1); a trie word's syllables are its node's path, read walking up
  (`syllables`, `length`: for a chosen or learned word, never per arc), and only the words kept
  apart for the base (from `trieWords` up) store theirs (`SYL_START`/`SYLLABLES`). Scores are u16
  codes into `SCORE_BOOK`, the file's distinct scores when there are at most 65,536 (exact; frost
  has 9,014; meta `scores` = `book`), else linear over [floor, 0] with the best exactly 0f (`linear`,
  the book holding the floor); −0f is written 0f. The text index is `TEXT_PLACES` (places sorted by
  their text's slot, `BitPacked`) and `TEXT_BUCKETS` (each slot's start, `EliasFano`): `find` walks the
  trie by syllables, then a bucket for places past `trieWords`. `TEXT_START`, `FIRST_CHILD`,
  `NODE_SYLLABLE`, `WORD_START` are `BitPacked` at per-file widths. frost: 105.6 MiB (v1) to 49.4.
  `checkStructure` holds the BFS invariant (`firstChild[i] > i`); a walk up stops below the root as
  well, so a damaged file read before its check (`verify = false`) gives a short reading, never a
  walk that does not end. A text's learned reading (`UserModel.mergedEntryOf`) is its best-scored
  trie place; on a tie the lowest place wins: the shortest reading, then the lowest syllable ids
  (v1 took the highest; neither is wrong, words of an unweighted source all tie). A v1 file is refused
  (`format version 1, this build reads 2`), deleted and compiled again; a table's `.ymc`
  (`CodedIndex`) is keyed by the file's stamp and is rebuilt with it. Per-key cost is gated by
  `youmo-eval pinyin --merged <source.txt> [--stale]` ([testing](testing.md)).
- **Untrusted input.** Imported dictionaries, safetensors headers, libime files and zstd frames come
  from outside: every size is checked before allocating, nesting is bounded (`Json.MAX_DEPTH`),
  and a failure says what did not fit. Keep it so.

## Performance

A key must decode in a few milliseconds on a phone. Nearly all the time is the scorer and, at
`MEDIUM`+, the 4M model; `HIGH`'s 25M model runs at the keys the gate sends it, within the key. Measure with `youmo-eval`
(it reports latency per key, p50/p95/p99) before and after anything on the decode path, and keep allocations off
it: `Counts` and `WordIndex` are flat arrays because a map of small entries showed up.

生僻字屏蔽 costs a key one bitmap lookup per arc (`HeldWords.has(id)`); the bitmap is built by a walk
of every dictionary word's characters at the first need after the data or the choice changed
(`UserLexicon.held`): 13–22 ms on the Mac's JVM (2026-11-14), not again while
neither changed. The page's copy of the grid (`Engines.rareGrid`, one `runOnReady`) took 10–13 ms there,
sorting off the fcitx thread another 10–13 ms. Which 扩展 B characters something types (DECISIONS N2)
is the pack's part, walked once an `Engines` (every dictionary word, every table, the parts: the pack's
data does not change under it), and the user's words' (their merged dictionaries, those added or
imported, those learned), walked again as the grid is made again: `LexiconFacade` keeps the grid till
the user model or its `listings`/`changes` move, the key the tables keep theirs by. A merged
dictionary, a million words for a big one, is walked once a file (`DictionaryFile`, which comes new
only with a new model), not at each grid made again as the user learns: a million words took 28–45 ms
on the Mac's JVM (2026-11-14, a made-up dictionary of two to four characters a word). The first making
on a cold process, a debug build on the Mac's API 36 emulator (2026-11-14, five runs): 0.8–1.5 s on the
fcitx thread, of which the user model 0.39–0.70 s (made then rather than at the first key, which would
make it anyway), the pack's walk 0.31–0.55 s, the copy 0.11–0.23 s; the user's words 1 ms (none merged). Left there
on purpose: only the settings rows of 生僻字屏蔽 ask, once per engine for the pack's part, while no
keyboard is up but for a field tapped in that second; moving the walk off the thread would need a
second call from the page (the pack's part made on another thread, then the grid), for a cost paid
once.

双拼 with 简拼 in the middle, a key's round trip through `EngineEvalRunner` (lib/ime-eval/run-on-device.sh,
`engine-shuangpin`, 小鹤) on the API 36 emulator of the Mac mini, 2026-11-14: 10 inputs each of 20, 40
and 60 keys, in whole syllables and as a first syllable then initials, keys 41–60. Before the words
were kept from key to key (`SyllableGraph.sameUntil`), p50/p95 17.7/25.8 ms whole and 21.7/29.8 ms
initials, growing with the input; after, 5.5/8.0 and 7.6/9.8, as without 简拼 in the middle
(the decoder before it, 7689e738f, 6.7–7.5/11.9–15.3 and 9.1–10.3/15.9–18.4 over two runs). On the host JVM
(`youmo-eval pinyin --scheme xiaohe`) keys 41–60 went 2.0/2.5 → 0.6/0.8 ms whole, 2.5/3.1 → 0.6/0.9
initials; all candidates the same.

That emulator could not show what 简拼 in the middle costs: it runs on the Mac's cores, where the extra
work of a key was about 0.6 ms of a 5–7 ms round trip, less than two runs of one build differ by. On the
OnePlus 6T (the same runner and inputs, each build installed in turn, three rounds alternated, 2026-11-14)
keys 41–60 took, p50/p95, 9.8/16.7 ms whole and 14.8/24.4 ms initials before 简拼 in the middle
(3cbb9726b), 20.4/25.9 and 27.7/35.6 with it (191bc1ddf): every position a score of readings more, and the
last positions collecting all of theirs again each key. With `collectOn`, the walk along a node's children,
the beam comparing before it looks for a state's double, and the first words kept while no arc from the
start changed and none reads to the end, 14.1/20.1 and 20.3/28.0 (keys 1–20:
7.7 → 15.3 → 12.0 ms whole), all candidates the same on the 双拼 sets; on the host JVM, through
`PinyinSession`, a key 0.70 → 0.41 ms whole and 0.91 → 0.54 initials, 0.07 and 0.15 with no key read
alone. What was left was the reading itself: a 小鹤 key in whole syllables scored 6,400 words on 13,500 arcs
where it scored 2,900 on 540, nearly all of them dropped by the model's score, which nothing cheaper
bounds. So a key alone now reads only the words the user typed or chose (step 1 above): with the 3000 likeliest words typed a key in whole syllables scores 3,600 words on 2,300 arcs in 92 steps (6,800 on 3,700 in 148 by initials), with nothing typed 2,900 on 1,600 in 57, the words from the positions between a syllable's two keys, which nothing then reaches
(`youmo-eval key-work` prints them and holds them a quarter above); with each key tapped in a place and read as its neighbour too, 3,800 on 2,500 in 97 (7,000 on 4,000 in 157 by initials), the case a phone is timed on. A slow phone is measured on the
phone, and by counts where a time would not hold still.

Keys tapped off-centre on the 6T (`EngineEvalRunner` with `-e evalNine true` for the digits, each key's
`Touch` of `youmo-eval --touch …:s0.2:clean --touched`, 30 samples of 60 keys, learned data on, 2026-11-14/15;
a Chrome process took 75% of a core throughout, so rounds of one build differ by 2 ms): keys 41–60, the median
of the rounds' p50 and p95, the feature against its base (946a4ab04): 全拼 +0.9/+1.3 ms, 小鹤 whole −0.3,
initials −0.1, 九键 at floor −4 +2.7/+3.1 (19.7 → 22.4), at −3 +1.4/−0.9 (5 rounds against 5). The nine keys'
cost was not the decoder: a touch gives nearly every graph a slip, so `HabitOrder.ranksHere` walked the
code read whole once a candidate, a key (`readsAlong`), and `words` read each candidate's words again
(host, through `PinyinSession`: `reading` 63k → 212k calls, 1.5M → 3.4M steps). Each word at its place is
now read once an order (`Readings`), and walked on the code read whole only where its reading goes over an
edge read otherwise (then `Reading.otherwise`; since 061-sp-abbrev a slip, `Reading.slips`): 107k calls, 1.7M steps
with touches. A word over keys no slip reads (`SyllableGraph.readsSlipWithin`), from a place reached along the code
read whole, is not read at all: the decoder read it there, as every candidate takes its slot unread where no slip is. On the
nine keys' 60-key samples that leaves a word in ten read (host: 35.6k of 39.7k words skipped), and on the
emulator the nine keys went from +0.49 to +0.17 ms over 946a4ab04 at keys 41–60, the candidates the same at
every key (061-nine-perf-impl-report).

061-sp-abbrev reads a key alone on the 18 and 14 keys and the nine keys too (only words typed or chosen,
step 1 above). Host JVM, the 86 long 小鹤 inputs with taps placed (`--touch <keyboard>:s0.2:clean`), learning on
(3000 words typed), one thread, no Gradle worker running, keys 41–60, p50/p95 in ms, abbreviations off against on:
full keyboard 0.88/1.22 → 0.95/1.32 (a key alone was read there before: 0.96/1.26 then), 18 keys 0.93/1.30 →
1.05/1.41 (+13%), 14 keys 0.98/1.50 → 1.15/1.63 (+17%), nine keys 1.15/2.05 → 1.59/2.41 (+38%), the first
candidates and pages the same as the design's prototype at every key. The cost is the decoder (nine keys
0.39 → 0.63 ms a key) and the code line (0.02 → 0.14), not `HabitOrder` (0.02). The budget was +15% for the
grouped keyboards; the nine and 14 keys' figures were accepted by the user 2026-11-17, optimisation later.
`youmo-eval key-work` holds the grouped keyboards' arcs and steps a quarter above what they read with 3000 words
typed; the 6T is timed against its base (p50, 小鹤, w3000: 18 keys 13.6 ms,
14 keys 16.0, nine keys 21.3). w3000 is the design's draw of 3000 words by frequency (not in the tree); a history
from the tree is `youmo-eval history <pinyin.data> 3000 <words.txt>`, the likeliest 3000, typed on a device with
`EVAL=<youmo-eval> DATA=<pinyin.data> HISTORY=<words.txt> lib/ime-eval/run-on-device.sh` (specs/testing.md).
Of that cost the code line's was its readings: each key read every word of the sentence again, a walk over a key
alone trying a score of syllables down the dictionary. Now `PinyinSession`'s `Shows` keeps a dictionary word's
reading from key to key while the graph before the word's end is the same (`SyllableGraph.sameUntil`), and a
reading walks children where they are few and makes its shown text only once found; in the search the kept
beams keep their scorer contexts. A key on the nine keys (小鹤, w3000, taps placed): 15.4 → 6.9 readings,
5,400 → 530 child lookups, 88 → 16 contexts looked up; arcs, steps and words scored as before, and every
candidate and code line the same (`youmo-eval pinyin` on the chat set and the gate's long inputs). On the emulator
(`EngineEvalRunner`, the three 6T sets, three rounds alternated after a warm-up) keys 41–60, p50, by the median
of the rounds' changes: nine keys −12%, 14 keys −4%, 18 keys −3%; the 6T is to be timed.
