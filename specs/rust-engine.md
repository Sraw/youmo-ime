# The engine in Rust

The input engine (`lib/ime-core`'s `engine/`) is being ported to Rust, so that one engine serves every
platform the keyboard goes to: Android now, then iOS, HarmonyOS, fcitx5 on Linux, Windows and macOS. This
page says what moves and what stays, where the boundary is, the order of the work, and how the port is
held to the Kotlin engine. The port lives in [`lib/engine-rs`](../lib/engine-rs). Every build runs it and only it
(*The one engine*, below); the Kotlin engine stays in the tests alone, the reference the port is held to.

## What moves, what stays

What moves is what decides text: the same on every platform, heavy on the CPU, and today 43k lines of
Kotlin that only a JVM can run.

| Part (`engine/…`) | Lines | Goes to Rust | Note |
|---|---|---|---|
| `data` | 2.6k | yes | the container and every `*.data` reader, mmapped in place |
| `pinyin`, `lattice`, `reading` | 6.2k | yes | segmenters, the lattice and beam search, readings |
| `user`, `learn`, `store` | 12.1k | yes | user words, learning, `learn.log`: the same file formats, so a phone keeps what it learned |
| `session`, `runtime` | 9.6k | yes | sessions and `Engines`: the boundary moves to their door ([below](#the-boundary)) |
| `table`, `english`, `stroke`, `phrase`, `glide` | 9.6k | yes | the other input methods |
| `handwriting` | 1.4k | the decoder | the recognizer stays where it runs (onnxruntime); its scores come in as input |
| `rerank` | 1.4k | yes | with `MatrixKernel` (youmo-matrix's C++ today) as Rust SIMD |
| `platform` | 0.3k | replaced | files, clock, threads become Rust's own; paths are handed in at start |

What stays on each platform:

- **The UI and the input method service**: `app` on Android; each platform its own (an iOS keyboard
  extension, an ArkTS input method, an fcitx5 addon, a TSF text service).
- **`host/`**, the fcitx host ported to Kotlin: Android's key pipeline. Desktop fcitx5 has its own; the
  others need little of it. Whether it moves is decided once the engine has.
- **`input/`** (keyboard decisions: gestures, key policy) and **`lib/keyboard-scene`** (drawing): touch
  keyboards only, already Kotlin Multiplatform. Kotlin/Native for iOS is the default; Rust only if it
  turns out cheaper.
- **Recognizers**: sherpa-onnx, Fun-ASR, onnxruntime handwriting stay native libraries the platform
  loads; their results reach the engine as a payload, as `EngineHost` takes them today.
- **The rest of `input/voice`**: what `Engines` reaches of it moved first (`VoiceEdits`, `VoiceHomophones`' table,
  candidates, pick, `promptWords` and `alwaysOnly`, `VoiceRerank`; the crate's `voice`). The rest moved into
  `youmo-voice` (below) for HarmonyOS, sans IO: the sound, the segments, choosing, the polish, the written form,
  `funasr`'s talk and the talk's state as `VoiceRun`'s events and ops. Android runs it too, with no Kotlin to fall
  back to (ime-core's voice classes stay as the oracle in tests); the
  microphone, the recognizers, silero and the polish tagger stay native, run by each platform's executor, and the
  UI's state (`VoiceCardStatus`, `VoiceTap` and the rest) stays with the platform. What of it reads the user's
  words or the model asks `Engines` (`voiceHomophones`, `voicePick`, `voiceAlike`, `logProbs`), through the
  crate's `Language` trait. `fun`'s `FunHints` (ADPF), `heat_tier` and `pick_cores` are ported and held to Kotlin by
  tests, but Android still runs the Kotlin ones (the app's `FunHints` and `FunEngine`'s cores, ime-core's
  `FunHeat`); HarmonyOS uses `pick_cores` alone (ffi-ohos `voice_models`), with no hint session nor heat tier.

## The boundary

Coarse calls, data passed by value, the engine on one thread, as `HostThread` keeps the Kotlin engine.

- **Typing door**: `EngineHost`'s calls, `event(im, event, arg, learning, payload) → Snapshot`,
  `candidates`, `offers`, `settings`. One call per key, a snapshot back. Callbacks in the middle of a key are the
  platform ports below, each on a miss or an event: `shows(text, emoji)` (can the platform draw it: a 拆字 card's
  parts or an emoji the first time they are offered), `open` (a code table's file at each ask, an emoji or 拆字
  blob at its first use), `offset` as a commit is learned, `onError` when a write fails.
- **Management door**: `LearningOp` → `LearningResult`, the command pattern the app's settings already
  use (word lists, blocking, importing a dictionary), plus a few queries. Its `act` and `shown` callbacks re-enter:
  the host acts on a candidate (`HostCore.actOnCandidate`) and any door may be called meanwhile, served from the
  borrow the outer call holds; with no `act` the engine presses itself. A callback's exception is thrown after
  the call, never into the engine.
- **The app's door, `EngineDoors`** (ime-core `engine/runtime`): every call the app makes on an engine, wider than
  the two above (the bridge's ink, glides, context and table keys; the settings pages' words, readings, cards, voice
  and imports). `Engines` implements it, and so does `RustEngines` (`lib/engine-binding`) over the binding, so the
  app holds an `EngineDoors` and never knows which; what the binding throws comes out as `Engines` throws it
  (`DataFormatException`, `IOException`, the pack's own exception). `EnginesHost` puts the typing door over either. Values the app keeps past the call or reads on other
  threads cross by value, made with ime-core's public factories: `VoiceHomophones.of(words, own, chars, added)`
  (used on the decoder thread and after the engine restarts), `RareGrid.of(...)` (the settings page), and
  `VoiceEdits.Ask` with its `cells`.
- **The one engine**: `EngineBridge` makes it through `EngineSlot` (ime-core), one a process; `RustEngineSetup`
  (`app/src/main`) loads its library ahead on a thread of its own as the application starts, and deletes what a P5
  build that could fall back left (`EngineLeftovers`: the copy made before Rust, its marker). There is no other
  engine to go back to. A library that does not load (missing, the wrong ABI, a bad alignment, JNA broken) is
  `EngineUnavailable`: no engine, every door answered by its kind (`EngineDoors`):
  (a) the doors the host calls where nothing catches answer a neutral value (settings and habits kept, no context,
  no ink, no table keyboard, `learning` `Unavailable`, a backup's `SetAuto` done); (b) the user's data's doors and
  (c) the data's throw `EngineUnavailableException` (an `IOException`), which `Unloadable` latches: the keys go back
  to the app and the keyboard says once that the engine failed to load (before the text pack's check, which would
  hold the keys a whole pack's read). The keyboard's scenes come from the same library (`RustScenes`): it latches the
  failure, refuses every scene from then on and the keyboard is blank under that notice, never a throw; a Rust panic or
  bytes misread refuse that one scene. A talk's voice run (`RsVoiceRun`, ffi's `voice_door`) latches a panic the same way: every push after it is answered as one and leaving the field types nothing, till the next talk's run. The packs are read through the same library, so none can be read then: every pack, the voice pack too, reads as missing (`UnloadedShelf`), and the keyboard is not the import gate. The same classes hold for a Rust engine with no text pack (it answers (a) and
  throws the pack's own exception at the rest). The developer page and the debug and benchmark builds' probe
  (`RustEngineProbe`: `adb shell content call --uri content://<package>.rust.engine --method get`) say the panics,
  why there is no engine (`failed`), the restarts spent, the engine's own counts and, the probe only, the engine calls
  the Rust host's keys failed (`hostFailures`, by call and input method). Nothing is copied: the
  Kotlin engine of 0.7.1 and this one read and write the same files. Closing the engine waits (5 s) for its own
  writes of the user's data, log compactions and backups (`awaitWrites`), not warm-ups or reads ahead; writes that
  outlast it are waited for by the next one made (30 s), so two engines never write one file. A close on the main
  thread leaves its 5 s to the next make (specs/architecture.md, threads). A close that throws is waited for all the
  same, and the bridge drops the engine.
- **Platform ports**: few and coarse, all on `EngineListener`, each caught on the platform's side and answered with
  an agreed value so no exception reaches the engine.
  - *Time* comes in through the door: every call that may learn carries `Time(now, uptime, offset)`; `offset(at)`
    asks for another moment's time zone.
  - *Data* as the platform's file descriptors: `open(path)` answers a region (fd, offset, length) of a pack's file,
    an APK asset or an absolute path, or why not (missing, or the pack unavailable with its status); the engine
    maps it and closes the fd.
  - *The user's data*: the user directory (`files/engine`) given at start, written with `std::fs`; what the app
    owns is saved through callbacks (`savePhrases`, `saveCommonWords`, `putAddresses`), its errors told by kind
    (`onError`, `unkept`, `mergedUnreadable`).
  - *Threads*: its own (`engine-bg` for compactions and backups, `engine-warm` for tables' warm-ups, `engine-open`
    for pinyin's data at the start, `engine-model` for the small sentence model where the start's settings run it); a commit's reading ahead is left to the platform, which calls
    `readAhead(budget)` between keys.
  - On **iOS** the same: `shows` asks CTFont for the glyph, `open` hands a file handle's descriptor from the app's
    container. The **fcitx5** addon answers `shows` from fontconfig, or says yes to all, and `open` with `open(2)`
    on the data directory.
- **Work off the keys** (`BackgroundWork`, `InBackground`: log compactions, automatic backups): the owner drives
  it. `Engines` takes a `store::Executor`; `runtime::background::Queued` is one that queues the work and runs it
  when the owner calls `run()`, on whatever thread it picks, `busy()` being UAT's idle signal; with none the work
  runs in place, as the dumps do. Kotlin starts threads of its own, so what a call answers can hang on their
  timing; here no answer does, and the parity scripts see each step's files as they are. Kotlin's `WarmUp` (making
  ahead what the first keys would) changes no answer; the binding's `warmUp` door does it a piece at a time on the
  host thread between keys (`RustEngines.warmUp`; *The crate*, `ffi`).
- **Errors**: a data file that does not fit is a `Result` (the Kotlin engine's `require`), shown as
  today. A panic is a bug: caught at the boundary (`catch_unwind`), logged, the sessions dropped, and thrown as
  the key's exception (`EngineBridge.answer` gives the key back to the app): that key alone is lost. A panic on
  the engine's own threads (`engine-bg`, `engine-warm`) is logged with its thread's name and that work dropped,
  the thread going on. A panic while the engine opens (`build`, `open`, pinyin's read on `engine-open`) leaves it
  broken (`broken()`, seen at the first door that fails so): its doors answer (a) and throw `EngineRemaking` at
  the rest, not latched, and the bridge has the host restarted on a thread of its own (`engine-remake`), which
  makes a new engine with the settings pushed again, at most twice a process (`RustEngineSetup.remake`, counted
  only if the host did restart); past that the engine is `EngineUnavailable`, said as a library that did not load.
  The developer page counts the panics (`RustPanics`), those on the engine's own threads too; they turn nothing
  off.
- **Bindings**: UniFFI for Kotlin (Android) and Swift (iOS), measured against a hand-written `jni`
  layer before it ships; a C ABI from cbindgen for the fcitx5 addon and the Windows DLL; napi-ohos for
  HarmonyOS (rustc's ohos targets). Android gets a `.so` per built ABI from cargo-ndk: arm64-v8a by default,
  x86_64 too where `-PbuildABI` asks for it (CI's emulator jobs).
- **Mapped data**: the core borrows `&[u8]` (`PinyinData<'a>`); the binding crate owns the mmap and the
  data together (self_cell), so the core has no `unsafe`.

## Rules for the port

- **The same answers to the bit.** Same data files, same float operations in the same order (Java's
  `Math.min` included, see `java_min0`), same tie-breaks. A difference is a bug on one side until shown
  otherwise; an improvement goes into both engines while the Kotlin one is kept (P5 kept it).
- **The same files.** Data files keep their versions and layouts; files the engine writes (`learn.log`,
  user dictionaries) are read by the port as they are on phones today.
- **Safe Rust in `core`** (`unsafe_code = "forbid"`): bounds are checked as data opens, then reads index
  slices. The CLI and the binding crates may map files; SIMD lives in `kernel`.
- **Kotlin names, Rust style.** Each Rust item names the Kotlin one it ports, so a change to one is
  found in the other.

## Order

| Phase | What | State |
|---|---|---|
| P0 | `pinyin.data`'s vocabulary, dictionary and model; full pinyin's segmenter (typos on or off); one decode from scratch: lattice, beam search, sentences and first words; the parity checks and CI | done |
| P1 | the rest of a pinyin decode: user words, fuzzy pairs, slips and touches, tones, the coarse list, layer priors, building on the last key's decode; 双拼, nine keys and the grouped keyboards (注音 and 双拼 on them included) | done |
| P2 | the other input methods' decoding: tables, English, strokes, then phrases, readings, glide, the handwriting decoder, rerank | done: tables' lookup, 笔画's and English's decoding (typed, nine keys, glide, autocorrection), the phrase lookups, the readings, the sentence reranker and the handwriting decoder; pinyin's and tables' glide readings (`PinyinGlide`, `TableGlide`) came with P3's `GlideSession` |
| P3 | user words, learning and `learn.log`; sessions and `Engines`: the boundary moves to `EngineHost`, held to the Kotlin one over the UAT cases | done: user words, learning, its controls and backups; sessions: the boundary (`Session`, `Action`, `Snapshot`), the helpers they share, `PinyinSession` (full pinyin, 双拼, the nine keys, grouped keyboards and 注音), the 笔画, table, English, glide and handwriting sessions held to Kotlin's, with the session dump they share; `Engines` behind `EngineHost` making every session Kotlin's factory makes (the tables, 笔画, glide, 笔画筛选 and handwriting round the keys among them), held by the engine goldens and real data; the UAT replay through it (`:lib:ime-eval:uatRust`): every uatTest case that goes through `Engines`, identical |
| P4 | Android binds at that door (a `.so` per ABI from cargo-ndk), behind a setting, measured on phones; then the other platforms | done for Android: the binding (`lib/engine-rs/ffi`, `lib/engine-binding`), the developer page's switch, the NEON/SDOT kernel, the hot doors over JNI, measured on the OnePlus 6T; the other platforms to come |
| P5 | Rust the app's engine | done: every build runs Rust's and only it (no fallback: *The one engine*); its data mapped at the start and read at first need; Kotlin's engine kept in the tests alone, the parity oracle |

Each phase lands with its parity checks; the app switches a part over only once its checks hold on the
release's data. Android binds once, at `EngineHost`'s door: a binding at the decoder's level would call back
into the Kotlin user words on every lookup, and go once the user words move.

## Holding the port to the Kotlin engine

1. **Golden files** (`lib/engine-rs/parity/`): a small made-up `pinyin.data` and the Kotlin decoder's
   candidates over it: full pinyin with typos on and off, each decoding feature (`features.tsv`), the five
   双拼 schemes (with 简拼 off and the unpaired slips under each pair of switches, taps placed), the grouped
   keyboards and 注音 (`keyed.tsv`), and 双拼 on grouped keys. `:lib:ime-eval`'s `RustParityTest` holds the Kotlin decoder
   to them and `cargo test` the Rust one, so a change to either fails in CI. A deliberate change to
   decoding: `./gradlew :lib:ime-eval:test -Pparity.record=true`, then `cargo test`. Learning likewise
   (`parity/learn/`, `LearnParityTest`): made-up `learn.log`s of every record (a snapshot first in half of
   them, a later build's records among them) and, after each record replayed, the state's snapshot bytes,
   what changed, the rows an undo restores and the versions. The log's file (`parity/learn-log/`,
   `LearnLogParityTest`): sessions of user acts on a `LearnLog` under a made-up clock (commits, takings back,
   pins, English, imports, reopens, clears, the clock set back and the zone moved, records too long to keep),
   each act's arguments carried as a record's bytes, and after each act the file's length and CRC, the state
   and its versions; the daily and size folds happen as on a phone, then folds of the last file at a range of
   cuts. `core/tests/record_store.rs` ports RecordStoreTest's cases (torn and garbled logs, files kept aside,
   compactions in the background, a full disk). The user model (`parity/user/`, `UserParityTest`): made-up
   `learn.log`s and scripts of what the app does between their records (counts applied, the model attached anew,
   words listed, blocked and held, priors, 双拼), with the model's state and the decoder's candidates and
   completions over it; words as text (`UserTextParityTest`: libime lines, word packs, likeliest readings, a typed
   history's rows); merged dictionaries both ways (`UserDictionaryParityTest`: the compiler's bytes of made-up
   sources, and what the reader reads in them). The table input methods' lookup (`parity/table/`,
   `TableParityTest`): four made-up tables laid out as 五笔, 仓颉, 二笔 and 自然码, and over every code and its
   prefixes the candidates as a table session ranks them (wildcards, pinyin entries, 组词规则, 调频 by the model,
   keys read as their neighbours). The table session itself (`parity/table-session/`, `TableSessionParityTest`
   through ime-eval's `TableSessionDump`): on the same four tables, with the decoder's fixture as word model and
   pinyin, a typist driving a live session through scenes of settings (auto-commit and empty codes, wildcards,
   end and label keys, pages of three, space picks, habits off and on, 调频 by use, the 拼 key and the lookup,
   offers to remember words, shared and merged words, held characters, slips, the sentence picker), and after
   every step the snapshot, with asks of candidates, offers, why, readings, rereads, hand-backs and the
   remembered words and the log's state between scenes. 笔画 (`parity/stroke/`, `StrokeParityTest`): the stroke index, the words by
   strokes, the lookup's and `StrokeFilter`'s lists, and the ranking after the text before. The 笔画 sessions
   (`parity/stroke-session/`, `StrokeSessionParityTest`, over `parity/stroke/`'s data): scripts typed into
   `StrokeSession`, `StrokeFilter` over it and `StrokeLookup` over a stand-in pinyin, each step chosen from
   what the last one showed (`StrokeSessionScript`): strokes typed by letter and screen key, `*` and 分词, pages,
   picks, digits, space and other keys, Backspace, CommitRaw, 联想 after a commit, word offers remembered,
   contexts, pins, forgets and blocks taken back, under each setting; each snapshot and the answers to every
   question (`why`, `lookedUp`, `readingOf`, `blockScope`, the record's uses, pins and blocks). Phrases
   (`parity/phrase/`, `PhraseParityTest`): made-up 拆字, emoji, custom phrases, common words and
   `charinfo.data`, and each lookup's answers: characters' entries, 拆字 on letters, in each 双拼 scheme and on
   grouped keys (`KeyedParts`, weighed by a made-up `pinyin.data`), custom phrases offered, placed, pinned and
   removed with their variables at set clocks, common words typed, keyed and read, emoji searched and placed
   beside candidates with the characters spelled by parts. Readings (`parity/reading/`, `ReadingParityTest`): a
   made-up `pinyin.data` with tones and each source's readings, `charinfo.data` and `stroke.data`, and
   candidates' readings in pinyin and zhuyin (by text, by the session's words, a character's all, a held one's
   line, hints), a character's readings ordered by the text before it, the character and word cards, tone
   marks parsed and written, and the tone table's and examples' answers. English
   (`parity/english/`, `EnglishParityTest`): a made-up `english.data` and a script of keys, text before, touches
   and asks (autocorrection, as a name, predictions) under `@` settings, typed, on the nine keys and glided; each
   suggestion's word, id, and score and cost as float bits. `youmo-engine english-dump` and ime-eval's
   `english-dump` read the same script on the real data. The English session (`parity/english-session/`,
   `EnglishSessionParityTest`): scripts over the same data in the session format (`EnglishSessionDump`): the
   corrections' rules one at a time, taken back by Backspace or from the context, the session's own space moved by
   punctuation and quotes, addresses, capitals, pages, picks and the cursor; random typists under each setting; the
   nine keys on two layouts; glides; and the user's words learned, added, restored, forgotten and blocked over days,
   with every snapshot and answer. The sentence reranker (`parity/rerank/`,
   `RerankParityTest`): two made-up models (int8 and float matrices, odd vocabularies), `expF`, `logF`, `geluF`,
   `logSumF` and `quantize` on edge and random values, files that do not load with the reason the reader gives,
   and a script of scorers (rooms, kept-step limits, reading ahead), rerankers and gated pickers with each score's
   bits and each pick. Habits (`parity/habits/`, `HabitsParityTest`): sessions of
   acts through a `LogHabits` over an in-memory log (commits whose rows `CommitRows` and `KeyedRows` make from
   generated picks, pins, forgets, per-code blocks, undos, imports, the clock and zone moved, learning failed), and
   after each act every query over a sample of codes and words, `HabitRanker`'s `rank` and `rest` under every flag,
   and the calendar; `LastWord` over made-up texts (Han runs, letters, URLs, mails, domains, spaces, surrogates; split,
   own words and simplified or not); `Simplifier` over the app's OpenCC tables, each of their characters, mixed
   texts and `withTraditional`. The user's controls (`parity/learn-control/`, `LearnControlParityTest`): typing on a
   log file with a `LearningControl` attached, long-press acts made undoable and taken back, 清掉最近 over each span,
   清空学到的 in part and whole, the older builds' files made, set aside by a killed clear and dropped; after each act
   the file's length and CRC, the state and which files are there.
   Handwriting (`parity/handwriting/`, `HandwritingParityTest`): a made-up `pinyin.data` (polyphones, words at two
   readings, characters only the model has, some outside the BMP) and scripts of recognizer readings, tied scores
   among them, decoded one decoder at a time, so each line builds on the searches before it (characters written in
   turn, rewritten, taken back), in contexts, under other ink weights, alternatives and beams, held characters, the
   user's words (their readings and counts, blocked, imported only, merged, coarse), blocks met before and after
   the search is forgotten; each sentence's text, score bits and words with their readings, and where the decode
   started anew. `ink.tsv` holds `InkFeatures` to it: rasters, images and paths of made-up ink, thinning, planes,
   resampling, and `Math.atan2` and `Math.hypot` on edge and random values. `recognizer.tsv`
   (`InkRecognizerParityTest`): made-up scores of the two models (ties, infinities, NaN, some missing) as the characters
   `InkRecognizer` reads from them, in order with their score bits. Learning's backups (`parity/learn-backup/`,
   `LearnBackupParityTest`): long-press menus' rows, ops and reasons over every tier, then typing with automatic
   backups, every `BackupOp`, restores of this and other installs' backups (an older build's, a later build's, a bare
   log, an export, garbled and torn ones), 退回恢复前, clears, restore stashes taken or resumed, install ids and the
   lexicon page's lists; after each act the log's length and CRC, the state, the lists and every file with its CRC.
   Where Rust differs on purpose, not in those scripts (the user's words kept where the disk or a read failed, and
   Kotlin has none of these): a restore or 退回恢复前 the disk took only part of leaves `before-restore.unsaved` by
   the copy, so trying again keeps the first try's copy while nothing is typed, and the mark goes once the rest is on
   the disk (a commit's check, `BackupResult.pending` the one answer pages go by); a 退回恢复前 writes its plan first
   (`before-restore.revert`, the lists, voice marks and addresses it started from: it changes only what they and the
   copy differ by, so a word or mark changed since stays as it is, but a word it removes added again by hand is
   removed again at each doing while any list is still unsaved, and iOS's pages do it at each op) and marks its
   record's step done by deleting the mark, so the engine opened next finishes one left unsaved from the disk before
   anything is typed, or gives it up (deleting alone) where its plan or copy does not read; a restore waits till it is
   saved, which after the disk was full needs a write of the record (a commit) or the next start; no copy, restore,
   退回恢复前 or
   automatic backup while the record or a word list did not read; `Saving.whole` counts the lists, and
   `Saving.rewrites` is false for a record found damaged this run or a list that did not read; 清空学到的 and 全部清空
   are made of memory, so of a damaged record too; `RemoveItems`, `RemoveWords` and `dropImport` the disk refuses are
   not done (`Failed`, none). `a_restore_not_all_saved_keeps_its_first_copy_only_till_typed_or_saved` holds the mark.
   Sessions (`parity/session/`, `SessionParityTest`): scripts of `Action`s in `SessionDump`'s format over
   `fixture.data`, learning into an in-memory log under a made-up clock, with the session's own clock set by the
   script: sentences typed key by key and picked by digit, space and tap, pages, backspaces, the cursor moved,
   raw commits, contexts, 联想 picked, put away and taken by space (空格上屏联想词), pins taken back, forgets and
   blocks reread, slips with touches, fuzzy pairs, Latin, coarse and added words, custom phrases, built-ins, 拆字,
   common words and emoji, learning off and no user; the five 双拼 schemes, the nine keys (taken syllables,
   letters, the separator), the 14 and 18 keys, a custom grouping, 双拼 on the 18 and nine keys, and 注音's nine
   keys and 大千 with tones; a layer prior, `parity/rerank/`'s sentence models (the small alone, and gated with a
   large one on keyed input) and 候选词注音 in pinyin and zhuyin; acts that write several records in one call (a
   pin over a pin, deletions taken back, the host's text) asked about right after; words imported from a
   candidate's reading after they were pinned or blocked, forgotten, and batches undone. After each action every
   field of the `Snapshot`; asked between them, candidates by
   range, offers, why, readings, looked-up text, block scope, the last commit's record bytes, rereads, hand-backs
   and the rest of `Session`. A case's file holds its script (`@`, `?` and `>` lines), so the other sessions'
   dumps share the format. The log's changes reach the Rust session's model at its next read (`UserSide::sync`)
   where Kotlin's listener applies each as it is written: each is applied in turn against the state it left (the
   log's `changing` hook keeps that state when another record follows before the sync), and every Rust read syncs
   first, so no read sees what Kotlin's would not. `core/tests/user_side.rs` holds a step of several records (commits
   taken back and committed again, pins, forgets) to the same records synced one by one.
   生僻字屏蔽 (`parity/user/rare*`, `UserRareParityTest`): a made-up `pinyin.data` and character levels, the grid's
   rows and the choice's changes over scripts of levels and picks. Word lists (`parity/user-imports/`): the JVM's
   charsets as word lists read them (`CharsetParityTest`: UTF-8, GB18030, UTF-16 leniently and strictly over every
   one- and two-byte sequence and telling longer ones, a strict reader's lines about its buffers); made-up files of
   every layout, charset and flaw through `DictionaryFormat`'s analysis (with its guesses and progress),
   `WordListFiles` and `WordLists`' line readers, and the lists' files changed op by op (`UserWordListParityTest`);
   other input methods' files (`UserImportParityTest`): ime-core's zstd frames and libime's 电报码 table, libime
   pinyin dictionaries (the fixtures and generated tries in `tries.bin`) and uat's Sogou `.scel` files, each whole,
   cut and with bytes set, as what they unpack to or the error's message, and list lines' counts.
   Glide on a Chinese input method (`parity/glide-session/`, `GlideSessionParityTest`): `GlideSession` over a
   stand-in input method both engines have (`StandInSession`, `stand_in`), so the session is held alone; glides
   simulated as `GlideRun` draws them over the fixture's words in full pinyin and 自然码 and over the 五笔 and 仓颉
   golden tables' codes, read by the real `PinyinGlide` and `TableGlide` over the user's model, or carrying made-up
   readings; then picks (of the other readings' words too), the space, pages, keys and letters, taking back,
   blocking another reading, held-back words, every setting, and picks learned, undone and blocked between glides,
   each glide's readings with score bits. Handwriting (`parity/handwriting-session/`,
   `HandwritingSessionParityTest`): `HandwritingSession` alone and under an `InkOver` over the stand-in, on the
   handwriting goldens' `pinyin.data`, the recognizer's readings made up: pieces written in turn, rewritten, taken
   back, held and read late, picks, keys, the host's field with its end deleted (retyping), contexts, predictions,
   forgets, blocks and pins, undos and unblocks, a sentence picker, held and coarse characters, every setting.
   What the stand-in and the hooks were told follows each step.
   The engine behind its doors (`parity/engine/`, `EngineParityTest` through ime-eval's `EngineDump`): `Engines`
   on `fixture.data` with made-up emoji and 拆字 files, the English fixture, the 笔画 goldens' `stroke.data` and the
   table goldens' four tables (五笔 four times, as 五笔 and 五笔拼音, 86 and 98),
   learning into a log under a script's clocks, driven as the host drives it: `EngineHost.event` with the addon's
   event numbers and the private-use codes of the grouped keyboards (through `KeyboardPair`), settings and field
   contexts, `candidates` and `offers`; the management door's `LearningOp`s on what is shown (long-press menus,
   pins, deletes, blocks, 不联想, reports, undo, overview and lists, removals, 清掉最近, 清空学到的, the habits switch)
   and the user's words added, blocked and listed with their counts; glides (`g`) and the handwriting pad's readings
   (`i`) as the keyboard hands them in. Ten cases: full pinyin with 拆字, 候选词注音,
   fuzzy pairs and habits off and on; the 14, 18 and nine keys, a layout's own and 注音's nine through the pair;
   three 双拼 schemes as hardware keys and on the 18 keys; the nine keys alone and 注音; English and back; 笔画查字 by
   full pinyin's u and 双拼's capital U; 笔画 on its keyboard (its order and offers off, habits off) and 笔画筛选's
   strokes after pinyin, the nine keys and 五笔; the five tables with codes cut short, glided and looked up, their
   offers to remember words acted on as the keyboard acts on them, their settings, `sameCodes` across them with
   words added, `tableKeys` and `tableKeyboard`, their order reset; glides on full pinyin, the nine keys, 双拼,
   English and 五笔, and the pad's readings over pinyin, the nine keys, English, 五笔 and 笔画; 往后排 from the
   keyboard and the door with keys sent with the text shown, on pinyin, the nine keys, 双拼 with taps placed (简拼 off
   and the unpaired slips), 五笔, 仓颉, 五笔 98 on and off and 笔画. After each event the snapshot, the first page's candidates and their
   readings; each answer of the management door. `core/tests/engine_parity.rs` holds the Rust `Engines` to them.
   The pinyin decoders over one user model share their look-ahead (`DecoderExtensions`, Kotlin's
   `decoderExtensions`): made by the first decoder to look ahead, with the scores then, kept for sessions made later
   and dropped when the user's words change, or with a setting once something was learned.
   The management beyond typing (`parity/engine-ops/`, `EngineOpsParityTest`, the same dump with
   `EngineDumpMore`'s lines): hand-written scripts over `fixture.data`, `parity/rerank/`'s two models as the
   sentence models and `parity/user/`'s character levels. In memory: the dictionary's readings of texts
   (`pinyinsOf`, word ends, log probabilities, characters' syllables and readings), the user's words removed by
   kind and the removal undone, the export, English's list with words added, forgotten and corrected again,
   `ResetTableOrder`. Over a user directory and an install id: word lists imported (comments, blocks, English
   blocks, counts, an export with its learned words), batches listed, dropped and restored, every `BackupOp`
   with automatic backups over 24 typing days (the oldest dropped), a backup and an export restored and
   reverted, a restore's stash taken in at reopening. 生僻字屏蔽's choices made, its held texts and grid; each
   sentence-model level on full pinyin and the nine keys; English's learned words typed in 中英混输 (two
   spellings of one word, forgotten, with it and the habits off). `core/tests/engine_ops_parity.rs` holds the
   Rust `Engines` to them, every line. Where the shape differs: an automatic backup is looked for after each call,
   not in each commit's listener (a call commits once at most); the grid and the held texts are not cached.
   Voice through `Engines` (`parity/engine-ops/voice-*.tsv`, `VoiceOpsParityTest`, `EngineDumpMore`'s voice lines):
   `fixture.data` has no characters' readings, so these run over a `voice.data` of their own, characters read
   alike with their tones from two sources and words of them (names among them, some not common). Seven
   scripts: voice text deleted with Backspace at the end and typed again, the cursor moved by the context, a
   stretch cut, a selection typed over, one character typed again (the once-only hint, and not again once told),
   two and three characters with one changed; another tone asked unjudged, the same tone judged on its clause
   and on the stretches voice kept (each of `Takes`); what ends the window (a commit not typed or not Chinese, 联想,
   English, the report or the field not as followed, learning off, cleared, `voiceEditsEnd`, the habits off,
   清掉最近 and 清空学到的); the nine keys and 双拼 as typed; 记住 plain, always, again at the same place (the
   earlier word taken off) and 撤销, of a word added before and of a blocked one; the user's words (added, always,
   learned past the count and not) offered in texts and put in, blocked words aside; n-best lists reranked before
   and after, marks, spaces and Latin text among them; same-sounding writings with and without 生僻字屏蔽's levels.
   `core/tests/voice_parity.rs` holds the Rust `Engines` to them, every line. Where the shape differs: Kotlin's
   `Engines.onEvent` tells a session's record from the one it showed before the event by identity (`!==`); the
   port compares them, whose sequence numbers make equal ones the same record. The character classes voice reads
   (Unicode punctuation, the marks and joiners a Backspace does not take alone, Han) are the JVM's, written by
   `tools/VoiceChars.java`; ART's ICU may differ on characters newer than the JVM's tables.
2. **The release's data**: ime-eval's `decode-dump` and `youmo-engine dump` write the same lines (each
   candidate's text, words, ends and score bits) for an input list; the outputs must be identical. Run on
   every key prefix of the pinyin, pinyin-long and pinyin-chat sets before a phase lands
   ([Running the checks](#running-the-checks)). A list may set how what follows is decoded (`@keys nine`,
   `@shuangpin XIAOHE`, `@fuzzy …`, `@prior new=0.4`; `DecodeDump`'s comment lists them all), so one list
   covers a keyboard or a feature.
3. **The UAT cases** (`:lib:ime-eval:uatRust`): `uatTest` replays uat/'s cases through the Kotlin `Engines` on the
   app's data as before, and writes each case's calls into it as `EngineDump`'s script (`build/uat-scripts/<case>.script`,
   uatTest's output, which uatRust copies into `build/uat-rust/` and writes its report beside):
   the cases reach `Engines` through `ScriptedEngines`, which writes every call the script can say (the host's
   `EngineHost` calls, the field's context, settings, the management door, glides and ink with the key that carries
   them, words added, imported and removed, voice, the additions reloaded) and the answers the case saw
   (`<case>.live`: each event's snapshot, a glide's readings, candidates and offers asked, the context's answer). The
   replay's clocks move only as its user waits, from the wall clock at each case's start, and the install's id is set,
   so a script replays at the same times. `uatRust` runs each script through ime-eval's `EngineDump` and `youmo-engine
   engine-dump` (a directory of scripts, the data read once) and fails on a Rust line unlike the Kotlin one; the Kotlin
   replay is held to what the case saw, which tells a script that misses a call. A call the script cannot say ends the
   case's script there (`<case>.stopped`), what came before still compared; `report.tsv` lists each case. Where the shape
   differs: an op's own events (a long press the host sends) are the op's in the script, sent as `Engines.learning`
   sends them by default. Later: timings on phones (P4).

At P0, on v0.7.0's text pack: 46,902 inputs (every key prefix of the three sets) give identical output,
typos on and off. At P1, on the same data, identical too: those prefixes with every decoding feature on;
every key of 1,500 sentences in each 双拼 scheme; 130,265 inputs over the seven grouped keyboards (nine keys,
another nine-key split, 14 and 18 keys, one of the user's, 注音 nine keys and 大千), with letters typed as
themselves, bar-taken syllables, tap places, slips, fuzzy pairs and Latin words; 112,638 inputs of 双拼 on
the 18 keys and the nine keys under three schemes; 5,541 under layer priors. English at P2, on the same pack's `english.data`: 187,437 inputs (every key prefix of
`english.txt`'s 19,669 words in their sentences, slipped and tapped, both nine-key layouts, glides on both
keyboards), 2,258,583 identical lines. The English session at P3 (`english-session-dump` on both sides, same data):
`english.txt`'s 1,500 sentences typed key by key (slips, Backspaces, picks, pages and questions; 122,343 actions),
600 on the nine keys (46,644) and 400 glided word by word (6,439), 521,160 identical lines.
The reranker, on the same pack's two sentence models (`youmo-engine rerank-dump` against a Kotlin dump of the
same lines): 9,887 decodes of key prefixes of the three sets, each one's sentences with the previous sentence
as context, give identical scores (absolute and relative), picks and gated picks (3,453 escalations to the
large model in full pinyin, 211 on the nine keys).
The phrase lookups: the pack has
no 拆字, emoji or character info, so `phrase-dump` ran on the golden files' made-up ones with v0.7.0's
`pinyin.data` weighing 拆字's characters: 55,953 inputs over every mode, identical. The readings:
`reading-dump` on v0.7.0's `pinyin.data` and `stroke.data` (with the golden files' `charinfo.data`, the pack
having none) over the pinyin-chat set's texts and `readings/chat.tsv`'s words: 33,105 inputs over every verb,
identical.
The pinyin session, at P3 on v0.7.0's `pinyin.data` (`session-dump` in both): the 3,002 sentences of the pinyin,
pinyin-long and pinyin-chat sets typed key by key in one session each, half after their context, picked by
space and the second candidate, committed raw, 联想 picked or put away, learning all along: 77,374 actions and
4,172 questions each in full pinyin, on the nine keys, and with 空格上屏联想词, fuzzy pairs and neighbours on;
1,029,172 lines, identical. The same sentences on other keyboards (ime-eval's `session-keys` types each one's
pinyin on a keyboard; the 2,718 双拼 can type, 2,711 on the others): each of the five 双拼 schemes (53,908 actions,
3,856 questions each), the 14 and 18 keys (70,913 actions each), 注音's nine keys and 大千 with 候选词注音 in
zhuyin and, apart, with tones typed (56,438 and 75,593 actions each); full pinyin with the pack's small sentence
model, a layer prior and 候选词注音 in pinyin, and the nine keys with the small and large models gated (77,374
actions each); the data's 142 often-misread words typed by their misreadings, hints drawn above, shown and with no
readings: 4,728,316 lines, identical.
The 笔画 sessions: `stroke-session-dump` on the same pack's `pinyin.data` and `stroke.data`, with a
`charinfo.data` of lexicon/stroke-order.tsv's mainland orders, over nine scripts `StrokeSessionScript` typed on that
data (`--make <seed>`; the 3,000 likeliest characters and words): 64,778 actions and 7,440 questions, 4,308
commits, 1,713 snapshots of 联想 and 153 word offers, 198,992 identical lines. The table session:
`table-session-dump` on the same pack's 五笔 (`wbx`), 仓颉, 二笔, 自然码 and 五笔拼音 tables with its `pinyin.data`,
over thirty scripts `TableSessionParityTest`'s typist drove on that data (six seeds a table): 69,918 actions and
11,102 questions, 332,082 lines, all identical.
The glide and handwriting sessions: the golden tests' scripts made over v0.7.0's `pinyin.data` and its 五笔, 仓颉,
二笔 and 自然码 tables (`glide-session-dump`, `handwriting-session-dump` against ime-eval's): 26 glide scripts, 21,474
actions (glides drawn by `GlideRun` and read by the real decoders over the user's model), 74,699 lines; 12
handwriting scripts, alone and under an `InkOver`, the readings made up around the data's characters, 28,496
actions, 89,390 lines; all identical.
The engine behind its doors (`engine-dump` in both, with the pack's `pinyin.data`, `english.data` and
`stroke.data`; the pack has no 拆字 or emoji): the six golden cases' scripts, 12,329 events and 674 questions and
management acts, a `*` taking whatever the real data shows at that index: 56,695 lines, all identical. With the
pack's five tables too: the three cases of 笔画, the tables and glides and ink, 5,928 events and 320 asks and acts,
22,286 lines; random table sessions on all five (keys, pages, picks, lookups, offers remembered, settings, habits,
`sameCodes` over the tables' own characters), 6,350 lines; random 笔画 sessions (strokes, `*` and 分词, pages,
picks, offers remembered), 4,793; glides and the pad's readings over pinyin, 五笔 and 笔画, 3,756. All identical.
The management beyond typing, on the same pack with its two sentence models (`engine-dump` in both, `EngineDumpMore`'s
lines): the four ops goldens' scripts, and two over the eval sets' words (`realgen.py`'s, not kept): one over a user
directory, the dictionary's readings of 304 texts and their characters, two word lists of 1,500 and 400 lines
imported, dropped and restored, 4 × 12 typing days at each sentence-model level on full pinyin and the nine keys
with automatic backups, every backup op, removals, a stash and English; one making 生僻字屏蔽's choices over 90 typed
words, its grid over the real dictionary's characters (no `charlevels.data` in the pack: the fixed ranges). 33,536
lines, all identical; the six cases above give the same 56,695 with 中英混输's user words synced.
Voice through `Engines`, on the same pack (`engine-dump` in both; no recorded segments here, so the scripts come
from ime-eval's `voice-words/cases.tsv`, a word heard as another, set among pinyin-chat's texts): the 945 cases'
same-sounding writings (2,835 texts), their n-best lists reranked (heard, meant, with marks), then each case's
heard word deleted in the field and its pinyin typed again (9,061 events; 945 reports and reads; in the first
run 529 asks, 31 of them 「总是换」), then the 648 words of `words-wanted.tsv` and `words-unwanted.tsv` added, one
in seven always put in, and the texts' places offered (1,787), put in (541 changed) and the lists reranked again
(473 picks changed). Run twice, the second with 记住 after each ask and 撤销 after some: 58,202 and 59,769 lines,
identical.

The UAT cases at P3, on this tree's app data (v0.7.0's text pack and the files the app builds beside it: 拆字, emoji,
character info and levels, the tables, both sentence models at the high level): of uatTest's 376 cases, the 351 that go
through `Engines` (the others drive decoders and sessions directly, or count their work): 16,865 events, 41 glides, 160
ink pieces, 13,681 candidate asks, 2,698 field contexts, 988 settings handed over and 87 of the management door's acts,
708,971 lines, all identical, and Kotlin's replays answer as the cases saw (33,445 answers kept). One case's script
stops short: a merged dictionary reloaded (`PrivacyUatTest.notUsingHabitsTheBaseDictionaryStillTypes`), which no dump
line says.

### Running the checks

```
cd lib/engine-rs && cargo test                       # unit tests and the golden files
cargo build --release
./target/release/youmo-engine dump <pinyin.data> <inputs.txt> [--no-typos] > rust.tsv
./gradlew :lib:ime-eval:run --args="decode-dump <pinyin.data> <inputs.txt> kotlin.tsv [--no-typos]"
cmp rust.tsv kotlin.tsv
./target/release/youmo-engine bench <pinyin.data> <inputs.txt> [rounds]
./target/release/youmo-engine session-dump <pinyin.data> <script.txt> > rust.tsv
./gradlew :lib:ime-eval:run --args="session-dump <pinyin.data> <script.txt> kotlin.tsv"
./gradlew :lib:ime-eval:run --args="session-keys <pinyin.data> sp:xiaohe <set.tsv>,... keys.tsv"  # g14, g18, zhuyin[+tones], dachen[+tones], misread
./gradlew :lib:ime-eval:uatRust [-Pcargo=<cargo>]    # uatTest, then its cases through both engines: lib/ime-eval/build/uat-rust/report.tsv
./target/release/youmo-engine engine-dump <pinyin.data> <scripts dir> <data dir>[:<data dir>...]   # each <case>.script to <case>.rust
```

`uatRust` builds `youmo-engine` (`cargoEngine`, `cargo build --release`; `-Pcargo` where cargo is not on the PATH, its
toolchain's rustc found beside it). A case to read: its `.script`, and `.kotlin` and `.rust` side by side.

`pinyin.data` is the text pack's `engine/pinyin.data` (unzip the `.youmopack`); an input list is one input
per line.

## The crate

`lib/engine-rs` is a Cargo workspace, outside Gradle:

- `settings` (`youmo-settings`): no dependencies. Every setting the three platforms share (key, where it is stored,
  type, default, range, the conditions that grey out or show its row, its platforms, the keys it was renamed from; a
  float's min/max, a text's rule: free up to 4 KB, checked, or local and never in a backup), exported as
  `export/settings/schema.json` with `conditions.tsv` (every condition over every mix of values, which Android's
  evaluator is held to); settings search, the device's level (`DeviceProfile`, `DeviceProfiles`) and what opening the
  app shows (`GuidePolicy`, `GuideOpening`), each held to Kotlin by golden files in `parity/settings/` (ime-eval's and
  the app's parity tests write them). Android reads the schema's conditions and searches settings with it
  (engine-binding's `RustSettingsSearch`), decides the device's level with it (`RustDeviceProfiles`) and what opening the
  app shows (`RustGuide`, `RustGuideOpening`; the 导入文字包 page's lines through `youmo-pack`'s `guide_page`). The guide's
  door takes values only (who a page is for comes in as the features available), so Robolectric runs it too.
- `board` (`youmo-board`): no dependencies. The keyboard half's editing, ported from ime-core's `input/` (xplat X4b),
  text in UTF-16 code units: `text` (code points over code units), `cursor` (`CursorRange`, `CursorTracker`), the
  `Editor` trait (`InputEditor`) and `fake::FakeEditor`, a port of ime-core's testFixtures one; `field`
  (`EditorTraits`, `EditorKeyPolicy`'s return and arrows, `ContextReads`), `forwarded` (`ForwardedKeys`,
  `StickyMetaState`), `code_route` (`CodeInField`); each held to Kotlin by
  golden files in `parity/editing/` (ime-eval's `EditingParityTest` writes them). Android drives it through
  engine-binding's doors (`RustEditing`, `RustKeyGesture`, `RustBoardTouch`, `RustBarState` and the others; ime-core's
  classes stay as their oracle in tests), HarmonyOS and iOS through `typist` and their bindings' doors.
- `voice` (`youmo-voice`): on `core`. ime-core's `input/voice` and the app's voice decisions, sans IO: no
  audio device and no model inside. `sound` (`VoiceGain`, `VoiceHighPass`, `VoiceOnset`, `VoiceCaptureEnd`,
  `VoiceOdds`, `VoiceRead`), `quiet`, `segments`, `live`, `talk`, `choice` (`VoiceChoice`, with `Language` for
  what the engine answers), `blocking`, `end`, `numbers`, `polish` (the tagger a trait answering none while its
  labels are not in), `post`, `writing`, `spaces` (标点换成空格), `probe` (灵敏度's 试一试), `marks`, `text`, `session` (`VoiceCommit`, `VoiceHold`, `VoiceStart`,
  `VoiceTalkLine`); `fun` (`FunCutter`, `FunTalk` as steps: a call handed out, its result taken back; the timing,
  `FunBlocking`, `FunHints` over a system trait); `run` (`VoiceRun`: `push(event) -> ops`, the session's and the
  listener's decisions, the tagger's answers asked of the platform and the step replayed). Floats are as the
  JVM's: `fdlibm` ports what `StrictMath` gives (`log10`, `pow`, `tan`), `jmath` Java's `max`/`min`/`round`, NaN
  canonical; `chars` (Java 21's Latin script and simple case maps, `tools/VoiceRunChars.java`). Held to Kotlin by
  ime-core's measured fixtures and its ported tests, and by the golden files in `parity/voice/`: ime-eval's
  `VoiceParityTest` (each block on made-up sound, texts and talks) and ime-core's `FunTalkParityTest` (talks
  through `FunSim`'s fake clock), read by `voice/tests/parity.rs` and `funtalk.rs`. One difference is meant:
  `recognizer_chars` takes a token after SentencePiece's ▁ as its character too, where the app's
  `recognizerChars` lets it through (`chars.tsv`'s second column). `ime-eval voice-post
  --engine rust` types the recorded clips through the command line's `voice-post`, the rows held to Kotlin's
  (`VoicePostRunTest`).
- `core` (`youmo-engine`): no dependencies. `data` (the container, bit-packed and Elias-Fano arrays,
  `PinyinData` with its `WordLayers` and `ToneTable`, `NgramModel`, `CodeTable`, `WordIndex`, `CharInfo`, `CharLevels`), `pinyin` (syllables, `SpellingIndex`, `SyllableGraph`;
  the segmenters `PinyinSegmenter`, `ShuangpinSegmenter`, `T9Segmenter` for the grouped keyboards and 注音,
  `GroupedShuangpinSegmenter`; Latin words on keys), `lattice` (`Decoder`, `LayerPrior`, user and coarse
  words, `TextWords`), `table` (`TableDictionary`, `TableLookup`, `TableSlips`; `TableSession` with its pinyin
  lookup `PinyinLookUp`, remembered words `SavedPhrases` and the offers to remember them `TableWordOffers`), `stroke` (`Strokes`, `StrokeIndex`,
  `StrokeWords`, `StrokeFinder`, `StrokeFilter`; the sessions `StrokeSession`, `StrokeLookup` over another
  session and `StrokeFilterSession`, the Kotlin `StrokeFilter` as a session, past it the 展开候选 bar's filters, Rust's
  alone and so outside parity: tones, lone characters of the first syllable, 逐字 strokes (`StrokeMode`), and a table's
  and 笔画's candidates wrapped in it with no stroke keys of their own (`FilterAct`, typist's `filter:` keys); `session_dump`), `phrase` (`Chaizi`, `ShuangpinParts`, `KeyedParts`,
  `CustomPhrases`, `PhraseBook`, `TextVariables` with the clock passed in, `CommonWords`, `CommonWordBook`,
  `EmojiData`, `EmojiCandidates`, `AsideCandidates`), `reading` (`ReadingTable`, `ToneMark` with the few
  compositions pinyin needs in place of Java's `Normalizer`, `Zhuyin`, `CharReadings`, `CandidateReadings`,
  `CharCard`, `WordCard`, `CandidateCard`), `english` (`EnglishData`, `EnglishDecoder`, `Autocorrect`,
  `Corrections`, `TypedKeys`, `NineKeyWords`, `GlideDecoder`; the session, `EnglishSession`, with `EnglishUser` (the
  user's words in `learn.log`), `EnglishBlocks` (which `user::backup_lists` reads by), `EnglishPhrases`, and
  `session_dump`; the decoders take the user's words through a scorer trait),
  `glide` (`GlideLayout`, `GlidePath`; `PinyinGlide` and `TableGlide`, the readings of a glide in pinyin, 双拼 and
  the tables; `GlideSession`, glide over a Chinese input method's session; `dump`), `handwriting`
  (`recognizer`, a character from the scores of two models the platform runs; `HandwritingDecoder` over the
  recognizers' readings, the user's readings through `UserWords::reading`;
  `HandwritingSession`, the readings coming in as the Ink action's, and `InkOver`, handwriting over another
  session's keys; `session_dump`; `features`, `InkFeatures`' raster, planes and path, with fdlibm's `atan2` and
  `hypot` ported, as the JVM's `Math` computes them; whether bionic's agree is not yet measured), `learn` (`learn.log`'s records and bytes, `LearnState`, `ImportedWords`, `LearnClock` with its calendar, `LearnLog` with its
  fold; the habits sessions read and learn by: `LogHabits`, `HabitRanker`, `CommitRows`, `KeyedRows`, `LastWord`,
  `Simplifier`, whose GB2312 set `tools/Gb2312.java` writes; `control`: `LearningControl`, `LogRewrites`, `LearningOp`, `LearningMenu`,
  `LexiconView`, `BackupOps`; `backup`: `LearnBackup`, `BackupMerge`, `Backups`, `BackupControl`, `RestoreStash`, the
  word lists they read coming in through traits, which `user::backup_lists` implements, and SHA-256 by hand), `runtime` (`Engines` behind
  `EngineHost`'s typing door and `LearningOp`'s management door, `EngineAssets` with the files handed in at start,
  `EngineSettings`, `Keyboard`, `KeyboardPair`, the field's context, `SessionFactory` (the pinyin family, 笔画查字
  over it, English, the tables over the owner's shelf (`TableRegistry`, the table language, 五笔拼音's lookup) and
  笔画, with glide, 笔画筛选 and handwriting round them as Kotlin's `make` puts them; `Seams` for an owner without
  a shelf),
  `Learner` (`LearningFacade`), `Lexicon` (`UserLexicon`, `UserAdditions`, the 生僻字屏蔽 gate), `learning_ops`
  (`LearningOps`, `UserWord`), `queries` (`LexiconFacade`'s and `EnglishLexicon`'s asks: the dictionary's
  readings, held texts and the grid, English's list), `voice` (`VoiceEditsGlue`, fed each event's commit and the
  context, and `EngineAssets`' voice asks: the user's words read alike, put in, and same-sounding writings),
  `word_import` (`WordImport`, `ImportLayer`), `upkeep`
  (backups through the management door, `StashIntake`, the install id), `latin_sync` (`LatinSync`, the user's
  Latin words handed in as `UserLatin`), `background` (`Queued`); the sentence models handed in at start
  (`EngineAssets::with_models`, `picker`); `dump` and `dump_more`, the doors driven by script), `store` (the record format, Java's `DataOutputStream` and modified UTF-8, `RecordStore`),
  `user` (`UserModel`, `HabitCounts`, `UserScorer`, `LearningUse`, `DictionaryFile` and `DictionaryCompiler`,
  `WordText`, `WordPack`, `HistoryLines`, `RareGrid`, `RareChoice`; word lists: `WordLists`, `WordListFiles`,
  `DictionaryFormat`; other input methods' files: `ImportFiles` with Sogou's `.scel`, and `imports`' `LibimeFiles`,
  `LibimeTrie` and Kotlin's own `Zstd` decoder, ported as it is; fcitx's quoted values and the JVM's float and
  double text in `source_text`; `DictionaryFormat`'s analysis and `DictionaryCompiler` are for the other platforms and
  the cli: the Android app compiles with Kotlin's),
  `session` (the `Session` trait, `Action`, `Snapshot` and the rest of the sessions' boundary; the helpers they
  share: `Pager`, `Predictions`, `PredictionOrder`, `HabitOrder`, `CommitJournal`, `CommitRecorder`, `FieldJournal`,
  `Enforced`, `NineKeys`, `PressedKeys`, `Retype`, `Reading`, `PreeditPlaces`, `LongPlacing`, `CoarseCandidates`,
  `OfferRules`, `AsideBlocks`, `TableHabitOrder`, `TableWordOffers`; `PinyinSession` for full pinyin, 双拼, the nine
  keys, grouped keyboards and 注音, with the layer prior and the sentence reranker (候选词注音 is the dump's, as
  `Engines` adds it); time as
  values in a `Clock` the owner sets; `script` and `dump`, the session parity format every session's dump shares),
  `stand_in` (the plain input method under the wrapping sessions' dumps, and the questions they answer),
  `voice` (ime-core's `input/voice` the engine reaches: `VoiceEdits`, 语音先问再记's following of voice text in the
  field; `VoiceHomophones`, the user's words read alike and put in; `VoiceRerank`; the JVM's character classes
  they read, from `tools/VoiceChars.java`),
  `platform` (user files by name, `StdFiles` over `std::fs`), `text` (UTF-16 text as Kotlin's `String` compares
  it, Java's `isLetter` and `isDigit`, from `tools/Letters.java` and `tools/Digits.java`, Kotlin's `isWhitespace`, `isIdeographic`;
  `charset`: UTF-8, GB18030 and UTF-16 decoded as the JVM decodes them, malformed input and a reader's buffers
  included, GB18030's table written by `tools/Gb18030.java` from the JVM's), `dump` (the parity format), `rerank` (the sentence
  reranker: the safetensors file and its JSON header, read as the JVM decodes it; int8 and float matrices; the
  transformer `SentenceModel` and its `Scorer`; `Reranker` and `GatedPicker`). The reranker's floats need no
  libm: the Kotlin kernel's exp and log are Cephes formulas in plain float operations, ported as they are, its
  only library calls are `sqrt` and `floor` (exact in IEEE), no fused multiply-add on either side, and the int8
  products are exact integers. The Kotlin one's read ahead on another thread is a call here (`Scorer::read_next`).
  The int8 products go through `rerank::kernel::MatrixKernel` (Kotlin's `MatrixKernel`); `Scalar` is the reference,
  and `SentenceModel::load_with` takes another.
- `host` (`youmo-host`): ime-core's `host/` in Rust over `core`, the whole of it: Android's host (`RustHostDoor`), and
  HarmonyOS's and iOS's through `typist`. Among it the Chinese addons: punctuation, full width, chttrans with its s2tw
  converter (`opencc-s2tw.data` read in place) and the status area. They know no input context type nor key pipeline: a context is a key the caller keeps (never reused), keys come in as sym and
  states, and their callbacks come out in order as `ModuleEvent`s. `tests/chinese_converter_golden.rs` holds s2tw to
  ime-eval's 82,800 OpenCC cases; `tests/chinese_addons.rs` ports ChineseAddonsTest's module cases.
- `kernel` (`youmo-engine-kernel`): that `MatrixKernel` in SIMD, the one crate besides the bindings with `unsafe`, a
  `Kind` a loop, `Simd::best` the best the CPU reports (the binding takes it where no kernel is named: on every platform but
  Android, and there for an SDOT whose trial has not passed, `DeviceProfile.rustKernel`). Each gives the scalar bits, held
  by its tests, which say on stderr which loops this CPU skipped and fail without the one `YOUMO_EXPECT` names (CI: `AVX2`
  on x64, `SDOT` on arm64);
  `cargo bench -p youmo-engine-kernel` times them on the models' shapes. On arm64, youmo-matrix's C++ kernel: SDOT where
  the CPU has dotprod and the columns are 16s, NEON's widening multiplies (MLAL) for several vectors, else the scalar loop.
  On x86-64 (`x64.rs`), whatever the shape:

  | `Kind` | Asks for | Whose | A row's 16 or 32 columns |
  |---|---|---|---|
  | `AvxVnni` | `avxvnni`, `avx2` | Intel since Alder Lake, AMD since Zen 5 | VPDPBUSD on w + 128 and x, 128 × Σx taken off once a vector |
  | `Avx512Vnni` | `avx512vnni`, `avx512vl`, `avx2` | Intel's Core of Ice Lake, Tiger Lake and Rocket Lake, servers since Cascade Lake; AMD since Zen 4 | the same loop in the other encoding, 256 bits too |
  | `Avx2` | `avx2` | Intel's Core and Xeon since Haswell, its Pentium and Celeron since Tiger Lake (Comet Lake's still have SSE4.2 at most), its small cores since Gracemont; AMD since Excavator and Zen | PMADDUBSW on \|w\| and x with w's sign, then PMADDWD by ones |
  | `Sse41` | `sse4.1` | nearly all the rest | the same at 128 bits |

  The 10th generation of Intel's Core is split: Ice Lake's has VNNI, Comet Lake's AVX2 alone. `is_x86_feature_detected!`
  answers for AVX's registers and AVX-512's only where the system saves them too (OSXSAVE, then XCR0 by XGETBV: bits 1–2,
  and 5–7 for AVX-512). A -128 among the activations, which quantize never gives, sends SSE4.1's and AVX2's to the scalar
  loop. The x86-64 kernels also run the core's own quantize, GELU and log-sums, compiled for AVX2 or SSE4.1: the same
  source, so the same bits (they are compiled without FMA), `floor` an instruction and several numbers at a time. AVX-512's
  encoding and the CPUs without one loop or another are tested by Intel's SDE (`sde -icl`, `-spr`, `-hsw`, `-nhm`,
  `-mrm -- <the tests' exe>`), and by CI on a runner that has it.
- `ffi` (`youmo-engine-ffi`, a cdylib): the engine bound for Android and the JVM tests by UniFFI, one exported
  `RustEngine` whose methods are `EngineDoors`' (texts cross as UTF-16, lone surrogates kept). It owns the mapped
  files and the engine over them as layered self-cells (`owner`), maps what the app's `EngineListener` opens (a
  descriptor and an offset, a pack's file or the APK's asset), keeps the engine on the thread that made it and lends
  it to a candidate's act and to the host's shown text (繁體's conversion asks `withheld`) through one latch
  (`bound`); a listener's callback that calls back is refused (`Reentry`). It catches panics at every door, and runs compactions on an
  `engine-bg` thread whose close waits for this engine's writes only. After `closeEngine` every door answers `Closed`; an
  engine whose data did not open closes `Ok`, its failure answered and counted at the door that met it. The blobs it
  maps (emoji, 拆字, the tables) go with the engine's last hold and are mapped again at the next ask; the tables'
  indexes (`merged.<im>.ymc`) are mapped as Kotlin maps them; a merged dictionary made again lets the earlier
  mapping's pages go, its disk space freed only at the close: the mappings only grow (the engine borrows from
  them), so each remake in one engine's life holds one more unlinked `merged.ymd` on disk, none resident, till the
  host restarts or the process ends (accepted; looked at again if a device shows it). `SettingsMemo`'s statics (up to 4 `SpellingIndex` and 4 T9 `Tables`, as Kotlin's companion memo) stay for the process, past every engine's close and a switch to Kotlin's. Its start only maps the files: pinyin's data is read on an `engine-open` thread of its own and the
  engine made at the first door that needs it, so the host's READY waits for neither; the doors the host calls before
  (`setSettings`, `useHabits =`, the backups' `SetAuto`) are answered at once and done in order once it is made (a
  pinyin file that does not read then answers at that first door). English, character info and the two sentence
  models are read at their first ask, as Kotlin's lazies: no model below medium, the large one at high's first unsure
  pick or its warm-up; the small one, where the settings held before the engine is made are past low, on an
  `engine-model` thread from the start, which its first ask joins. English's key order is checked as its keys are
  first read, a broken one told through `onError` as Kotlin's data tells it. `warmUp`, between keys after the start and after each field's `context`, makes the engine,
  then the word index, the models the level runs, 笔画's order and word buckets once 笔画 was in a field (let go with
  its ranks while another input method types, as Kotlin's `dropStrokes`), English's keys once its data was read.
  `jni_door` carries the doors of every key through plain JNI (onEvent, candidates, offers, inkEnded, tableKeyboard,
  withheld, context, make, glide, ink, inkSent, tableKeys, withheldOf, and the Rust host's sendKey through the engine's
  door), registered when Kotlin's `JniDoor` loads the
  library, answering UniFFI's bytes; the rest go through JNA (`RustEngines.Parts.jni`, on in the app;
  `EngineDoorBenchmark` measures both). `board_door` is the board crate's editing session for the service (engine-binding's
  `RustEditing`), over the same plain JNI: the field reached back through `RustEditing.Port` inside each call, what the
  session tells queued and told after it, a call from inside another refused, a cursor report that comes inside one
  (Android 10 to 13 in the app's own fields, on the stack of the edit) queued by `RustEditing.reported` and answered as
  it ends; a panic there is thrown with its trace and counted with the engine's, and the session's log lines go to
  `CoreLog`. A panic or a payload that does not read in `jni_door` answers `Panic`, counted; `doorStats` counts the doors and the time inside them.
  `voice_door` binds `youmo-voice`'s `VoiceRun` for Android (engine-binding's `RustVoiceRun`): one talk's run behind a
  mutex, the engine's answers through the `VoiceLanguage` callback (the app's `VoiceRunLanguage` over `Engines`),
  the user's words as an `RsVoiceSet` the engine made; samples cross as little-endian bytes (`Samples`, a
  `FloatArray` in Kotlin), and `push` goes through plain JNI (`VoiceDoor`, its first byte 0 for the ops, 1 for an
  error) as every window of sound is pushed; a panic ends the run, every push after it refused. The app's
  `VoiceListener` is its executor: it pushes on one thread, does the model ops (`VoiceModels`; the device's
  `DeviceVoiceModels`, the JVM tests' `FakeRecognizer`) and hands the UI's ops to `VoiceSession` on the main thread.
  `scene` binds `scene` (below) for the app's keyboard, key cells and swipe-fates page, the only builder of their
  scenes (engine-binding's `RustScenes`; Kotlin's `SceneBuilder` stays for the popups and as the tests' oracle,
  `RustScenesTest`): a theme and a layout handed over once each as `ThemeWriter`'s/`LayoutWriter`'s text and read on
  the building thread (a pack's theme as read, with its directory for the paths `ThemePackFiles.drawn` gives its files;
  a key cell's one key as its `KeyAttrs`, which a layout file could not always say) (kept per thread, the last 4 themes and 16 layouts), the env as `EnvJson`, text sizes told in
  batches: a build that met a text `SceneMeasurer` does not know answers the ones it lacked, which Kotlin measures and
  tells before building again (two builds on a new measurer for most boards, ten for the split emoji panel, one
  after; no callback, whose JNA vtable is one class loader's), the `Scene` answered as bytes `SceneBytes` reads into
  the Kotlin classes the painter draws. `bindgen` (`youmo-uniffi-bindgen`) is UniFFI's
  Kotlin generator, a crate apart so Android builds never compile it; it writes the iOS binding's Swift too.
- `pack` (`youmo-pack`): the resource packs. `DataSource` finds the engine's files in a `.youmopack` read in place
  (its STORED entries, by the central directory, read with `pread`; also a pack lying inside a larger file, as a HAP's
  rawfile) or a directory. `manifest`, `ed25519` and `shelf` are ime-core's `PackManifest`, `Ed25519` and
  `PackShelf` ported (a stream's zip read by `youmo-zip`'s `ZipStream` as `ZipInputStream` reads it: STORED and DEFLATED entries, data descriptors, sizes and CRCs checked); the app runs
  `Shelf` through `ffi`'s `RsPackShelf` (engine-binding's `RustPackShelf`), the clock, free space and which engines this
  phone runs answered by `PackPorts`. `Checker::begin` and `Checking::write_to` read a pack file through as an import does and write it
  STORED, to be mapped in place, whatever zip it came as (iOS's `checkPack`; HarmonyOS's `ffi-ohos` `packs` imports through `write_watched`, which tells its progress and can be stopped). `built` has the keys and formats of `app/pack-keys` and `app/packs.properties` (build.rs).
- `zip` (`youmo-zip`): no dependencies past `miniz_oxide`. Zips without seeking: `ZipStream` reads one front to back as
  `ZipInputStream` does (a pack's import); `Strict` reads a backup the same way and also checks the central directory
  against the entries streamed, one to one, counts its `Limits` on the bytes actually read and inflated, and never reads
  file modes; `ZipWriter` writes STORED entries and DEFLATED ones with data descriptors, no zip64, fixed times, the same
  bytes for the same files.
- `backup` (`youmo-backup`): the portable backup every platform writes and reads, files and bytes only (no engine,
  no platform storage). A zip, `youmo-backup.json` first: the writer's platform and version, the replaced items it has
  an editor for (`owns`), each item with a digest over its entries' paths, lengths and sha256. Names are `/`-separated
  NFC (a writer normalizes, a reader refuses), never climbing out, at most 16 segments and 512 bytes, unique once case
  is folded in full and characters nobody sees are dropped (Android's external storage does both); theme and layout ids
  `[a-z0-9_-]{1,64}`. `write` puts the entries in a fixed order, the same files giving the same bytes; `read` hands
  each entry to a `Sink` and refuses the whole file (`Refusal`) for any name, entry or digest not as the manifest says
  and past its limits (2 GB, 50 000 files and directories, 4 MB of names, 1 GB an entry, 4 MB a JSON file, ratio 200 for
  each entry and the whole, looked at as bytes come), counted on the bytes inflated; `write` stores what deflates past
  the ratio. `tests/hostile.rs` measures the memory a hostile file takes.
  `items` is each kind's path in the zip, data root, and replaced or merged. `inspect` reads a backup into
  `.youmo-restore/<token>/staging/` on the volume each item's root is on (the platform says which, not `st_dev`), checks
  the room left (volumes on one partition together, 4 KB for each file and directory besides its bytes), and gives a
  `Preview`: what is restored, cleared (the writer owns it and left it out) and skipped. An item whole by its digest is
  skipped alone, the rest restored: not on this platform, a newer one, one an import would not take (`checks`: themes
  and layouts by `scene` and the import's limits, the learning file's header, text files past 16 MB), a theme or layout
  past the phone's 100. What a skipped item would have replaced is listed (`kept`), and `prepare` drops any step that
  takes it away: the staging lacks it as it lacks an emptied one. On Android a theme's directory is its own name, its id
  elsewhere; an Android backup without an `android/` this app reads is restored by kind. A failure of the phone's is `Refusal::Io`, never a damaged backup. Refused, the phone's data and
  volumes are as they were; a symlink on an item's way in a data root refuses it.
  `export` writes the phone's own: its files read in place, with the settings, input methods, learning and favorites the
  platform hands in. Every carried setting is written, one not stored at its default; a theme setting as
  `pixel#dark`, a built-in pack's id, or `user:<id>`, with `#light`/`#dark` only for a theme of two versions, turned to
  and from the phone's own names by `Caps.themes`. A favorite marked sensitive, any other of its text, the clipboard's
  database and what a theme has no use for are in no backup. What a restore would lack (a name no backup may have, a
  file past its limit, a setting's bad value) is in the `Summary`; with a volume out or a restore half done it refuses.
  The binary `youmo-backup` compares platforms: `dump` prints a backup's settings, learned words with their counts and
  each file's sha256, sorted; `again` restores one on an empty phone of a platform and exports it anew.
  `prepare` lists a restore's steps in a journal, `commit` renames it `COMMITTED.json`, and from there any start's
  `recover` goes on, forward or, given up (`abandon`), back: all new or all old. Each step is renames within its volume
  with a mark (`steps/<i>`, renamed too, so a full disk still notes it): a staged file lost is a failure, never a step
  done. The learning's stash goes to the engine after everything else; an undo reverts the learning last, and cannot be
  given up from there. Given up with a volume out, what is on it waits in `LEFT.json`, in no other restore's way, and is
  taken back by the first `recover` that sees the volume. One given up with its journal and the copy of it unreadable
  leaves the phone as it is and moves what it took the place of to `.youmo-kept/`, which only the user deletes
  (`drop_kept`). What a restore took the place of is the undo's snapshot
  (`.youmo-undo/`), one, seven days. A dictionary is one under any of its file names (`.txt`, `.txt.gz`, `.disable`).
- `typist` (`youmo-typist`): a keyboard's typing for the platforms past Android, shared by HarmonyOS and iOS. `Typist`
  is every input method over `ffi`'s `RustEngine` and the host (keys in; what to delete, commit and show out; the Chinese marks for keys
  the engine leaves, as the host's punctuation's default table, after a digit too), over a `DataSource`. Its user
  directory is locked (`<dir>.lock`, `flock`) while the engine is on it; one that cannot be written at the open (el2
  before the first unlock, an App Group without 完全访问) is not handed to the engine, which learns in memory and says
  `user_dir_ready` once it can be written, to be opened again. `Opener` is the one open-and-retry policy: a pack that
  failed is not tried again until its file changes (dev, inode, size, mtime); a store busy or not to be had opens the
  engine on memory alone (`keeps` false). Messages go to the platform's `Sink` as they come and are kept for `take_logs`.
- `wire` (`youmo-wire`): no dependencies, as it is loaded into every program that takes text. What a desktop text service
  and the engine's process say to each other, over a named pipe or a Unix socket: `message` (the messages and their
  bytes), `link` (a call's deadline, the breaker that leaves every key to the program from the first call that fails
  until a connection made in the background is up, and the numbers that keep a key given up from being typed later).
- `desk` (`youmo-desk`): the engine side of `wire` over one `Typist`: which program's field is typed in, the shortcuts
  (`board`'s), and keys refused for coming late or twice. A text service asks `would_take` first, which changes nothing
  (`Typist::would_take`), then gives the key (`Key`) or, where the answer was no, tells of it (`Seen`), so the shortcuts and
  the host still note what went by. The answer is yes too for a key the program keeps but that first commits or puts away
  what is shown, and then `desk` puts the key's character in itself and calls it taken, as not every program types a key it
  was told is taken. Its tests walk `parity/keys/hardware-keys-in.txt` and random typing against `hardware_key` alone, in
  every input method, with the toggles, the keypad, quick input and settings changed in the middle. A program that is not
  in front cannot take the field from the one that is, and whoever does not hold it is told the mode and nothing else,
  when it greets too (not that the field in front is secret), and a code stops at 256 characters. A field is told of with its kind (`wire`'s `Field`): in a secret one every key is
  the program's, in a private one, in one never told of, and in a program the user is not in, nothing is learned. `Mode`
  sets 中 or 英 from outside the keys, but not while a secret field is typed in. The keys a desktop has of its own are
  `Shortcuts::Shift`'s, each with its repeats and release: Shift+Delete with a candidate highlighted is always taken, as
  it cuts in a program, and forgets what was learned of it; Ctrl+Shift+; opens quick input, whose keys on Android are
  the system's here; Shift+Space with nothing typed turns full width. The words that may follow have no numbers, as a
  digit types itself. A candidate held (`Hold`) has the phone's card of it (`card.rs`, from `typist`'s menu) in the
  candidates' place until a row ends it, Esc or any other key; a program copies by itself, so the rows that copy are
  left out. What is on show has a number (`Shown.page`), counted for each program by itself, which a click gives back:
  one on what is there no more does nothing. `Menu` is the mode's menu by the clock: the input methods, full width, 繁體, Chinese marks; a line of it counts
  only from the program the user is in. `look.rs` gives the candidate window's colours from the theme the settings name,
  by the same cascade as the phone's bar (`scene`'s `BarLook`): the paper is the ground the bar stands on there, the
  highlighted candidate is filled as in Android's window for a hardware keyboard, and colours that cannot be read on it
  are put in place of. `home` is the folder it all lies in (`%LOCALAPPDATA%\Youmo` on Windows): the learning (`engine/`,
  `engine.lock`), the host's files (`host-config/`, `host-data/`), `packs/`, `themes/` (a user's theme each, its
  `theme.xml`), `settings.json`. `packs`: a pack put in as `packs/text.youmopack` is read through and checked, written
  as `text-<digest>.youmopack`, and named in `current` only once an engine opened on it, so a kill or a bad pack leaves
  the one in use; where that one does not open at the start, the one put in is tried, an older one too. `settings`: one
  flat JSON object by the settings schema's keys (`Store::Engine`, `learning.use_habits`, `hardware_switch_shortcuts`,
  the candidate window's direction and font size, the themes) with `input_methods` beside them; a wrong line is left out
  and said, the others hold; `settings-keys.txt` beside it lists every key, what it takes and its default. `home`'s
  tests kill a process that types at a dozen moments and hold the learning to what it was.
- `win/` (its own workspace, for the Win32 and COM calls forbidden here): `tsf-win` is the text service, a DLL Windows
  loads into every program that takes text, with the candidate window; `engine-win` the engine's process, one `Desk`
  behind a named pipe, started by a scheduled task and never by a program it types for. The pipe's name is made up at
  each start and told in the user's registry with the engine's process (`common`'s `place`), where a sandboxed program can
  read it and nothing of low integrity can write it; every end the pipe can have is made at once and used again, so nobody
  else can add one (`listen.rs`). The text service talks to a pipe only if the process at its other end is the one told of,
  its owner is the user and its label no lower than an ordinary program's, and where it may look, if that process's exe is
  the engine of a build beside its own. What goes into a field goes through one `Text` a field: an edit session puts in all
  that is due by then, as the program may put it off (`text.rs`). `win/tools/stage-dev.sh` builds it all, with the engine's
  `log` feature; `install-dev.ps1` registers them, in the test VM alone, and the engine's task looks every minute whether
  it still runs, as a sandboxed or elevated program may not start it (the task's own restart on failure does nothing for a
  killed process).
- What the text service asks Windows and its programs for (`win/tsf-win`): what a field is by its input scopes, read anew
  before each key that may start a code, as a browser has one context for many fields (`scope.rs`: a password's keys never
  leave the program; Chromium marks a private window's fields `IS_PRIVATE`). Where a program refuses to be read at once it is
  read when it lets it be, and till the first time the keys are its own, as it may be a password's; what cannot be read is
  what it was, and teaches nothing where that is not known. A field that turns into another kind keeps the letters typed, and
  no window stays over one whose keys are the program's. The system's open and close switch, which
  Ctrl+Space turns, is 中 and 英, the icon by the clock the same, and each is set from the engine's answer (`open.rs`,
  `mode.rs`). Typing keys are read by the keyboard's layout (`ToUnicodeEx`), the others by their virtual key (`keys.rs`).
  The candidates are told to the program first, and the window is there only where it does not show them itself, as a game
  does (`list.rs`); it is under the code, or with none typed (the words that may follow, a notice) under the cursor. What a program ends stays as letters without the engine's spaces (`spaces.rs`), but not in Chromium,
  which has put them into the page before it says so.
- The candidate window. `board`'s `candidate_window` lays it out from a page, a look and a text measurer, and puts it on
  the screen: under the code with the edges in line, over it where there is no room below or a keyboard is there, kept
  on its side while it is up, never over the line typed. It answers with `scene`'s drawing steps in px and the places
  that can be clicked; Android's and HarmonyOS's windows for a hardware keyboard still lay themselves out. `tsf-win`
  only draws: `page.rs` turns an answer into a page, `window.rs` has the window in its owner's idea of pixels, so a
  program that knows no scaling gets it scaled with itself, `paint.rs` measures with DirectWrite and draws with Direct2D
  in software into a bitmap that is the window's (`UpdateLayeredWindow`, so the corners and shadow are the same on
  Windows 10). The layout is done in the edit session, the drawing after it by a message, and neither where nothing
  changed, as with a key let go. A button acts where it was pressed and let go on the same thing of the same page, and
  the second click of two only on an arrow. A field that never said where its text is has the window at the thread's
  caret or beside the field; one that did and then says nothing is scrolled away, and the window goes.
- For screen readers (`narrator.rs`) the window is a UIA list by Windows' own ids for input methods
  (`IME_Candidate_Window`, `IME_Prediction_Window`), telling as it opens, as the highlighted one changes and as it
  closes; `uiautomationcore.dll` is loaded only once something asks or the program has it. For the keyboard on the
  screen (`touch.rs`): where it is, asked on a thread of its own as the window comes up (the shell takes ms to say), its
  keys that turn pages, and the Chinese layout offered as Windows documents it. That last does not work: Windows 11 24H2
  never asks for it, on an object of its own or on the text service's, and shows its classic layout to any input method
  but its own.
- **Managing.** A settings program asks `desk`'s `Manager` (`manage.rs`) one JSON object a request, `do` naming what: the
  state, the settings (`settings`, `settings.set`), words, phrases, quick input, themes, a pack, a word list, a backup. What
  a file holds is answered first with a `token`, and done only when asked again with it. Reading and writing files that take
  long run on a thread of their own (`Answered::Later`), the engine typing on. Whoever holds the `Desk` hands it the
  settings after each opening. With no pack there is no `Desk`: `Blank` answers the programs then: no key is taken but the
  first letters typed in each in front, which it puts in itself to say why beside them for four seconds, and hands the fields open to the `Desk` that comes. `settings.json` that does not read is never
  written over; a button puts it aside. Keys a newer version or a phone has are kept as they are (Schema `platforms`:
  `windows` for what does something there), and go back in a backup.
- `win/`'s **management door** (`engine-win/src/manage.rs`): a pipe beside the typing one, made up and told in the registry
  the same way, under a key no app container may read. Its list lets in the user alone and its label nothing below medium to
  write or to read; whoever connects must also be in the same session, no sandbox, and exactly `youmo-settings.exe` in the
  engine's own folder. Any other end is closed unanswered. A file is named only by the program's own side: the page can ask for none.
- `win/settings` (`youmo-settings.exe`): Tauri over the system's WebView2, a thin window; it opens no engine and writes no
  user data. The page is `ui/`, plain modules with no build step, served from the exe, with no Tauri permission
  (`capabilities/window.json` is empty) and a CSP of its own files; it calls five commands of `main.rs`: `ask` (passed to the
  door, anything that names a file refused), `file` (Windows' own dialog, then the engine asked with what was picked),
  `system`, `enable`, `languages`. Navigation elsewhere is refused and WebView2's background networking is off. Elevated, it
  starts no engine, which would have its rights, and says to be opened the ordinary way where none runs. Texts: `ui/android.js` is made from Android's `strings.xml` by
  `node win/settings/test/strings.mjs` (run it after a change of either; `strings.test.mjs` holds them together),
  `ui/own.js` has what Android does not say or says of a phone. One program at a time: a second start shows the first, at
  the page it names (`home`, `quick`). 「设置…」 in the menu of 「中」 has the engine start it.
- Kinds of DLL: x64, 32-bit (`i686`, with a registration of its own) and ARM64. Windows on ARM has one registration for
  ARM64 and x64 programs, so there `win/tools/arm64x.py` makes the registered file, an ARM64X one with no code that passes
  on to `youmo_tip_arm64.dll` or `youmo_tip_x64.dll` beside it. The icon is in each DLL, put there by its `build.rs`.
- `engine-win`'s `server.rs` has one thread for the engine. It looks at `settings.json` and for a pack put in after a key or
  a focus with nothing typed, at most once a second, and opens the engine anew only after two seconds without a key: for a
  pack, or for the learning where the one open does not keep it (it then learns in memory): as soon as another process
  lets go of the lock, and every 10 minutes where the lock is free and yet nothing can be written. The
  files Android's APK has beside the pack (emoji, 拆字, OpenCC, 自然码's aux codes, Unicode's names) and the built-in themes'
  packs lie beside `youmo-engine.exe`. Programs' light or dark is read from the registry before what comes with nothing
  typed. The feature `test-key` takes packs signed with the repository's test key: dev builds alone. Windows' rules for
  files that are open: a file is renamed over one that is mapped, but no directory is moved while anything in it is
  open, so there `ffi`'s `MappedFiles` reads the user's tables into memory, and renames go through `os-file`'s, which
  waits out a scanner. **性能档位.** The other platforms choose 自动 by the CPU's name or facts (`settings`'
  `device::Profile`: MIDR, i8mm, dotprod) or fix it (iOS: `HIGH`); for x86-64 `Profile` knows only `MEDIUM`, unread, so
  Windows must not ask it. Windows starts at `HIGH` and times the models as it has opened (`desk`'s `pace`,
  `Typist::time_models`): on the engine's own thread after the warming, on a fixed text with the context read, five
  readings of six characters on the 4M model and two on the 25M, which is what a key the gate sends on costs. A first
  pass brings the models in and is not counted. The limit is **25 ms**: a space after which words that may follow are
  worked out costs up to six passes, and a program waits 150 ms for an answer. The first pass within it ends the timing
  and `HIGH` stays; a pass past 150 ms ends it too, at `MEDIUM`; between them it is timed again, five passes at most (a
  process just started may sit on a small core), and `MEDIUM` if none is within the limit. Keys that wait are answered
  between two passes, and the level changes with no code typed, as the engine drops one then (`Desk::settle`). The
  `MEDIUM` is for this run of the process, said in the log, timed anew at the next start, and only where the level is
  自动, never over the user's own. A core of an i5-1235U's small ones takes 15 ms by VNNI, 21 by AVX2 or SSE4.1 and 95 by
  the scalar loop, so only a CPU without SSE4.1, or one far slower than these, drops.
- `ffi-ios` (`youmo-engine-ios`, `libyoumo_ios.a`): `Typist` and `Opener` exported to Swift by UniFFI (`Keyboard`,
  `Opener`), conversions only. `ios/tools/build.sh` builds the XCFramework, the Swift and the Xcode project (xcodegen,
  `ios/project.yml`). Its `replay` feature (never in the app's libraries) carries youmo-replay: `ios/tools/replay.sh` runs
  `replayCheck` from Swift on this Mac.
  `methods_door.rs` has the user's input methods (`InputMethods`), each one's keyboard, the tap's place and the words to
  remember. `editing.rs` (through `field_door.rs`) is the field behind `UITextDocumentProxy`: what the engine may delete
  there, and English's word, typed into the field letter by letter; its rules are at the top of the file, held by the
  random fields of `editing/typed_fields.rs` and `editing/typed_words.rs` (`YOUMO_FIELD_RUNS=<n>` for more).
  The keyboard's panels (`ios/Keyboard/Panels`: emoji, the whole list of candidates,
  a held candidate's menu, the idle bar, the clipboard) are laid by `KeyboardPanels`; `menu_door.rs` and `panels_door.rs` hand them the
  typist's and the board crate's rules, and the keys' words for VoiceOver. A panel with keys is a board of the scene's:
  `panel_layout` gives the shared layout a slot for its view.
- `board`'s `letter_board`: what the keys of the 14 and 18 keys, the nine keys (pinyin, 双拼, English) and the two zhuyin
  keyboards send, for the platforms past Android; `parity/keys/letter-board.tsv` holds each press, and the app's
  `LetterBoardParityTest` holds Android's keyboards to the same file. HarmonyOS asks it through `ffi-ohos`'s `boards`.
- Whether typing goes on, as the touches need it, is `board::typing::TypingClock` (all three platforms; Android's through
  `RustTypingClock`, iOS's and HarmonyOS's inside `Touches`, told by `typed(composing)`, a letter by `letter(at)` in the
  touches' clock): `typing(now)` (something typed or a letter's report to come, at most `LETTER_WAIT`, 500ms, where none
  comes) gates 笔画筛选, with `page_stroke::Draws::keys` (Android's through the same door), and `key_swipe::guard`, which
  makes a text slot's or a `KeyCommand::edits` command's swipe `Outcome::Swallowed` on a key a stroke starts on; it is
  read at the key's down and kept to its lift (`KeySwipeTouch`). The code emptied (a pick, ⌫ to nothing) ends it at once. `stroke_lift::StrokeLift` turns 笔画筛选灵敏度's stored name into pixels of the pressed key's height
  (0.32 / 0.48 / 0.8, clamped 16–64dp); `key_swipe::has_stroke_command` (a swipe down, or left or right while on, set to a text or command) is 只从没有下滑命令的键起笔's test, asked at a
  stroke's down (`board_touch::Port::key_only`). These (the guard, the key-height lift, the plain keys, a held quick stroke's flush and its tap only where its key
  still is) have no Kotlin oracle: ime-core's `GlideInputTouch` and `KeySwipe` keep the 0.7.2 rules, so replay and parity do not see
  them; the board crate's tests and the app's JVM UAT do.
- The keys' touches past Android are one state machine, `board::key_touches::Touches` (scripted fingers in its tests), with
  `popup_open` for the open long press: HarmonyOS's `ffi-ohos/touch_door.rs` and iOS's `ffi-ios/touch_door.rs` are its doors.
  One call per touch event; it answers the time to wake it, and what there is to do is fetched only where there is something.
  A platform names the commands it does (`DONE`): a swipe of any other does nothing, and `key_slots` draws no mark for
  it. iOS's `KeyFingers` hands UIKit's fingers to it, `SceneTouches` shows and does the answers, `FieldGestures` is what
  the space's slide, ⌫'s swipes and the commands do through a document proxy; `ffi-ios/clears.rs` keeps 清除's text for
  恢复. Rust's own time windows on iOS (the field's `editing.rs` windows, `WordOffers`) read the clock the keyboard gives
  `clock_door::key_clock` (`KeyClock.now`, a test's virtual one in the harness), through board's `ForwardClock` so a
  test's clock starting again never stops them. HarmonyOS's field (`ffi-ohos` `Editing`) reads its own
  `clock_door::now_ms`, the same way through `ForwardClock`: the process's clock, or the time ArkTS gives through
  `keyClockAt` (per thread; only the harness's `VirtualClock` gives one, N-API having no call back into ArkTS there).
- `ffi-ohos` (`youmo-engine-ohos`, `libyoumo_ohos.so`): the same for HarmonyOS through N-API (`Opener`, `Engine`),
  conversions and the hilog `Sink` only, compiled for the ohos target alone; `packs` imports the text pack into the data
  group and tells the keyboard whether the one there works (`packState`).
  `harmony/tools/build-so.sh` builds it into
  the ArkTS project `harmony/` (its README).
- `voice-ohos` (`youmo-voice-ohos`, `libyoumo_voice.so`): voice input's library for HarmonyOS, apart so that a keyboard
  without voice never loads it; sherpa-onnx's C door, Fun-ASR's runtime and onnxruntime linked in, none of their symbols
  exported (`harmony/tools/build-voice.sh`). Empty on the host.
- `kept` (`youmo-kept`): the quick phrases (`phrases`, Android's files) and the clipboard's items (`clips`) where the app
  and the keyboard are two processes, for `ffi-ios` and `ffi-ohos` (their `kept_door`s): one lock file a directory, held
  for a change alone on iOS, nothing written over what did not read. A restore leaves a backup's favourites beside the
  clips (`TO_MERGE`); the next read takes them in under the lock, the newest first while there is room (2 MB of text on
  iOS), and counts those left out for the app's page. `panel`: 快速输入 opened with the files as they are,
  the clipboard's 切词 and search by the engine's words and readings.
- The backup in all three bindings is one source, `backup/door/`: `door.rs` (the types and `Door`, conversions only)
  compiled into each, `uniffi.rs` (`Backups` for Kotlin and Swift) into `ffi` and `ffi-ios`; `ffi-ohos/src/backups.rs` is
  ArkTS's. Each runs the same turn (a restore killed before the platform's steps, done at the next start, written
  again, undone) and writes byte for byte what `youmo-backup again` does: `RustBackupsTest`,
  `ios/tools/backup-test.sh` (on a Mac, no simulator), `ffi-ohos/tests/backup.rs` (the conversions, without N-API).

  Gradle always builds them (cargo and cargo-ndk needed; `-Pyoumo.rustEngine` is refused):
  `:lib:engine-binding` (the generated Kotlin, `cargoHostFfi`, `uniffiBindings`), the app's
  `cargoNdkDebug`/`cargoNdkBenchmark`/`cargoNdkRelease` (cargo profiles `android-dev`, `android-bench`, `release`; the
  `debug-seams` feature, the slowed writes, in the first two only) into each build's jniLibs for its ABIs, R8's keep
  rules for JNA and the generated classes (`proguard-rules.pro`), and `check<Variant>EngineLibs`, which fails an
  assemble whose APK lacks `libyoumo_engine_ffi.so` or `libjnidispatch.so` for an ABI or has a `PT_LOAD` aligned
  below 16 KB (the ELF headers read: legacy packaging compresses the .so, which `zipalign -P 16` skips). The app's
  JVM tests type on it (`-Pyoumo.engine=kotlin` for Kotlin's in `tinyEngineSide`); `EngineBridge` makes it through
  `RustEngineSetup` under Robolectric too, with JNA's doors alone (`jni` off: a library file's JNI natives bind in one class
  loader a JVM, and Robolectric has one a sandbox; `RustEditing`, which holds no engine, runs there on a copy of the file).
- `replay` (`youmo-replay`): the scripts of six layers replayed from a library — `engine` (EngineDump), `host`
  (HostDump, the app's module files around a `HostCore`), `scene` (`> shot <facade/shots.json shot>` → SceneText), and the board crate's `editing`, `touch` and `bar` (`parity/editing`,
  `touch`, `bar`, some of `keys` and `panels`; they are not in `cargo test -p youmo-board`) — so
  every binding's test build runs the same ones. `check(root)` runs every case against its golden file (`parity/engine`,
  `parity/host` and the board's, keyboard-scene's snapshots) and reports a line a case with its FNV-64 and a last line
  `replay <n> cases, <m> failed`; a platform's test asserts 0. Beside the core's cases it plays the binding's own doors
  (`doors`: `editing`, `pairs`, `touch`, `bar`), whose answers are Android's: `parity/doors` (recorded by `RustReplayTest`
  from Kotlin's session), the app's `.board` recordings and its candidate frames. A binding answers through
  `Doors::play`; one it lacks is reported `NOT CONNECTED` and named in the last line, which the platform's test asserts
  whole. HarmonyOS plays `editing`, `pairs`, `touch` and `bar` (`ffi-ohos/src/replay_doors.rs`), iOS `editing`, `pairs` and
  `touch` (`ffi-ios/src/replay_doors.rs`); Android's are called from Kotlin and
  held there (`RustReplayTest`, `BoardReplayTest`, `CandidateFramesParityTest`). `root` is laid out as the repository (`FILES` lists what
  it reads, for a device without a checkout). Where it runs: `cargo test` (CI's x86_64 core job and the arm64 one), the
  JVM's `RustReplayTest` (`verifyCore`), Swift's `ios/tools/replay.sh` (CI's `swift_replay.yml` on a hosted Mac, when what
  the replay reads changes); HarmonyOS's N-API has no host build, so its replay is checked on an emulator or phone, not in CI.
- `ffi-web` (`youmo-engine-web`): the Scene for the theme maker's page as a wasm module (specs/testing.md, the engine in
  the page); `skin/`, which must unwind, is left out of a wasm build.
- `scene` (`youmo-scene`): the keyboard's drawing engine, `lib/keyboard-scene` ported item for item
  (dev/design/xplat.md §3); `SceneText` byte for byte as Kotlin's on the snapshots.
- `cli` (`youmo-engine`): `dump` and `bench` over a real data file; `engine-dump` over a directory of scripts too (the
  UAT cases'); `table-dump`, `stroke-dump`,
  `english-dump`, `english-session-dump`, `phrase-dump`, `reading-dump`, `session-dump`, `stroke-session-dump`,
  `table-session-dump`, `glide-session-dump`, `handwriting-session-dump` and `engine-dump`, in the formats of ime-eval's commands of those names; `english-bench`; `rerank-dump` over a real
  sentence model; `user-dump` (a log and a
  script, in UserParityTest's lines), `dict-compile` (libime sources into a `.ymd`) and `voice-post` (recorded
  clips typed through `youmo-voice`, for `ime-eval voice-post --engine rust`).
- `parity`: the golden files.
