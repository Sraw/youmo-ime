# The engine in Rust

The input engine is Rust's, [`lib/engine-rs`](../lib/engine-rs), so that one engine serves every platform the
keyboard goes to: Android, iOS, HarmonyOS, the theme maker's page, and the desktops to come. It is the only one: the
Kotlin engine it was ported from is gone (the tag `v0.7.3` is the last with it). This page says what is in the crate and
what stays outside, where the boundary is, and how its answers are held.

## What is the engine's, what stays outside

What decides text is the crate's: the data files' readers, segmenting and decoding, user words and learning, the
sessions, the other input methods, the reranker, voice's text, the fcitx host. Beside it there, each a crate:
the board's editing, the Scene, the packs' shelf, the settings' rules ([The crates](#the-crate)).

What stays on each platform:

- **The UI and the input method service**: `app` on Android; each platform its own (an iOS keyboard
  extension, an ArkTS input method, an fcitx5 addon, a TSF text service).
- **Recognizers**: sherpa-onnx, Fun-ASR, onnxruntime handwriting stay native libraries the platform
  loads; their results reach the engine as a payload. The microphone, silero and the polish tagger too, run by each
  platform's executor of `youmo-voice`'s ops, and the UI's state (`VoiceCardStatus`, `VoiceTap` and the rest).
- **In Kotlin on Android, though the crates have it too**: `input/`'s gestures and key policy where no door
  carries them, `lib/keyboard-scene`'s cascade for the app's own views, its keys' names and default lists and the pet's machine,
  `FunEngine`'s cores, the merged dictionaries' upkeep (`PinyinDictManager`), the settings'
  files. ime-core's `engine/` and `host/` hold only the plain values that pass through the doors, and these.
- **HarmonyOS's voice** asks for QoS `USER_INTERACTIVE` (`VoiceBusy`, `voice_user_waits`) on the talk's and the
  load's threads, Fun's thread and its pool around each call (`fa_on_threads`), and onnxruntime's pool threads as
  they start (`YoumoSherpaOnThreadStart`), with no hint session nor cores picked; each goes back to the default when
  its work ends (onnxruntime's pool only with its models), so an idle keyboard holds no big core. A level that does
  not take (the emulator) changes nothing. On a Mate X8 the keyboard process's threads at their default, or at
  `USER_INITIATED`, ran on the small cores: a long talk's text 9.9 s after the lift against the App's 0.7 s, its
  model loaded in 7–9 s; on four threads with every voice thread at `USER_INTERACTIVE`, 0.6 s and 0.8 s, as the
  App's; on one thread so raised, what ships (the cloud phone's 测速, the keyboard's 新 row), 0.7 s from the lift to
  the text and the model loaded in 0.8 s. Every model
  there runs on one thread (ffi-ohos `voice_models::THREADS`, `harmony/ink/ink.cpp`), where Android's recognizers
  have three and its tagger and handwriting two: in the App one, two and four threads took 0.7, 1.2 and 0.7 s, and
  one has no helper threads to wake or keep raised, so it costs the least power; a helper thread starts with no QoS,
  which only itself can set. The last talk's `qos` is the loading thread's, read as the models were loaded. Fun-ASR's calibration is kept by that count too, so what three
  threads taught is not read. Its talk's numbers (`voice talk:`, `voice timing:`, `voice capture:`, `voice load:`,
  `fun cpu:`, `voice threads:`: the cores allowed, their clocks, the QoS the thread got) are public in hilog, as
  Android's `voice talk:` is in every build; a talk's length and its stop to the text are ArkTS's `voice: spoke`.
  For a phone with no hdc the same is on 关于 → 诊断, to screenshot: the last talk (ffi-ohos
  `voice_watch`: the time after the lift by stage, each decode's wall time against its threads' CPU time, cores and
  clocks, read before and after a decode with nothing running beside it; the keyboard leaves it in the data group,
  `voice-last.txt`) and 测速 (`voice_models::speed`: a bundled recording through the pack in use and plain work on 1 to
  4 threads, then on 2 and 3 whose helpers ask for the QoS too, through `YoumoSherpaOnThreadStart` and
  `fa_on_threads`; in the App and, asked by a common event, in the keyboard).
  A process holds a talk's models or 测速's, never both (`voice_room::Room`): a measurement waits till the kept ones are
  torn down, which its asking brings about; a talk's begin stops it, the microphone open at once and the models loaded
  when the one under way is out, which an enhanced decode is within moments (`fa_abort`, also past 15 s) and the rest of
  a run in seconds, its load being the one part nothing cuts short. That wait is not the recognizer's time
  (`VoiceEvent::Waiting` till `Placed`, pushed by HarmonyOS alone): the 15 s give-up and the enhanced voice's release
  count from the room being the talk's; a room not had 120 s after the stop is given up as no model. The page asks every
  two seconds while it waits, and the keyboard stops between runs once that is silent or the keyboard is hidden
  (`SpeedDesk`).
- **HarmonyOS's microphone** (`ime/Voice.ets`; the talk is `VoiceRun` as on Android). A press asks in this order, the first
  that fails said on the notice bar: a password field (silent), the voice pack (去导入 opens the home page), 完整模式 (in basic
  mode the system lets no input method record), the microphone's permission (never asked by the keyboard: 去允许 opens the
  app's home page), the models. The space's hold is the talk's only with a pack ready and outside a password, as
  Android's. 说话时暂停播放 is an audio session (`CONCURRENCY_PAUSE_OTHERS`), let go as the microphone closes; its calls run one
  after another (`sessionCalls`), as a deactivation run before its activation ends leaves other apps paused. An interrupt
  that pauses or stops the capturer (a call, an alarm) is `interrupted`. With text selected nothing is composed in the field
  (a preview would replace it, gone though the talk is cancelled): the layer alone shows what is heard. Another pack is
  taken up at the next field after a talk, the old one's models let go and its generation swept then.
- **A talk ended while its models load** (both platforms, `VoiceRun`'s): the run notes how much of the sound was heard
  as `Loaded` came after `Loading` (`waited`). A tap (`UserTypeShown`) with the models not in, or with that much not
  recognized yet (`unheard`), stops as a lift does: 识别中…, the backlog recognized, then typed. No models 15 s after the
  stop: `NoModel`. Models at hand that came late all the same (the engine busy: no `Loading`) count so from a backlog of
  `BACKLOG`. A phone hot, saving power or slowed counts the same (`FunTalk::unshown`): part by part, what is said shows
  only as its part ends, whenever the models came. Speech under 250 ms at the tap counts too, though it may be a noise:
  the end takes it for a part, and it may be a word. The field left before any of it could be typed, a voice heard (`VoiceQuiet::voice`): nothing typed,
  `FieldLeft`, said above the next field's keyboard within 5 minutes (`EngineNotices.toldUntilSeen(keptMs =)`;
  HarmonyOS's `Typing.tellAtNext`, which keeps no other word). Part of it typed, the rest is lost without a word. Android's views made anew over the same field
  (`InputEnd.REMADE`) end the talk too and say only that it was not typed.
  HarmonyOS ends the talk at the next field's `inputStart` too (within a window no `inputStop` comes), and says the same
  where the text came to a field already gone (Home closes the field's connection and tells nothing: the insert fails), or only
  the layer showed it, the field taking no preview.

## The boundary

Coarse calls, data passed by value, the engine on one thread (the host's thread).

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
  and imports). `RustEngines` (`lib/engine-binding`) implements it over the binding, and `EngineUnavailable` stands in
  where the library did not load, every call throwing its `EngineUnavailableException`; the app holds an `EngineDoors`
  and never knows which. What the binding throws comes out as `DataFormatException`, `IOException` or the pack's own exception. Values the app keeps past the call or reads on other
  threads cross by value, made with ime-core's public factories: `VoiceHomophones.of(words, own, chars, added)`
  (used on the decoder thread and after the engine restarts), `RareGrid.of(...)` (the settings page; `RareCells` sorts and searches it), and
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
  0.7.1's engine and this one read and write the same files. Closing the engine waits (5 s) for its own
  writes of the user's data, log compactions and backups (`awaitWrites`), not warm-ups or reads ahead; writes that
  outlast it are waited for by the next one made (30 s), so two engines never write one file. A close on the main
  thread leaves its 5 s to the next make (specs/architecture.md, threads). A close that throws is waited for all the
  same, and the bridge drops the engine.
  The settings pages that read the user's files by the library (common words, custom and quick phrases, rare characters)
  turn the `LinkageError` into an `IOException` (`withEngineLibrary`, app `core/EngineMissing.kt`): they say the engine did
  not load and are left.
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
  - *Threads*: its own (`engine-bg` for compactions and backups, `engine-learn` for what typing learns, `engine-warm` for tables' warm-ups, `engine-open`
    for pinyin's data at the start, `engine-model` for the small sentence model where the start's settings run it); a commit's reading ahead is left to the platform, which calls
    `readAhead(budget)` between keys.
  - On **iOS** the same: `shows` asks CTFont for the glyph, `open` hands a file handle's descriptor from the app's
    container. A desktop's (not here yet) answers `shows` from its fonts, or says yes to all, and `open` with
    `open(2)` on the data directory.
- **Work off the keys** (`BackgroundWork`, `runtime/background.rs`: log compactions, automatic backups): the owner drives
  it. `Engines` takes a `store::Executor`; `runtime::background::Queued` is one that queues the work and runs it
  when the owner calls `run()`, on whatever thread it picks, `busy()` being UAT's idle signal; with none the work
  runs in place, as the dumps do. So no answer hangs on a thread's
  timing, and the golden scripts see each step's files as they are. The warm-up (`Engines.warm_up`, making
  ahead what the first keys would) changes no answer; the binding's `warmUp` door does it a piece at a time on the
  host thread between keys (`RustEngines.warmUp`; *The crate*, `ffi`).
- **`learn.log` is written off the keys** (`LogOptions::writer`, a `store::Writer`; none: in place, as the dumps and golden
  files do). What typing learns (commits, runs, words made the user's, Backspace's undo) goes in its order to `engine-learn`,
  which does all of `RecordStore::append`, a finished fold's putting in place and its fsync too. The key takes it as written;
  one refused later is told (`unkept`) from that thread. **The file and what it lacks are the whole history**: what the
  disk refuses waits in its order (`Missed`), and no later record is written before it, else a replay would apply an act to
  a state it was not made on. It is written before the next write, at the next field (`LearnLog::retry`) and at a close. At
  most 1 MB waits, typing's alone: past it what is typed is in the state alone (`Missed::lost`; `saving` is false), while
  what is typed once there is room again is written as ever, but for the undo of such a commit, which the file would take
  for another's. They are written by a snapshot of the whole state (`LearnLog::catch_up`) as the keyboard goes away, before an
  act or a rewrite, and at a close, where one is made for what was typed since though another is on its way (each counts only
  what it has, `Snapshot::caught`); one that fails (it needs room for a second copy) is tried again after 5 minutes. The
  state is copied where it is asked for, and encoded and written by the writer. It is
  cut then, as a restore's: no commit before it is taken back, and 清掉最近 reaches back to it at
  most, saying from when (`learning_cleared_from`, `RecentCleared`). The panels' 最近 are kept by each shell, which takes
  from them what was used since the same minute (`from_minute`: Android's `recentsSince`, HarmonyOS's `SymbolStore.clear`,
  the iPhone's `RecentStore.clear` and `RecentSymbols.clear`; one kept without a time stays). Till it
  is written a rewrite but 清掉最近 fails, as it would lose them. A file with records another store wrote since it was read
  (`RecordStore::has_others`) gets none, till the engine starts anew: the
  snapshot would not have them. What is in the state alone is lost then, and the log says so; what is typed after is
  written as ever. An import, an export's learned words, and what is done
  only if kept (`only_kept`) never wait: refused, it is not done. An act of the user's, a rewrite (clear, restore, an act taken back), a backup's read (the file and
  what waits, `Opened::history`) and a log opened again wait for that thread first (`LearnLog::settle`, 5 s), then go on in
  place; past it they fail as on a disk that refuses. A rewrite that leaves the file's own bytes as they are only changes what
  waits, so it needs no disk. The keyboard's going away waits 300 ms (`HIDE_WAIT`), a close
  goes behind what waits, if anything does, and `awaitWrites` waits for it. A killed process loses what was typed since a write the disk has
  not answered; before, the key waited for that write. On iOS `StoreLock::let_go` first gives up what no write
  has begun, so nothing goes to the file once the lock is gone; a write under way keeps the lock, as an engine not closed does.
  HarmonyOS does not let go: its close waits 2 s, then the lock is kept until the writes end (`keep_until`).
- **An engine given up on cannot change the next one's log.** A compaction in the background is written to a file of its
  store's own (`learn.log.<process>-<store>.compacting`), so one still writing, after its lock was let go of too, reaches no
  other's; opening a log deletes any left. It is put in place on `engine-learn`, or on the host thread before a close returns, and
  `let_go` keeps the lock till both are done: a process suspended between the last check and the rename still has it. In one process
  (Android's `EngineSlot` makes the next engine after 35 s whatever the last one still writes) opening a log takes its
  `Claim` from the store before, which holds it from that check over the rename and over a cut: the opening waits for
  a rename begun, and after it the earlier store appends, cuts and renames no more. The one record it was then writing is told as
  not kept; if it did reach the log, the next store finds it there (longer than it left it), and drops a compaction begun
  without it.
- **Errors**: a data file that does not fit is a `Result`, shown as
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
  layer before it ships; napi-ohos for
  HarmonyOS (rustc's ohos targets), each exported function with `catch_unwind` (`ffi-ohos/tests/caught.rs` fails without
  it) and declared by hand in `index.d.ts`, held to the exports by `python3 harmony/tools/test_doors.py`, which compares
  names, members and fields but not arguments; wasm for the web makers (`ffi-web`). The desktops' C ABI is not here yet. Android gets a `.so` per built ABI from cargo-ndk: arm64-v8a by default,
  x86_64 too where `-PbuildABI` asks for it (CI's emulator jobs).
- **Mapped data**: the core borrows `&[u8]` (`PinyinData<'a>`); the binding crate owns the mmap and the
  data together (self_cell), so the core has no `unsafe`.

**What the fonts lack.** Emoji, symbols (符号候选) and 拆字's rare characters the device cannot draw are no candidates. Android's
engine asks its font as it lists one (`EngineListener::shows`) and keeps the answer (`EngineAssets`). On the iPhone and HarmonyOS
a test of a font is too slow for a key, so the shell tests all there is ahead (`youmo-typist`'s `Fonts::asks`: every emoji
and every character the data can give) and tells what is lacking (`Fonts::lack`), which `PackListener::shows` answers by;
until told, everything shows. It is done once for a system, its font and an app's version, then kept: `FontGaps.swift` on another thread,
`FontGaps.ets` a piece at a time while nothing is typed (its engine and its text layout are on the page's thread). An emoji
is tested whole, for one the font cannot join (`EmojiShows`), a character alone (`SystemFonts.lacking`, `undrawnFound`). New data
with characters of its own must be in `Fonts::asks`, or its boxes come back. Tests: `typist/src/fonts/tests.rs`,
`BarUatHarnessTests.testWhatNoFontDrawsIsNoCandidate`, `harmony/entry/src/test/FontGaps.test.ets`.

## Rules

- **The same answers to the bit.** Float operations keep their order (Java's `Math.min` included, see
  `java_min0`), as do the tie-breaks: on every platform and machine, so a golden file holds them all.
- **The same files.** Data files keep their versions and layouts; files the engine writes (`learn.log`,
  user dictionaries) are read as earlier versions wrote them.
- **Safe Rust in `core`** (`unsafe_code = "forbid"`): bounds are checked as data opens, then reads index
  slices. The CLI and the binding crates may map files; SIMD lives in `kernel`.
- **Names.** Many items say which Kotlin class they were ported from; it is at the tag `v0.7.3`, or still in ime-core
  where Android runs its own.

## Holding its answers

1. **Golden files** (`lib/engine-rs/parity/`): a small made-up `pinyin.data` and the decoder's
   candidates over it: full pinyin with typos on and off, each decoding feature (`features.tsv`), the five
   双拼 schemes (with 简拼 off and the unpaired slips under each pair of switches, taps placed), the grouped
   keyboards and 注音 (`keyed.tsv`), and 双拼 on grouped keys. `cargo test` holds the engine to
   them, so a change fails in CI; they began as the Kotlin engine's answers. Learning likewise
   (`parity/learn/`): made-up `learn.log`s of every record (a snapshot first in half of
   them, a later build's records among them) and, after each record replayed, the state's snapshot bytes,
   what changed, the rows an undo restores and the versions. The log's file (`parity/learn-log/`): sessions of user acts on a `LearnLog` under a made-up clock (commits, takings back,
   pins, English, imports, reopens, clears, the clock set back and the zone moved, records too long to keep),
   each act's arguments carried as a record's bytes, and after each act the file's length and CRC, the state
   and its versions; the daily and size folds happen as on a phone, then folds of the last file at a range of
   cuts. `core/tests/record_store.rs` has the store's cases (torn and garbled logs, files kept aside,
   compactions in the background, a full disk). The user model (`parity/user/`): made-up
   `learn.log`s and scripts of what the app does between their records (counts applied, the model attached anew,
   words listed, blocked and held, priors, 双拼), with the model's state and the decoder's candidates and
   completions over it; words as text (libime lines, word packs, likeliest readings, a typed
   history's rows); merged dictionaries both ways (the compiler's bytes of made-up
   sources, and what the reader reads in them). The table session
  (`parity/table-session/`): on four made-up tables laid out as 五笔, 仓颉, 二笔 and 自然码 (`parity/table/`), with the decoder's fixture as word model and
   pinyin, a typist driving a live session through scenes of settings (auto-commit and empty codes, wildcards,
   end and label keys, pages of three, space picks, habits off and on, the 拼 key and the lookup,
   shared and merged words, held characters, slips, the sentence picker), and after
   every step the snapshot, with asks of candidates, offers, why, readings, rereads, hand-backs and the
   user's words and the log's state between scenes. 笔画 (`parity/stroke/`): the stroke index, the words by
   strokes, the lookup's and `StrokeFilter`'s lists, and the ranking after the text before. The 笔画 sessions
   (`parity/stroke-session/`, over `parity/stroke/`'s data): scripts typed into
   `StrokeSession`, `StrokeFilter` over it and `StrokeLookup` over a stand-in pinyin, each step chosen from
   what the last one showed: strokes typed by letter and screen key, `*` and 分词, pages,
   picks, digits, space and other keys, Backspace, CommitRaw, 联想 after a commit,
   contexts, pins, forgets and blocks taken back, under each setting; each snapshot and the answers to every
   question (`why`, `looked_up`, `readingOf`, `block_scope`, the record's uses, pins and blocks). Phrases
   (`parity/phrase/`): made-up 拆字, emoji, custom phrases, common words and
   `charinfo.data`, and each lookup's answers: characters' entries, 拆字 on letters, in each 双拼 scheme and on
   grouped keys (`KeyedParts`, weighed by a made-up `pinyin.data`), custom phrases offered, placed, pinned and
   removed with their variables at set clocks, common words typed, keyed and read, emoji searched and placed
   beside candidates with the characters spelled by parts. Readings (`parity/reading/`): a
   made-up `pinyin.data` with tones and each source's readings, `charinfo.data` and `stroke.data`, and
   candidates' readings in pinyin and zhuyin (by text, by the session's words, a character's all, a held one's
   line, hints), a character's readings ordered by the text before it, the character and word cards, tone
   marks parsed and written, and the tone table's and examples' answers. English
   (`parity/english/`): a made-up `english.data` and a script of keys, text before, touches
   and asks (autocorrection, as a name, predictions) under `@` settings, typed, on the nine keys and glided; each
   suggestion's word, id, and score and cost as float bits. The English session (`parity/english-session/`): scripts over the same data in the session format: the
   corrections' rules one at a time, taken back by Backspace or from the context, the session's own space moved by
   punctuation and quotes, addresses, capitals, pages, picks and the cursor; random typists under each setting; the
   nine keys on two layouts; glides; and the user's words learned, added, restored, forgotten and blocked over days,
   with every snapshot and answer. The sentence reranker (`parity/rerank/`): two made-up models (int8 and float matrices, odd vocabularies), `exp_f`, `log_f`, `gelu_f`,
   `log_sum_f` and `quantize` on edge and random values, files that do not load with the reason the reader gives,
   and a script of scorers (rooms, kept-step limits, reading ahead), rerankers and gated pickers with each score's
   bits and each pick. Habits (`parity/habits/`): sessions of
   acts through a `LogHabits` over an in-memory log (commits whose rows `commit_rows` and `keyed_rows` make from
   generated picks, pins, forgets, per-code blocks, undos, imports, the clock and zone moved, learning failed), and
   after each act every query over a sample of codes and words, `habit_ranker`'s `rank` and `rest` under every flag,
   and the calendar; `LastWord` over made-up texts (Han runs, letters, URLs, mails, domains, spaces, surrogates; split,
   own words and simplified or not); `Simplifier` over the app's OpenCC tables, each of their characters, mixed
   texts and `with_traditional`. The user's controls (`parity/learn-control/`): typing on a
   log file with a `LearningControl` attached, long-press acts made undoable and taken back, 清掉最近 over each span,
   清空学到的 in part and whole, the older builds' files made, set aside by a killed clear and dropped; after each act
   the file's length and CRC, the state and which files are there.
   Handwriting (`parity/handwriting/`): a made-up `pinyin.data` (polyphones, words at two
   readings, characters only the model has, some outside the BMP) and scripts of recognizer readings, tied scores
   among them, decoded one decoder at a time, so each line builds on the searches before it (characters written in
   turn, rewritten, taken back), in contexts, under other ink weights, alternatives and beams, held characters, the
   user's words (their readings and counts, blocked, imported only, merged, coarse), blocks met before and after
   the search is forgotten; each sentence's text, score bits and words with their readings, and where the decode
   started anew. `ink.tsv`, recorded from the Kotlin features before they went, holds `features.rs` to them: rasters, images and paths of made-up ink, thinning, planes,
   resampling, and `Math.atan2` and `Math.hypot` on edge and random values. `recognizer.tsv`
  : made-up scores of the two models (ties, infinities, NaN, some missing) as the characters
   `InkRecognizer` reads from them, in order with their score bits. Learning's backups (`parity/learn-backup/`): long-press menus' rows, ops and reasons over every tier, then typing with automatic
   backups, every `BackupOp`, restores of this and other installs' backups (an older build's, a later build's, a bare
   log, an export, garbled and torn ones), 退回恢复前, clears, restore stashes taken or resumed, install ids and the
   lexicon page's lists; after each act the log's length and CRC, the state, the lists and every file with its CRC.
   Not in those scripts (the user's words kept where the disk or a read failed): a restore or 退回恢复前 the disk took only part of leaves `before-restore.unsaved` by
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
   Sessions (`parity/session/`): scripts of `Action`s in a format of their own over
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
   dumps share the format. The log's changes reach the Rust session's model at its next read (`UserSide::sync`):
   each is applied in turn against the state it left (the
   log's `changing` hook copies that state, the whole of it, when another record follows before the sync), and every read
   syncs first. A copy of 10,000 rows is 9 MB, so what writes several records in one action syncs between them (a run's
   words, `TableSession::learn_word`) or makes them one change (commits deleted together, `LearnLog::undo_all`);
   `UserSide::states_copied` counts the copies. `HabitCounts`'s random test holds an undo to all counted anew.
   `core/tests/user_side.rs` holds a step of several records (commits
   taken back and committed again, pins, forgets) to the same records synced one by one.
   生僻字屏蔽 (`parity/user/rare*`): a made-up `pinyin.data` and character levels, the grid's
   rows and the choice's changes over scripts of levels and picks. Word lists (`parity/user-imports/`): the JVM's
   charsets as word lists read them (UTF-8, GB18030, UTF-16 leniently and strictly over every
   one- and two-byte sequence and telling longer ones, a strict reader's lines about its buffers); made-up files of
   every layout, charset and flaw through `DictionaryFormat`'s analysis (with its guesses and progress),
   `word_list_files` and `WordLists`' line readers, and the lists' files changed op by op;
   other input methods' files: ime-core's zstd frames and libime's 电报码 table, libime
   pinyin dictionaries (the fixtures and generated tries in `tries.bin`) and uat's Sogou `.scel` files, each whole,
   cut and with bytes set, as what they unpack to or the error's message, and list lines' counts.
   Glide on a Chinese input method (`parity/glide-session/`): `GlideSession` over a
   stand-in input method both engines have (`StandInSession`, `stand_in`), so the session is held alone; glides
   simulated over the fixture's words in full pinyin and 自然码 and over the 五笔 and 仓颉
   golden tables' codes, read by the real `PinyinGlide` and `TableGlide` over the user's model, or carrying made-up
   readings; then picks (of the other readings' words too), the space, pages, keys and letters, taking back,
   blocking another reading, held-back words, every setting, and picks learned, undone and blocked between glides,
   each glide's readings with score bits. Handwriting (`parity/handwriting-session/`): `HandwritingSession` alone and under an `InkOver` over the stand-in, on the
   handwriting goldens' `pinyin.data`, the recognizer's readings made up: pieces written in turn, rewritten, taken
   back, held and read late, picks, keys, the host's field with its end deleted (retyping), contexts, predictions,
   forgets, blocks and pins, undos and unblocks, a sentence picker, held and coarse characters, every setting.
   What the stand-in and the hooks were told follows each step.
   The engine behind its doors (`parity/engine/`): `Engines`
   on `fixture.data` with made-up emoji and 拆字 files, the English fixture, the 笔画 goldens' `stroke.data` and the
   table goldens' four tables (五笔 four times, as 五笔 and 五笔拼音, 86 and 98),
   learning into a log under a script's clocks, driven as the host drives it: `EngineHost.event` with the addon's
   event numbers and the private-use codes of the grouped keyboards (through `KeyboardPair`), settings and field
   contexts, `candidates` and `offers`; the management door's `LearningOp`s on what is shown (long-press menus,
   pins, deletes, blocks, 不联想, reports, undo, overview and lists, removals, 清掉最近, 清空学到的, the habits switch)
   and the user's words added, blocked and listed with their counts; glides (`g`) and the handwriting pad's readings
   (`i`) as the keyboard hands them in. Cases: full pinyin with 拆字, 候选词注音,
   fuzzy pairs and habits off and on; the 14, 18 and nine keys, a layout's own and 注音's nine through the pair;
   three 双拼 schemes as hardware keys and on the 18 keys; the nine keys alone and 注音; English and back; 笔画查字 by
   full pinyin's u and 双拼's capital U; 笔画 on its keyboard (its order and offers off, habits off) and 笔画筛选's
   strokes after pinyin, the nine keys and 五笔; the five tables with codes cut short, glided and looked up, their settings, `sameCodes` across them with
   words added, `tableKeys` and `tableKeyboard`, their order reset; glides on full pinyin, the nine keys, 双拼,
   English and 五笔, and the pad's readings over pinyin, the nine keys, English, 五笔 and 笔画; 往后排 from the
   keyboard and the door with keys sent with the text shown, on pinyin, the nine keys, 双拼 with taps placed (简拼 off
   and the unpaired slips), 五笔, 仓颉, 五笔 98 on and off and 笔画. After each event the snapshot, the first page's candidates and their
   readings; each answer of the management door. `core/tests/engine_parity.rs` holds the Rust `Engines` to them.
   The pinyin decoders over one user model share their look-ahead (`DecoderExtensions`): made by the first decoder to look ahead, with the scores then, kept for sessions made later
   and dropped when the user's words change, or with a setting once something was learned.
   The management beyond typing (`parity/engine-ops/`, the same dump with
   the same lines): hand-written scripts over `fixture.data`, `parity/rerank/`'s two models as the
   sentence models and `parity/user/`'s character levels. In memory: the dictionary's readings of texts
   (`pinyinsOf`, word ends, log probabilities, characters' syllables and readings), the user's words removed by
   kind and the removal undone, the export, English's list with words added, forgotten and corrected again.
   Over a user directory and an install id: word lists imported (comments, blocks, English
   blocks, counts, an export with its learned words), batches listed, dropped and restored, every `BackupOp`
   with automatic backups over 24 typing days (the oldest dropped), a backup and an export restored and
   reverted, a restore's stash taken in at reopening. 生僻字屏蔽's choices made, its held texts and grid; each
   sentence-model level on full pinyin and the nine keys; English's learned words typed in 中英混输 (two
   spellings of one word, forgotten, with it and the habits off). `core/tests/engine_ops_parity.rs` holds the
   Rust `Engines` to them, every line. Where the shape differs: an automatic backup is looked for after each call,
   not in each commit's listener (a call commits once at most); the grid and the held texts are not cached.
   Voice through `Engines` (`parity/engine-ops/voice-*.tsv`):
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
2. **The UAT cases** (`:lib:ime-eval:uatTest`): uat/'s cases typed on the engine through its Android binding, with the
   app's data.
3. **The binding's answers** (`lib/engine-binding/src/test/resources/told`): what the doors tell Kotlin, the first 60 lines in full, then a digest for every 200, written anew
   with `-Ptold.record=true`.
4. **The other bindings' replays** (`harmony/tools/replay.sh`, `ios/tools/replay.sh`): the golden sessions through
   N-API and Swift.

Before the Kotlin engine went, both typed the same lists on v0.7.0's text pack: every key prefix of the three pinyin
sets, each keyboard and 双拼 scheme, English, the tables, 笔画, glide, handwriting, the rerank, voice's words and the UAT
cases, over 8 million lines, identical; the counts are in this page at the tag `v0.7.3`.

### Running the checks

The `dump` modules, `session::script` and `stand_in` are compiled with `youmo-engine`'s `golden` feature alone: the tests',
`youmo-replay`'s and `youmo-eval`'s, never an app's.

```
cd lib/engine-rs && cargo test                       # unit tests and the golden files
PARITY_RECORD=1 cargo test                           # the golden files anew after a deliberate change; read git diff
./gradlew :app:testDebugUnitTest --tests '*InkKeysParityTest' -Pparity.record=true   # ink-typed*, made by the app's keyboard (repo root)
cargo build --release -p youmo-eval -p youmo-dict    # what measures the engine, what builds its data
```

`pinyin.data` is the text pack's `engine/pinyin.data` (unzip the `.youmopack`); an input list is one input
per line.

Small functions on a key's way stay in Kotlin where they are pure and run many times a key: one crossing costs 1.4–1.8 µs, the
function itself 7–300 ns.

## The crate

`lib/engine-rs` is a Cargo workspace, outside Gradle:

- `settings` (`youmo-settings`): no dependencies. Every setting the three platforms share (key, where it is stored,
  type, default, range, the conditions that grey out or show its row, its platforms, the keys it was renamed from; a
  float's min/max, a text's rule: free up to 4 KB, checked, or local and never in a backup), exported as
  `export/settings/schema.json` with `conditions.tsv` (every condition over every mix of values, which Android's
  evaluator is held to); settings search, the device's level (`DeviceProfile`, `DeviceProfiles`) and what opening the
  app shows (`GuidePolicy`, `GuideOpening`), each held by golden files in `parity/settings/`. Android reads the schema's conditions and searches settings with it
  (engine-binding's `RustSettingsSearch`), decides the device's level with it (`RustDeviceProfiles`) and what opening the
  app shows (`RustGuide`, `RustGuideOpening`; the 导入文字包 page's lines through `youmo-pack`'s `guide_page`). The guide's
  door takes values only (who a page is for comes in as the features available), so Robolectric runs it too.
  For HarmonyOS and iPhone the crate also holds what Android's app holds itself. Search: `search::rows`, each row's title,
  line and choices by the names of Android's strings; `search::pages`, each platform's pages and the rows on them, in the
  order searched, with what the platform says otherwise or lacks; `search::index`, the entries made of them with Android's
  ids, and what is said under a result. The texts are `search/words.tsv`, copied from `strings.xml` (`PARITY_RECORD=1
  cargo test -p youmo-settings the_words_are_androids` after a string changed) and `own_words.tsv` for what Android has
  none for. **A setting added to the schema** needs a line in `rows.rs` and a place in `pages.rs` for each platform it is
  marked for, or a reason in the test's `NO_ROW` or, with no page there yet, `NO_PAGE_YET`; `youmo-platforms` holds every title to the platform's own code. The input methods' ids,
  names and lines are `im::LISTED` (the engine crate's): the iPhone shows them from there, Android's strings and HarmonyOS's table are held to them. The guide:
  `guide::intros`, held to Android's `IntroPages.kt`. The doors are `search_door.rs` and `guide_door.rs` in `ffi-ios` and
  `ffi-ohos`; no screen calls the guide's yet.
- **The settings search of HarmonyOS and iPhone** only draws what `search::index` finds and goes there. A result names
  its page by Android's route and its row by the schema's key or `rows.rs`' own id; `via` are the rows that show it where
  it is hidden, `Platform::in_bar` the rows in a title bar, which are never pointed at: `said` tells where they are. The
  shell's half is the way from a name to a page and a row:
  - iPhone: `SearchOpened.page` (`ios/App/Settings/SettingsSearch.swift`) opens the page; a row says its own name with
    `.searched("<row>")`, the generic pages' by `SettingItem.id` or `searchedAs`. `SearchAim.swift` scrolls to the id
    without asking first, because a `List` makes a row only as it comes into sight; the row's appearing says it is there.
  - HarmonyOS: `common/SearchPlaces.ets` maps page and row to a url and a component's id; `common/SearchAim.ets`, started
    by `PageBar` on whatever page the search opened, finds the component by its id, widens a control to its row, scrolls
    the page's `Scroller` (given to `PageBar`) and lays a veil over the row, so no row needs to know of it.
  - Both: the row's own name is looked for about a second before its `via`, as a page may still be reading what shows
    it, and all of them for five. 文字包 is on the app's first page: the search goes back to it, never opens a second.
    The words stay because the page under the opened one is kept. The index is made once a page: on iPhone off the main
    thread, on HarmonyOS on it, where a native object cannot change threads.
  - **A row added, renamed or moved on a page** changes with it: its place in `pages.rs`, then `.searched` or
    `SearchPlaces`. `SettingsSearchTests.testEveryResultHasAPageAndARow` and
    `SearchHarness/everyResultHasAPageAndARow` open every result there can be (`all()` of the doors) and fail on the one
    that lights another row or none. The way there and back is `SearchUITests` and the other `SearchHarness` cases.
- 改错后问要不要记住: when voice's text is handed to the engine, what is reported after it and what is said of its answer are
  `board::voice_ask::VoiceAsk` (it is in `board`, which Android's `ffi` can depend on; `typist` depends on `ffi`). Android
  drives it through `RustVoiceAsk`, its strings and notice in the app; `typist`'s `voice_ask` drives it over the engine for
  HarmonyOS, worded as Android's, through `ffi-ohos/src/voice_ask_door.rs`, called by `FieldVoice.ets` alone: `askNow` is the
  switch and the field, `saidText` tells of a talk's text on its way and in (typed as a hung talk is given up or the field is
  left too, so none is counted twice), `ended` hands the whole over, `Typing.wentIn` reports everything else, and the field is
  read for the question by a timer after the key, never on its path. The spoken text leaves the engine as input ends, as
  another field starts without that, and as the field becomes one that does not ask or 不用我的输入习惯 is turned on in it
  (`askReset`); a talk's stretches reach it only where the field asks (`Voice.turn`'s `now`). A word is saved by a tap
  alone; how often it asked and that the hint was said are saved as they show. Nothing is asked over what is being typed:
  remembering resets the typist. HarmonyOS names no field and tells none that wants no learning:
  two boxes alike are told apart by their text alone, and number, phone, date and one-time-code fields count as sensitive,
  their keys going past the engine. Tested by `typist/tests/voice_ask.rs` and `VoiceAskHarness`. iOS has no voice, so no door.
- `platforms` (`youmo-platforms`): no code, `platforms.tsv` and the test of it: every setting marked for HarmonyOS or
  iPhone is read, with each value of a choice, in that platform's own code (its app and its ffi crate: shared Rust is no
  proof that it asks); every command, bar button and keyboard of an input method, the user's layouts too, is there; else
  a line says why, and a line no longer true fails. It sees names, not behaviour: what is read and does something else
  than Android's is for the UAT cases.
- `board` (`youmo-board`): over `core`, `scene` and `settings`, with `unicode-segmentation` and `unicode-properties`. The keyboard half's editing, ported from ime-core's `input/`,
  text in UTF-16 code units: `text` (code points over code units), `cursor` (`CursorRange`, `CursorTracker`), the
  `Editor` trait (`InputEditor`), `field_model` (`FieldModel`, `BaseInputConnection`'s rules for a commit, a deletion and
  the spans: the iPhone's field between a write and what the app tells of it, `ffi-ios`'s `editing`) and
  `fake::FakeEditor`, a port of ime-core's testFixtures one, that model recording its calls; `field`
  (`EditorTraits`, `EditorKeyPolicy`'s return and arrows, `ContextReads`), `forwarded` (`ForwardedKeys`,
  `StickyMetaState`), `code_route` (`CodeInField`); each held by
  golden files in `parity/editing/`. Android drives it through
  engine-binding's doors (`RustEditing`, `RustKeyGesture`, `RustBoardTouch`, `RustBarState` and the others), HarmonyOS and iOS through `typist` and their bindings' doors.
- `voice` (`youmo-voice`): on `core`. ime-core's `input/voice` and the app's voice decisions, sans IO: no
  audio device and no model inside. `sound` (`VoiceGain`, `VoiceHighPass`, `VoiceOnset`, `VoiceCaptureEnd`,
  `VoiceOdds`, `VoiceRead`), `quiet`, `segments`, `live`, `talk`, `choice` (`VoiceChoice`, with `Language` for
  what the engine answers), `blocking`, `end`, `numbers`, `polish` (the tagger a trait answering none while its
  labels are not in), `post`, `writing`, `spaces` (标点换成空格), `probe` (灵敏度's 试一试), `marks`, `text`, `session` (`VoiceCommit`, `VoiceHold`, `VoiceStart`,
  `talk_line`); `fun` (`FunCutter`, `FunTalk` as steps: a call handed out, its result taken back; the timing,
  `FunBlocking`, `FunHints` over a system trait); `run` (`VoiceRun`: `push(event) -> ops`, the session's and the
  listener's decisions, the tagger's answers asked of the platform and the step replayed). Floats are as the
  JVM's: `fdlibm` ports what `StrictMath` gives (`log10`, `pow`, `tan`), `jmath` Java's `max`/`min`/`round`, NaN
  canonical; `chars` (Java 21's Latin script and simple case maps, `tools/VoiceRunChars.java`). Held by
  measured fixtures, and by the golden files in `parity/voice/` (each block on made-up sound, texts and talks; talks
  through a fake clock), read by `voice/tests/parity.rs` and `funtalk.rs`. `recognizer_chars` takes a token after
  SentencePiece's ▁ as its character too. `youmo-eval voice-post` types the recorded clips through it.
- `core` (`youmo-engine`): no dependencies. `data` (the container, bit-packed and Elias-Fano arrays,
  `PinyinData` with its `WordLayers` and `ToneTable`, `NgramModel`, `CodeTable`, `WordIndex`, `CharInfo`, `CharLevels`), `pinyin` (syllables, `SpellingIndex`, `SyllableGraph`;
  the segmenters `PinyinSegmenter`, `ShuangpinSegmenter`, `T9Segmenter` for the grouped keyboards and 注音,
  `GroupedShuangpinSegmenter`; Latin words on keys), `lattice` (`Decoder`, `LayerPrior`, user and coarse
  words, `TextWords`), `table` (`TableDictionary`, `TableSlips`; `TableSession` with its pinyin
  lookup `PinyinLookUp`, words of the user's `SavedPhrases` and the run typed a character at a time `TableRun`), `stroke` (`Strokes`, `StrokeIndex`,
  `StrokeWords`, `StrokeFinder`, `StrokeFilter`; the sessions `StrokeSession`, `StrokeLookup` over another
  session and `StrokeFilterSession`, `StrokeFilter` as a session, with the 展开候选 bar's filters: tones, lone characters of the first syllable, each filter's 首字, 逐字 or 任意字 (`StrokeMode`), and a table's
  and 笔画's candidates wrapped in it with no stroke keys of their own (`FilterAct`, typist's `filter:` keys); `session_dump`), `phrase` (`Chaizi`, `ShuangpinParts`, `KeyedParts`,
  `CustomPhrases`, `PhraseBook`, `TextVariables` with the clock passed in (its lunar days, `Lunar`, from `lunar_years.rs`,
  the months of 1900 to 2100 that `tools/lunar_years.py` works out by GB/T 33661-2017 from JPL's DE440 and `--check`s against
  the Hong Kong Observatory's tables: they part over 2057-09 and 2097-08 alone), `CommonWords`, `CommonWordBook`,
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
  session's keys; `session_dump`; `features`, the raster, planes and path the recognizer reads, with fdlibm's `atan2` and
  `hypot` ported, as the JVM's `Math` computes them; whether bionic's agree is not yet measured), `learn` (`learn.log`'s records and bytes, `LearnState`, `ImportedWords`, `LearnClock` with its calendar, `LearnLog` with its
  fold; the habits sessions read and learn by: `LogHabits`, `habit_ranker`, `commit_rows`, `keyed_rows`, `LastWord`,
  `Simplifier`, whose GB2312 set `tools/Gb2312.java` writes; `control`: `LearningControl`, `log_rewrites`, `LearningOp`, `LearningMenu`,
  `lexicon_view`, `backup_ops`; `backup`: `learn_backup`, `backup_merge`, `Backups`, `BackupControl`, `RestoreStash`, the
  word lists they read coming in through traits, which `user::backup_lists` implements, and SHA-256 by hand), `runtime` (`Engines` behind
  `EngineHost`'s typing door and `LearningOp`'s management door, `EngineAssets` with the files handed in at start,
  `EngineSettings`, `Keyboard`, `KeyboardPair`, the field's context, `factory` (the pinyin family, 笔画查字
  over it, English, the tables over the owner's shelf (`TableRegistry`, the table language, 五笔拼音's lookup) and
  笔画, with glide, 笔画筛选 and handwriting round them as Kotlin's `make` puts them; `Seams` for an owner without
  a shelf),
  `Learner` (`Learner`), `Lexicon` (`Lexicon`, `Additions`, the 生僻字屏蔽 gate), `learning_ops`
  (`learning_ops`, `UserWord`), `queries` (the settings pages' asks: the dictionary's
  readings, held texts and the grid, English's list), `voice` (`VoiceGlue`, fed each event's commit and the
  context, and `EngineAssets`' voice asks: the user's words read alike, put in, and same-sounding writings),
  `word_import` (`word_import`, `ImportLayer`), `upkeep`
  (backups through the management door, the stash taken in, the install id), `latin_sync` (`LatinSync`, the user's
  Latin words handed in as `UserLatin`), `background` (`Queued`); the sentence models handed in at start
  (`EngineAssets::with_models`, `picker`); `dump` and `dump_more`, the doors driven by script), `store` (the record format, Java's `DataOutputStream` and modified UTF-8, `RecordStore`),
  `user` (`UserModel`, `HabitCounts`, `UserScorer`, `LearningUse`, `DictionaryFile` and `DictionaryCompiler`,
  `WordText`, `WordPack`, `history_lines`, `RareGrid`, `RareChoice`; word lists: `WordLists`, `word_list_files`,
  `DictionaryFormat`; other input methods' files: `import_files` with Sogou's `.scel`, and `imports`' `libime_files`,
  `LibimeTrie` and a `Zstd` decoder of its own; fcitx's quoted values and the JVM's float and
  double text in `source_text`; `DictionaryFormat`'s analysis and `DictionaryCompiler`, which every platform's imports go through),
  `session` (the `Session` trait, `Action`, `Snapshot` and the rest of the sessions' boundary; the helpers they
  share: `Pager`, `Predictions`, `SpacePicks` (when a space takes a 联想), `prediction_order`, `HabitOrder`, `CommitJournal`, `CommitRecorder`, `FieldJournal`,
  `Enforced`, `NineKeys`, `PressedKeys`, `Retype`, `Reading`, `PreeditPlaces`, `long_placing`, `CoarseCandidates`,
  `offer_rules`, `aside_blocks`, `table_habit_order`, `TableRun`; `PinyinSession` for full pinyin, 双拼, the nine
  keys, grouped keyboards and 注音, with the layer prior and the sentence reranker (候选词注音 is the dump's, as
  `Engines` adds it); time as
  values in a `Clock` the owner sets; `script` and `dump`, the session parity format every session's dump shares),
  `stand_in` (the plain input method under the wrapping sessions' dumps, and the questions they answer),
  `voice` (ime-core's `input/voice` the engine reaches: `VoiceEdits`, 语音先问再记's following of voice text in the
  field; `VoiceHomophones`, the user's words read alike and put in; `rerank`; the JVM's character classes
  they read, from `tools/VoiceChars.java`),
  `platform` (user files by name, `StdFiles` over `std::fs`), `text` (UTF-16 text as Kotlin's `String` compares
  it, Java's `isLetter` and `isDigit`, from `tools/Letters.java` and `tools/Digits.java`, Kotlin's `isWhitespace`, `isIdeographic`;
  `charset`: UTF-8, GB18030 and UTF-16 decoded as the JVM decodes them, malformed input and a reader's buffers
  included, GB18030's table written by `tools/Gb18030.java` from the JVM's), `dump` (the parity format), `rerank` (the sentence
  reranker: the safetensors file and its JSON header, read as the JVM decodes it; int8 and float matrices; the
  transformer `SentenceModel` and its `Scorer`; `Reranker` and `GatedPicker`). The reranker's floats need no
  libm: exp and log are Cephes formulas in plain float operations, its
  only library calls are `sqrt` and `floor` (exact in IEEE), no fused multiply-add on either side, and the int8
  products are exact integers. Reading ahead is a call (`Scorer::read_next`).
  The int8 products go through `rerank::kernel::MatrixKernel`; `Scalar` is the reference,
  and `SentenceModel::load_with` takes another.
- `host` (`youmo-host`): ime-core's `host/` in Rust over `core` (and `unicode-properties`), the whole of it: Android's host (`RustHostDoor`), and
  HarmonyOS's and iOS's through `typist`. Among it the Chinese addons: punctuation, full width, chttrans with its s2tw
  converter (`opencc-s2tw.data` read in place) and the status area. They know no input context type nor key pipeline: a context is a key the caller keeps (never reused), keys come in as sym and
  states, and their callbacks come out in order as `ModuleEvent`s. `tests/chinese_converter_golden.rs` holds s2tw to
  ime-eval's 82,800 OpenCC cases; `tests/chinese_addons.rs` has the module cases.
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
- `ffi` (`youmo-engine-ffi`, a cdylib; what Android and the JVM bind is its feature `binding`, on by default, so another
  platform's crate can use the rest without it): the engine bound for Android and the JVM tests by UniFFI, one exported
  `RustEngine` whose methods are `EngineDoors`' (texts cross as UTF-16, lone surrogates kept). It owns the mapped
  files and the engine over them as layered self-cells (`owner`), maps what the app's `EngineListener` opens (a
  descriptor and an offset, a pack's file or the APK's asset), keeps the engine on the thread that made it and lends
  it to a candidate's act and to the host's shown text (繁體's conversion asks `withheld`) through one latch
  (`bound`); a listener's callback that calls back is refused (`Reentry`). It catches panics at every door, and runs compactions on an
  `engine-bg` thread whose close waits for this engine's writes only. After `closeEngine` every door answers `Closed`; an
  engine whose data did not open closes `Ok`, its failure answered and counted at the door that met it. The blobs it
  maps (emoji, 拆字, the tables) go with the engine's last hold and are mapped again at the next ask; the tables'
  indexes (`merged.<im>.ymc`) are mapped as Kotlin maps them, made by the keyboard's engine in the background on
  Android, on iPhone and HarmonyOS by the app where it merges (`Dictionaries::typing`: for the input methods on, noted in
  `.merged.indexed`, a line an index: its format, the CRC of the strokes or table it is made by, its size and time; one that
  differs or is gone is owed. The lines are in the token the keyboard reads again by), the keyboard only opening one that fits
  (`RsAdditions::indexes_made`: it may have neither the memory nor the right to write); a merged dictionary made again lets the earlier
  mapping's pages go, its disk space freed only at the close: the mappings only grow (the engine borrows from
  them), so each remake in one engine's life holds one more unlinked `merged.ymd` on disk, none resident, till the
  host restarts or the process ends (accepted; looked at again if a device shows it). `SettingsMemo`'s statics (up to 4 `SpellingIndex` and 4 T9 `Tables`, as Kotlin's companion memo) stay for the process, past every engine's close. Its start only maps the files: pinyin's data is read on an `engine-open` thread of its own and the
  engine made at the first door that needs it, so the host's READY waits for neither; the doors the host calls before
  (`setSettings`, `useHabits =`, the backups' `SetAuto`) are answered at once and done in order once it is made (a
  pinyin file that does not read then answers at that first door). English, character info and the two sentence
  models are read at their first ask, as Kotlin's lazies: no model below medium, the large one at high's first unsure
  pick or its warm-up; the small one, where the settings held before the engine is made are past low, on an
  `engine-model` thread from the start, which its first ask joins. English's key order is checked as its keys are
  first read, a broken one told through `onError` as Kotlin's data tells it. `warmUp`, between keys after the start and after each field's `context`, makes the engine,
  then the word index, the models the level runs, 笔画's order and word buckets once 笔画 was in a field (let go with
  its ranks while another input method types, as Kotlin's `drop_strokes`), English's keys once its data was read, the imported words' tree where the
  field types pinyin.
  `jni_door` carries the doors of every key through plain JNI (onEvent, candidates, offers, inkEnded, tableKeyboard,
  withheld, context, make, glide, ink, inkSent, tableKeys, withheldOf, and the Rust host's sendKey through the engine's
  door), registered when Kotlin's `JniDoor` loads the
  library, answering UniFFI's bytes; the rest go through JNA (`RustEngines.Parts.jni`, on in the app). `preloadRustEngine`
  loads it for JNI and starts JNA on a second thread beside it, so `files_door` answers while JNA still starts. `board_door` is the board crate's editing session for the service (engine-binding's
  `RustEditing`), over the same plain JNI: the field reached back through `RustEditing.Port` inside each call, what the
  session tells queued and told after it, a call from inside another refused, a cursor report that comes inside one
  (Android 10 to 13 in the app's own fields, on the stack of the edit) queued by `RustEditing.reported` and answered as
  it ends; a panic there is thrown with its trace and counted with the engine's, and the session's log lines go to
  `CoreLog`. A panic or a payload that does not read in `jni_door` answers `Panic`, counted; `doorStats` counts the doors and the time inside them.
  `skin_door` (UniFFI) converts a skin for the app on a thread of its own that asks through a queue (specs/themes.md).
  `files_door` answers what the app asks of layouts, themes and skins' looks (engine-binding's `SceneFiles`, one native
  `ask` of a question's number, its arguments' bytes and a file's; the app asks all but the skins', whose looks Kotlin still makes): a layout read, checked, made ready to draw
  (a pack's, the user's or the app's own, with its key nodes and its text to hand to `RustScenes`; a user's that is
  refused as it would be drawn, which the list of layouts shows), its rows and its
  thumbnail; a pack's layouts converted; a theme read, asked for its later builds and for the keys it leaves blank; 3.0's
  json read, written, an older one raised to it, and its theme as XML; an icon, a picture's header, a sound. The values
  cross as `files_bytes`' little-endian bytes, read into the Kotlin classes (`LayoutBytes`, `ThemeBytes`), the
  arguments at most 8 MB and a file 32 MB, both weighed before they are copied; no reference is kept past the call.
  `Answer` tells a value (a file that does not read is one, `Parsed.Failed`) from `Broken` (a panic, counted with the scenes' in `scenePanics`; a question over its
  size) and from `NoLibrary`, and nothing is thrown. The questions that walk scenes (check, thumbnail, conversion, blank keys) run on
  a thread of 16 MB; the rest hold on a caller's of 512 KB (`files_door`'s tests, scene's `shallow_stack`).
  `voice_door` binds `youmo-voice`'s `VoiceRun` for Android (engine-binding's `RustVoiceRun`): one talk's run behind a
  mutex, the engine's answers through the `VoiceLanguage` callback (the app's `VoiceRunLanguage` over `Engines`),
  the user's words as an `RsVoiceSet` the engine made; samples cross as little-endian bytes (`Samples`, a
  `FloatArray` in Kotlin), and `push` goes through plain JNI (`VoiceDoor`, its first byte 0 for the ops, 1 for an
  error) as every window of sound is pushed; a panic ends the run, every push after it refused. The app's
  `VoiceListener` is its executor: it pushes on one thread, does the model ops (`VoiceModels`; the device's
  `DeviceVoiceModels`, the JVM tests' `FakeRecognizer`) and hands the UI's ops to `VoiceSession` on the main thread.
  `scene` binds `scene` (below) for the app's keyboard, key cells and swipe-fates page, the only builder of their
  scenes (engine-binding's `RustScenes`; `RustPopups` the popups'; `RustScenesTest`): a theme and a layout handed over once each, the theme as its file's text (`Theme.source`), and read on
  the building thread (a pack's theme with its directory, for the paths `ThemePackFiles.drawn` gives its files;
  a key cell's one key as its `KeyAttrs`, which a layout file could not always say) (kept per thread, the last 4 themes and 16 layouts; one the platform drops on that thread goes at once, a theme drawn being about 1 MB. Android's are dropped by the cleaner, on another, where they stay till later ones push them out), the env as json (`json/env_json.rs`; the last one read kept too, by its whole text and whether a pack is drawn: every key's bubble asks of the board's), text sizes told in
  batches: a build that met a text `SceneMeasurer` does not know answers the ones it lacked, which Kotlin measures and
  tells before building again (two builds on a new measurer for most boards, ten for the split emoji panel, one
  after; no callback, whose JNA vtable is one class loader's), the `Scene` answered as bytes `SceneBytes` reads into
  the Kotlin classes the painter draws. `bindgen` (`youmo-uniffi-bindgen`) is UniFFI's
  Kotlin generator, a crate apart so Android builds never compile it; it writes the iOS binding's Swift too.
- `pack` (`youmo-pack`): the resource packs. `DataSource` finds the engine's files in a `.youmopack` read in place
  (its STORED entries, by the central directory, read with `pread`; also a pack lying inside a larger file, as a HAP's
  rawfile) or a directory. `manifest`, `ed25519` and `shelf` check and install a pack, once ime-core's
  (a stream's zip read by `youmo-zip`'s `ZipStream` as `ZipInputStream` reads it: STORED and DEFLATED entries, data descriptors, sizes and CRCs checked); the app runs
  `Shelf` through `ffi`'s `RsPackShelf` (engine-binding's `RustPackShelf`), the clock, free space and which engines this
  phone runs answered by `PackPorts`. `Checker::begin` and `Checking::write_to` read a pack file through as an import does and write it
  STORED, to be mapped in place, whatever zip it came as (iOS's `checkPack`; HarmonyOS's `ffi-ohos` `packs` imports through `write_watched`, which tells its progress and can be stopped). `built` has the keys and formats of `app/pack-keys` and `app/packs.properties` (build.rs).
- `zip` (`youmo-zip`): no dependencies past `miniz_oxide`. Zips without seeking: `ZipStream` reads one front to back as
  `ZipInputStream` does (a pack's import); `Strict` reads a backup the same way and also checks the central directory
  against the entries streamed, one to one, counts its `Limits` on the bytes actually read and inflated, and never reads
  file modes; `ZipWriter` writes STORED entries and DEFLATED ones with data descriptors, no zip64, fixed times, the same
  bytes for the same files.
- An item added to a backup: `ItemKind` and what goes with it in `items.rs` (name, path, how it is put back: replaced or merged),
  its bound in `limits.rs`, its writing in `export.rs`, its check and count in `inspect.rs`; then its name where a platform
  lists what a restore brings (`RestoreTexts.kt`, `common/BackupTexts.ets`, `BackupTexts.swift`). An older version skips an item it does not know.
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
  `undone` names the commands the user set that a restore brings and the platform's keyboard does not do (the shell gives
  its own `DONE`, bar buttons and layouts' directory), and whose keyboard does; a default is nobody's choice. The app
  says them once the restore is over, later in the same run too; one gone on with after the app started anew says
  nothing, the journal holding neither the backup's platform nor, its step done, the settings. They are kept either way.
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
- **What a restore merged at a start brought of imports** is noted by the engine where the host holds only so many
  (`Start::notes_restored`, the typist's; not Android), for `Typist::trim_restored`: `learn.restored`, a line of id, day and
  file each, written before the stash is deleted. `learn.restoring` is written before the merge, with what the phone has not
  of the backup's, so that a merge killed after the record was written is told from a list the user had. Two batches that
  read alike are neither noted: no list of the user's is ever trimmed. Going back and a clear of everything, which give ids
  anew, delete both.
- `typist` (`youmo-typist`): a keyboard's typing for the platforms past Android, shared by HarmonyOS and iOS. `Typist`
  is every input method over `ffi`'s `RustEngine` and the host (keys in; what to delete, commit and show out; the Chinese marks for keys
  the engine leaves, as the host's punctuation's default table, after a digit too), over a `DataSource`. Its user
  directory is locked (`<dir>.lock`, `flock`) while the engine is on it; one that cannot be written at the open (el2
  before the first unlock, an App Group without 完全访问) is not handed to the engine, which learns in memory and says
  `user_dir_ready` once it can be written, to be opened again. A cursor moved by the user is `moved()` and at once `field()`
  with what follows the cursor (nothing where the field does not show it) and whether text is selected, by which the word gone
  back to is found (`CommitJournal`); a shell that cannot tell the field at once calls `reset()` instead, as a journal left
  verified could take back the wrong word. Another field, or the keyboard put away, is `reset()` too: `moved()` with nothing typed
  resets no engine, and a 双拼 scheme edited in the app is read again only at the engine's reset
  (`Engines::scheme_again`). iOS says nil both for no text after the cursor and for a field that does not show it: after a move nil is the end only where the field has shown such text since it started, or the selection just deleted
  ended where the cursor last stood; else it is not known, and nothing counts as deleted. `Opener` is the one open-and-retry policy: a pack that
  failed is not tried again until its file changes (dev, inode, size, mtime); a store busy or not to be had opens the
  engine on memory alone (`keeps` false). What the disk refuses is told, as Android's `learningUnkept`: `take_unkept` once a
  refusal, `refused` counted around one act (a menu's act says it was not saved, an app's word op ends `unsaved`), and
  `take_kept_aside` a record set aside unread, which the keyboard or the iPhone app's word pages say. Messages go to the platform's `Sink` as they come and are kept for `take_logs`. On iPhone the sink is `log_to` (`log_door.rs`), given by `EngineLog.start()` as the keyboard and the app start: what happened is public in the system log, the message private, since it may quote typed text; the app logs the panics too, as it goes to the background.
- `wire` (`youmo-wire`): no dependencies, as it is loaded into every program that takes text. What a desktop text service
  and the engine's process say to each other, over a named pipe or a Unix socket: `message` (the messages and their
  bytes), `link` (a call's deadline, the breaker that leaves every key to the program from the first call that fails
  until a connection made in the background is up, and the numbers that keep a key given up from being typed later).
  An engine answers a text service of its own protocol version and of any before it back to test.2's; one newer is refused at
  `hello`, and that program's keys go to it untouched, with nothing said, until it is restarted (only a program left open
  while an older build is put back over a newer one meets it).
  A field tells with it which `Program` it is in: ordinary, a terminal, not known, or nothing, and then the engine goes by
  the process the connection is from. Windows tells nothing, its text service being in the program itself; macOS and
  Linux have one connection for every program. Only an ordinary program's fields teach.
  `Request::Before` is the text before the cursor, its last 64 characters (the type `Before` cuts it at both ends and prints
  none of it), said straight before a word's first key and not answered. `desk` hears it of the field typed in alone, where
  something may be learned and nothing is composed, and lets it go with the field. It ranks as a phone's does
  (`Typist::read_before`), but none of it is learned: no word is filed after one read there, nor after one that only a
  commit completes (`Context::read_to`, where that text ends; `Predictions::read_to`, English's `read`). `desk`'s tests drive
  every input method beside a marker word and look for it in all that is written. A phone's field that was cleared or shows no
  text (`Typist::unseen_field`) has none of it, as its words were typed there. What the engine put there itself is not told to it again (`desk`'s
  `before`), as the words typed here one after another are learned so.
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
  sets 中 or 英 from outside the keys, but not while a secret field is typed in. A menu asked for, or picked from, by a
  program with no field held has the marks of that program, a terminal's or not, and not of the field held last. The keys a desktop has of its own are
  `Shortcuts::Shift`'s, each with its repeats and release: Shift+Delete with a candidate highlighted is always taken, as
  it cuts in a program, and forgets what was learned of it; Ctrl+Shift+\ opens quick input, whose keys on Android are
  the system's here; Shift+Space with nothing typed turns full width; Ctrl+Alt+Shift+A,
  as 加词… in the menu, has the settings opened at `add`, over whose page the characters just typed are put (`before.rs`' `Just`: eight at most, in memory, for the menu also from the same program's field before, as Windows 11's Notepad makes its own anew when the menu gives the focus back; where one connection is for every program, `Field::of` says which, and one that cannot be told is another,
  none where nothing is learned, gone with another field, a cursor put elsewhere, 清空 or five minutes, given to the page once by `words.typed`, kept for it as long, till another field or a private one is typed in, or a secret one entered: the page's own is private on Windows and may have the focus first, and asks as it hears of it, before a dialog open there is closed); and over the candidates of what is typed (`on_list`) ↑ ↓ Tab
  move the highlight, `;` `'` pick the second and third and `desk_page_keys`' pair turns the page, each only where the session does not
  read the key as code (`Engines::reads_next`). The highlight is the desk's own, over the engine's page: a mark or a code that puts in the
  first candidate puts in that one. Each of these, and the host's own Ctrl+.,
  Ctrl+Shift+F and the two Unicode keys, is matched by the key's virtual-key code (`wire`'s `Key::vk`; the US layout's for
  a text service that tells none), not the character, and is the user's to set (`bindings.rs`, the Windows-only setting
  `desk_shortcuts`): the key set for one of the host's is told to it as the key the host knows it by (a French keyboard's
  Ctrl+. is another character), another act set on a key the host let go is that act, and a key the host would take by
  its character but is set for none goes to the program, an English word typed going in first. A character typed with
  AltGr is told without Ctrl and Alt and with `Key::alt_gr`, so a shortcut set with AltGr is Ctrl+Alt still. The words that may follow have no numbers, as a digit types itself; English's digit picks only where the text
  service shows the list (`Key::unseen`), else the word goes in as typed and the digit after it. A candidate held (`Hold`) has the phone's card of it (`card.rs`, from `typist`'s menu) in the
  candidates' place until a row ends it, Esc or any other key; what a row did can be taken back from the next card
  (`Undo`, the last act's), and the row that copies goes by `System::clipboard`, left out where that is None (Windows' `clipboard.rs` puts it there on a thread of its own and gives up after 60 ms, and then puts nothing there late, as another program may hold the clipboard). What is on show has a number (`Shown.page`), counted for each program by itself, which a click gives back:
  one on what is there no more does nothing. `Menu` is the mode's menu by the clock: the input methods, full width, 繁體, Chinese marks,
  不用我的输入习惯 (the settings page's `learning.use_habits`, which the loop writes), 加词… and 设置…; a line of it counts
  only from the program the user is in. `look.rs` gives the candidate window's colours from the theme the settings name,
  by the same cascade as the phone's bar (`scene`'s `BarLook`): the paper is the ground the bar stands on there, the
  highlighted candidate is filled as in Android's window for a hardware keyboard, and colours that cannot be read on it
  are put in place of. `home` is the folder it all lies in (`%LOCALAPPDATA%\Youmo` on Windows): the learning (`engine/`,
  `engine.lock`), the host's files (`host-config/`, `host-data/`), `packs/`, `themes/` (a user's theme each, its
  `theme.xml`), `settings.json`. `packs`: a pack put in as `packs/text.youmopack` is read through and checked, written
  as `text-<digest>.youmopack`, and named in `current` only once an engine opened on it, so a kill or a bad pack leaves
  the one in use; where that one does not open at the start, the one put in is tried, an older one too. A pack that
  came with the program (`Setup::shared`) is read where it lies: the user's own goes before it where it is newer, or is named
  in `chosen` as taken over that very one, and is deleted only when the user asks. `settings`: one
  flat JSON object by the settings schema's keys (`Store::Engine`, `learning.use_habits`, `hardware_switch_shortcuts`,
  the candidate window's direction and font size, the themes) with `input_methods` beside them; a wrong line is left out
  and said, the others hold; `settings-keys.txt` beside it lists every key, what it takes and its default. A key not in it is
  a phone's default but for `DESK_DEFAULTS` (联想 and English's 单词提示, off at a desk), which `youmo-backup` carries neither way untouched. `home`'s
  tests kill a process that types at a dozen moments and hold the learning to what it was.
- What the desktops share of an engine's process is in `desk` too: `run` its main loop, `talk` one connection from the
  greeting on, over any `wire::link::Pipe`, `system` the one trait (`System`) for what the loop asks its system: the clock,
  the program in front, a process's program, the colours, the room on a disk, the notes. `looks` tells it of the light and
  the dark look as they change, for a window that is not ours, and `asked` gives it a management request of its own first;
  under fcitx5 a card is its menu alone (`Desk::menus_alone`). A system's own engine program
  makes the pipes and says who may connect. `wire`'s `long` carries what is longer than a frame.
- `desk-socket` (`youmo-desk-socket`): macOS and Linux. An engine first shuts the user's folder to others (0700, made or
  found; another user's is refused, written or not), then holds `data.lock` in it, waiting ten seconds for one that is
  leaving, and ends where it does not get it: it never learns in memory beside another. Then it holds `run.lock` beside
  the sockets, takes away those an engine before left, listens, and only then opens. A folder that cannot be written has
  no lock: it types there and keeps nothing; one that can and yet gives no lock ends it. Its shell hears of an end that
  is not a leaving, and of why, by `System::ended`; on macOS, where the shell is in the process, one that fails in its
  first minute is started once again, and after a second time the process lives on without an engine, every key the
  program's, until another build is installed. No note has the folder's path. Once it
  listens it writes where into `run.path` in the user's folder, so a session whose runtime folder is another finds the
  one engine. `typing.sock` and `admin.sock` let in this user alone, by the socket's own word for who is there. An
  engine looks at its own program file every three seconds and leaves once it is another (`watch`), and so it does once
  its sockets are gone or others stand there; a settings program of another version asks it to (`hello`, `leave`),
  unless it is the old one itself. `inside` is the socket's stand-in where the shell is in the engine's process. The
  engine's half is behind a feature: a shell is loaded into another program.
- Voice on a computer (`wire`'s `VoiceAsk` and `Voice`, from protocol 10; only a system whose `System::listener` names a
  program has it: macOS in an app built with `VOICE=fake` or `real`, Windows in a package built with `VOICE=fake`, `wav` or `real`). `desk`'s `voice` is the talk: the
  voice key (`desk_voice_key`, by `voice::key`: right Ctrl, on a Mac right Option, another, or none; the settings page has
  the line only where the engine can listen) held for 250 ms listens until it is let go and only then puts all of it in; a
  tap listens until the next and puts each sentence in as it is said. The key itself always reaches the program, and with
  another key or a click it is no voice key; a lift the system never told of is a lift, never a tap. While `Shown.voice` is
  there the text service asks again after `again_ms`, with whether `Voice::key` is down. A sentence is a `Piece` with a
  number, given until the text service says it is in the field, and to that field alone, where it waits ten seconds for the
  user to come back; any key puts in what shows, Esc puts it away, a password field drops it all. So that a key does not
  cut off the last words, the text service first asks with `VoiceAsk::end`, which ends the listening, until
  `Voice::lasts` is off and all is in the field, 1.5 s at most (2 s on Windows), and only then gives the engine the key.
  On Windows a window with many fields sees no key that was once said to be taken. So one that types nothing (Tab, Enter,
  Alt, all with Ctrl) waits at TSF's question already, and the engine wants no other key for the voice key being down: it
  hears by `Request::Seen` that the program had one.
  In a WinForms box the key is given out ahead of the words all the same: Windows brings them there only after the text
  service has returned.
  `desk-ui`'s `voice` is the text service's half: no piece twice, and the underlined words stay through answers that
  do not come, for five seconds, then as text. How many characters were left as text goes with each asking as a running
  count for the field (`VoiceAsk::left`), and the engine takes them off what it has yet to give.
  On Windows (`tsf-win`'s `service.rs`) the asking is a timer of the hidden window that hears the taskbar (`mode.rs`'s
  `Ear`), and what the field is is read anew at each; while the screen is locked it is as with an engine that does not
  answer. A key that waits for the last words holds up its program's thread (`hear_out`), so further keys come after it.
  A field entered again has a new number there, so a sentence waits for the user's return only in the field that is
  still the focused one. The engine takes neither the key nor the field on the text service's word: a talk begins only
  where Windows too says the key is down (`System::holds`) and that the program is the one in front, and the microphone
  is kept open only while it stays in front. Of who comes by the closed typing pipe (below) the key is believed. A sentence is told of once the edit session that put it in has run,
  which may be later; one the program refuses stays due and is tried again,
  in the place of the words that were underlined, which are plain text by then (`text.rs`'s `Kept`); where those are not
  found any more it is not tried again, as nothing said may be there twice. So too where the program took the underlined
  words away, or changed them, and left the composition on: they count as put in. After ten seconds the talk is given up. A program that allows no composition gets the
  sentences and none of the underlined words. While the key is held the thread's mouse messages are watched (`mouse.rs`),
  and a click or a turn of the wheel is told before the key's release.
- `desk-voice` (`youmo-desk-voice`): the process that has the microphone, spoken to in lines (`line`). `guard` closes the
  microphone, whatever the engine does: a second unasked, a minute of silence, ten minutes, the machine having slept or its
  clock set, or its input ended. It is looked at in a thread of its own and the orders are read in another, so a recognizer
  that hangs keeps nothing open. The engine's side (`desk`'s `voice::process`) starts, reads and watches it in threads too,
  and ends it, with nobody saying a word, where it does not answer or close the microphone in three seconds, or has not
  said its last words fifteen after the lift. An open microphone that gives no sound at all for two seconds (five before the first) is gone: the
  talk ends with what was heard. On Windows there is no such process unless the engine holds its own folder, and the
  program is the administrators', and it is in a job that Windows ends with the engine (`job.rs`), beside its own watch on
  its input. With `--packs=` it recognizes with the phones' driver and packs, and the microphone (`apple.rs`; `wasapi.rs`:
  shared mode, a stream the system brings to 16 kHz) is opened only once the pack is there and has room; `--fake` makes
  words up. The engine runs the program once with no arguments, which ends at once, before anybody talks (`run_once`: as the engine
  starts or a pack is put in, where there are a voice pack and a voice key; once an engine, 10 s at most): a system looks through a program
  that never ran before it lets it start, and what is said meanwhile is lost; on Windows by a call of
  its own (`job::run_once`), as the standard library has a process's starts wait for each other, the settings' among them. Till the
  process tells its first status line the engine shows 准备中… itself. The recognizers are linked into it, a static library made on a Mac for either system: `mac/tools/build-voice.sh`,
  `win/tools/build-voice.sh` (x64 alone: clang-cl with cargo-xwin's Windows SDK, a finished onnxruntime taken by its checksum,
  and `win/tools/voice/unix` for the Unix calls the recognizers read files by, a path being UTF-8 there too;
  `win/tools/build-ort.sh` is how that onnxruntime is made, with UASM for its assembly and no event tracing). Windows takes no enhanced pack
  (`youmo_pack::built::FUN_REFUSED`, the one place that says so). `VOICE=wav` is Windows' real one hearing `%LOCALAPPDATA%\Youmo\say.wav` (16 kHz, one channel, 16 bits), as the
  test machine has no microphone. The settings page puts the voice pack in
  (`desk`'s `manage::voice_pack`: `pack.file`, then `pack.voice`) on the phones' shelf in the packs' folder; what it
  replaced goes at the next talk, by `youmo-voice`, which alone has its files open. How a talk is written (`line::Manner`:
  the voice settings and whether the field is an address's or a search's) comes with the order to begin. The user's words
  and the language are the engine's: the process asks (`ask`) and the engine there is then answers on its own thread, which the
  question wakes (`Heard::Voice`; `desk`'s `voice::language`); the microphone is open by then, and once one is unanswered in 0.9 s the
  talk goes on and asks nothing for 5 s; the words, asked for once a talk, it then goes without. On macOS only the `youmo-voice` that is
  installed opens the microphone: any other would have macOS ask whoever builds it. The enhanced
  recognizer has half the computer's cores, four at most, and one on x86: its threads spin at every step till the last is
  there, and with more of them than cores that are free the words come seconds late. For the same reason they are ahead of
  other work while the voice is waited for (macOS: USER_INITIATED; Windows: ABOVE_NORMAL).
- `desk-ui` (`youmo-desk-ui`): what a desktop's shell makes of the engine's answers, tested once for all: the candidate
  window's content (`page`), what goes into the field (`reply`, `spaces`, `voice`), the keys
  (`keys`; `codes` has where a Mac's and Linux's are), what a screen reader says
  (`spoken`). It never needs `desk` (`tests/crates.rs`).
- `linux/` (its own workspace; linux/README.md): `engine` is the shared `serve` on Linux's answers, started by the
  session's D-Bus under a name it takes once its socket is there, so whoever had it started hears of one that ended first.
  `addon` is fcitx5's side, a C++ shell that decides nothing over `addon/door`, a static library around `Link`. fcitx5
  asks once about a key, so there is no `WouldTake`; it says of each field what the program is (`Focus`'s `program`), from
  the field's own word or the program's name. A card is shown there as a vertical list of candidates, a candidate's menu as fcitx5's own one
  (`held`, `act`), and the mode's menu under its icon in the tray. `engine/src/theme.rs` turns a `Look` into a theme of
  fcitx5's, which `fcitx5.rs` puts in place where the user asks for it and takes out again, leaving what was there before. fcitx5 types for every program: a panic stops at the door and another is
  opened, twice; its threads may outlive the addon (it is never unloaded). A word begun while no engine answers is the
  program's to its end, and one whose engine went in the middle is given it with the next key or click. After three engines in a row that did not serve for a minute the door starts no more, and says
  why over a word: an engine that ends puts `Ended`'s name into `ended` beside the sockets, as the bus passes no exit
  code on. The text before the cursor comes from fcitx5's surrounding text and is told, unanswered, as a word is begun,
  of an ordinary program's field alone; one from before the engine's last commit, or a key the program had, is not.
  fcitx5 tells of no click. What it has instead ends the word 加词 would offer: `reset`, which GTK and Qt send as the
  cursor is put elsewhere in a composition's field, and a text before the cursor that is not what was typed, told with the
  next word. A program that does neither (XIM, a terminal) has the characters of both sides offered together. The clipboard
  is the engine's own way to the display (`clipboard.rs`), as fcitx5 gives an addon none it can write: Wayland's data
  control or X11, given up on after 300 ms at most, before the addon gives the engine up, and no copying row where the session gave the engine no display.
  `settings` is the desktops' pages in a WebKitGTK window over `admin.sock`, one a session by a name on the bus. Its
  `checks` say what keeps fcitx5 from typing, from `facts` alone: none installed, Flatpak's (it loads no addon from
  outside), our addon missing or not read yet, not running, KDE's virtual keyboard not chosen, the input method not in the
  user's group; and, typing all the same, versions that lose Shift together and GNOME without Kimpanel. It changes fcitx5
  only at a button: our input method put behind those of the group, and the left Shift taken from fcitx5's own switch.
  fcitx5's own settings have nothing of ours but a button that starts it (`/usr/bin/youmo-settings`).
- `win/` (its own workspace, for the Win32 and COM calls forbidden here): `tsf-win` is the text service, a DLL Windows
  loads into every program that takes text, with the candidate window; `engine-win` the engine's process, one `Desk`
  behind a named pipe, started by a scheduled task and never by a program it types for. The pipe's name is made up at
  each start and told in the user's registry with the engine's process (`common`'s `place`), where a sandboxed program can
  read it and nothing of low integrity can write it; every end the pipe can have is made at once and used again, so nobody
  else can add one (`listen.rs`). The text service talks to a pipe only if the process at its other end is the one told of,
  its owner is the user and its label no lower than an ordinary program's, and where it may look, if that process's exe is
  the engine of a build beside its own. A program of low integrity that is in no app container gets letters only: it can
  write to no pipe labelled above it (MS-DTYP 2.5.3.3), and by one labelled as low nobody could tell the engine's from a
  fake. What goes into a field goes through one `Text` a field: an edit session puts in all that is due by then, as the
  program may put it off (`text.rs`). Where the field has turned into a password's by then, what the user typed goes in
  once, as its letters and in the field it was typed in, and nothing said or chosen does. `win/tools/stage-dev.sh`
  builds it all, with the engine's `log` feature; `install-dev.ps1` registers them, in the test VM alone, and the
  engine's task looks every minute whether it still runs, as a sandboxed program may not start it (the task's own
  restart on failure does nothing for a killed process).
- In the sign-in and lock screens and an administrator's prompt the text service does nothing (`win/tsf-win/src/secure.rs`):
  it is let in there by `GUID_TFCAT_TIPCAP_SECUREMODE`, and activates with no key sink, pipe, log or button where TSF says
  secure mode, the program is the system's, or the desktop is `Winlogon`. An older build
  would work there, so the category is registered last of all, after the floor that keeps older installers out, and is out
  (looked at, not taken from the call's answer) before an older build is put back or the floor goes. `win/setup/src/order.rs`
  has that order, tested with every step cut off or failing. A build whose floor or category cannot be written is installed
  without the category.
- What the text service asks Windows and its programs for (`win/tsf-win`): what a field is by its input scopes, read anew
  before each key that may start a code, as a browser has one context for many fields (`scope.rs`: a password's keys never
  leave the program; Chromium marks a private window's fields `IS_PRIVATE`). In the same session, for the first letter of
  a word, the text before the cursor or the selection (`Request::Before`): in 英 too once a word, and again after another key, a
  click or a change of mode; nothing is asked for later or waited for, not in
  a password's or private field nor in a terminal (`win/common`'s `program.rs`), and a program that took over 10 ms to tell
  it is not asked for a minute, one that took over 100 ms not for an hour, one run as administrator not at all. A click since the last key, seen by the button's own state (`desk-ui`'s `clicks.rs`; a double click is not, nor a tap of a finger or a pen, which may turn no button), is
  told as a key of no name (`Request::Seen`), with that key and not at the click, as what was typed before it is no part of the next word. One on our own window is none, nor one with the mouse over another window than the one typed in as the key comes, as a keyboard on the screen is worked by clicks.
  The user's shortcuts with Alt, which Windows 11's Notepad and the browsers tell a text service nothing of, are asked of TSF
  by name (`PreserveKey`; the engine writes them to `HKCU`, `held_keys.rs`): the program never gets one, taken or not, so a
  key no keyboard has is sent, or it would open its menu at Alt's release. Those with the right Alt are left alone.
  Before a key that may be a shortcut or pick quick input's ＋添加 (`keys::may_open`) the engine is let bring the settings to the front, as only the program the user is in can let it. A field TSF stands in for looks empty and is taken as one that does not say. Where a program refuses to be read at once it is
  read when it lets it be, and till the first time the keys are its own, as it may be a password's; what cannot be read is
  what it was, and teaches nothing where that is not known. A field that turns into another kind keeps the letters typed, and
  no window stays over one whose keys are the program's. The system's open and close switch, which
  Ctrl+Space turns, is 中 and 英, the icon by the clock the same, and each is set from the engine's answer (`open.rs`,
  `mode.rs`). Our own 英 takes only NATIVE out of the conversion mode and leaves the switch open, as gVim passes on no key,
  Shift included, while it is closed. One a program closes is 英 and stays closed, and its opening goes back to what was
  typed in before; Ctrl+Space, told by its keys held at the change, turns 中 and 英 over (`switch.rs`). Windows turns the switch of a new thread off by itself, as a file dialog's, before anything there has the focus: so it is
  the user's only in a field, once the engine has greeted. Typing keys are read by the keyboard's layout (`ToUnicodeEx`), the others by their virtual key (`keys.rs`).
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
  settings after each opening. 基础词库 (`manage/bases.rs`, over `typist`'s `base_dictionaries`): one change at a time, compiled
  on a thread of its own with the engine typing on what there was; the page asks `bases` for how far it is. A file
  is read on a thread too, `bases.file` answered at once and `bases.read` asked for how far that is and what it found, so that `cancel` is
  heard meanwhile: the settings program asks one thing at a time. A pipe or a folder picked for a file is refused before it is
  opened (`not_a_file`). `in_settings`, said by a settings program again and again while the user is in its window, makes every field
  private until three seconds after the last, or till the last settings program is gone: Linux', whose program a desktop may give another name. What a restore, another
  pack or an input method put on leaves to compile is begun by the loop itself, and the engine is told once two seconds passed
  without a key, as it reads the file through then. While it goes on nothing else moves those files (`bases.busy`). With no pack there is no `Desk`: `Blank` answers the programs then: no key is taken but the
  first letters typed in each in front, which it puts in itself to say why beside them for eight seconds, once in each program (`Field::once`: each time a field is come to where the shell cannot tell the programs apart), and hands the fields open to the `Desk` that comes. `settings.json` that does not read is never
  written over; a button puts it aside. The phone's input methods a computer has not are kept
  beside them (`input_methods_away`: the phone's whole list and what was taken of it) and woven back into a backup at their
  places (`youmo_backup::sent_home`); `hints_off` in it says 单词提示 was not turned on by that restore, as 0.8.0-test.3's did: without it, one on is taken out once, as the engine starts, before
  a setting is written, in what a backup or an undo is given, and after an undo or the rest of a restore an older build began whose settings turn it on (`take_back_hints`). A computer's backup says `build` 2
  (`youmo_backup::COMPUTER_BUILD`): test.3 and test.4 wrote 1, and test.3 its defaults with it, so 单词提示 on in such a one is read as not set. Keys a newer version or a phone has are kept as they are (Schema `platforms`:
  `windows` for what does something there), and go back in a backup.
- `win/` has two typing pipes. One is every program's. The other (`listen.rs`'s `vouched_ends`, `place.rs`'s
  `Door::Vouched`) Windows opens to no app container and nothing below medium integrity, so who comes by it could open the
  microphone itself, and its voice key is taken at its word where it is in front. For the rest the engine looks whether the
  key is down (`System::holds`), which Windows tells it of no key while a program raised above it is in front. The text
  service tries the closed one first. A tap whose messages are over a second old, as of a program that hung, it tells the
  engine to be none (`is_late`).
- `win/`'s **management door** (`engine-win/src/manage.rs`): a pipe beside the typing one, made up and told in the registry
  the same way, under a key no app container may read. Its list lets in the user alone and its label nothing below medium to
  write or to read; whoever connects must also be in the same session, no sandbox, and exactly `youmo-settings.exe` in the
  engine's own folder. Any other end is closed unanswered. The data folder has a label (`common`'s `label.rs`) that lets nothing below medium read it, put on at each
  start of the engine over what is there too, links not followed (what they lead to stays as it is, and the log says so); WebView2's own folder is let be, as its sandboxed
  processes read it. A file is named only by the program's own side: the page can ask for none.
- `desktop/settings` on macOS (`mac.rs`, `mac/`): the same pages in a WKWebView. `door` asks the input method over
  `admin.sock`, and starts it with `open -g` where it does not run, or says at once why it cannot be, or that it
  runs without one; there is no engine in the program. `passed`: a picked file goes through `run/in`, gone as soon as the engine has answered (which has a file it reads on open by then), and a written one through `run/out`, as macOS lets only the
  program its user picked it in at it. `kinds`, which files a page can ask for, is Windows' too. The input method's menu
  leaves the page to show in `run/page`, which the program reads as it comes to the front. `mac/tools/build.sh settings`
  makes the app; `examples/ask` is what the self-test asks by. `removal` takes the input method out, macOS having no
  place to do it: the two apps by an administrator's password (`remove-apps`, a process of its own that is told nothing to run, since any program can start it),
  then, once the engine has seen its file gone, written and let go of `data.lock`, the user's folder but for `engine` and
  `host-data` where the words stay, and after this program's end what macOS keeps by the two names. Until that is done the window does not close and the program does not quit.
- `desktop/settings` (`youmo-settings.exe`): Tauri over the system's WebView2, a thin window; it opens no engine and writes no
  user data. The page is `ui/`, plain modules with no build step, served from the exe, with no Tauri permission
  (`capabilities/window.json` is empty) and a CSP of its own files; it calls the commands of `window.rs`: `ask` (passed to the
  door, anything that names a file refused), `file` (Windows' own dialog, then the engine asked with what was picked),
  `system`, `enable`, `languages`, `licenses`, `diagnosis`, and `download`, which opens one of two pages in the user's own
  browser: the page says `github` or `123`, the addresses are the shared `downloads.rs`' (held to `Const.kt` by its test), and each system
  gives it only what opens an address; where that fails the page shows the address. Navigation elsewhere is refused and WebView2's background networking is off. Raised by an
  administrator (a token with an ordinary one beside it: `common`'s `who::raised`), it and the engine say to be opened the
  ordinary way and end before anything is read, as WebView2's variables and folder are any program's of the user to set;
  with UAC off there is no other way and they run. Texts: `ui/android.js` is made from Android's `strings.xml` by
  `node desktop/settings/test/strings.mjs` (run it after a change of either; `strings.test.mjs` holds them together),
  `ui/own.js` has what Android does not say or says of a phone. One program at a time: a second start shows the first, at
  the page it names (`home`, `quick`). 「设置…」 in the menu of 「中」 has the engine start it.
- **Installed.** Each build has a folder of its own under `Program Files\Youmo\`, named by its version and a stamp never used
  before, as programs keep the DLL they loaded and Windows may still be to delete an older folder at its next start: both
  kinds of DLL, `youmo-setup.exe` and `youmo-start.exe`, as every program and every user runs these. The engine, the settings
  program and their files lie in a folder of the same name wherever the user chose (`<place>\Youmo\<build>`, or here), the
  text pack that came with the installer beside it (`text-<digest>.youmopack`, one for all users: `desk`'s `shared`); both
  are written down in `HKLM\SOFTWARE\Youmo\Builds\<build>` (`Place`, `Pack`) before anything is put there. The text service
  takes an engine beside its own build or in the place written down for the engine's (`engine.rs`).
  `win/setup/installer/youmo.nsi`
  (`win/tools/package.sh` builds it, from a commit; Windows compares `x.y.z-test.N` as x.y.z.N, `-beta.N` as x.y.z.(500 + N)
  and a release as x.y.z.1000, `win/setup`'s `version.rs`, and a beta is made as a release is, with no log) writes the files and has no plug-in, which would be a DLL unpacked where
  the user can write and loaded with an administrator's rights. `win/setup` (`youmo-setup.exe`, an administrator's) does the
  machine's part from that folder: the registration (`common`'s `tip.rs`, which `DllRegisterServer` shares), the system's
  list of programs, every user's task pointed to the new engine (`task.rs`), then `HKLM\SOFTWARE\Youmo`'s `Folder`, the
  floor and the sign-in screen's category.
  The place's folder `Youmo` is made the administrators' (`place.rs`, which also says what places are refused), but one
  above it may be a user's, who could rename it and put another there. So nothing trusts it by its path: `youmo-start.exe`
  (`win/start`), which the tasks, the shortcut and the engine's 「设置…」 run, opens the folder and the program so that
  neither can be moved or replaced (`common`'s `held.rs`), looks at where they truly lie and who may change them
  (`rights.rs`), that it is on the volume written down (`Volume`), and holds them while the program runs; the engine holds
  its folder too. The installer does the same: `youmo-setup place` makes the folder ready, NSIS has a file open in it from
  before `youmo-setup check` looks again until the last is written, `install` holds it itself, makes all of it the
  administrators', flushes it and looks as the starter will before anything points there, and `sweep`, once the new build
  is in use, deletes the builds before by the names in their `files.txt`, never all there is. In a place outside Program Files only
  builds and text packs that this Windows has written down go: another Windows of the computer may have its own there, and
  while a build it does not know lies there no text pack goes. The
  text pack is in the installer as it was published; `install` checks it and writes it STORED, as the engine maps it, under
  its name last, one there that is not whole moved into the build's folder first (`text.old`), as an engine may have it mapped.
  NSIS itself deletes nothing in the place. A build whose drive is away stays written down and goes at a later install.
  The engine and the settings window watch that line (`installed.rs`) and end by themselves once it names another build or
  is gone, the engine after writing down what it learned; the next key or the task starts the new one. Nothing ends a
  process of another user. The user's part is the settings program's (`user.rs`), never the administrator's, who may be
  somebody else: at each ordinary start the engine's task, at the first the input method in the user's list. `youmo-setup`
  runs it as the desktop's user through a task (`task::run_once`). Uninstalling goes the other way round: the tasks, the
  line, then `youmo-settings leave [forget]` as that user, other users' registry where it is loaded, the registration, the
  folders, the floor. Another user's words are never deleted. The version of the installer is `win/Cargo.toml`'s own line, not the
  engine's.
- Kinds of DLL: x64, 32-bit (`i686`, with a registration of its own) and ARM64. Windows on ARM has one registration for
  ARM64 and x64 programs, so there `win/tools/arm64x.py` makes the registered file, an ARM64X one with no code that passes
  on to `youmo_tip_arm64.dll` or `youmo_tip_x64.dll` beside it. The icon is in each DLL, put there by its
  `build.rs`; an installed build registers `Program Files\Youmo\icon.ico` instead, one path for all builds, as the task
  bar goes on with the path it read when the user signed in.
- `engine-win`'s `server.rs` has one thread for the engine. It looks at `settings.json` and for a pack put in after a key or
  a focus with nothing typed, at most once a second, and opens the engine anew only after two seconds without a key: for a
  pack, or for the learning where the one open does not keep it (it then learns in memory): as soon as another process
  lets go of the lock, and every 10 minutes where the lock is free and yet nothing can be written. The
  files Android's APK has beside the pack (emoji, 拆字, OpenCC, 自然码's aux codes, Unicode's names) and the built-in themes'
  packs lie beside `youmo-engine.exe`. Programs' light or dark is read from the registry before what comes with nothing
  typed. The feature `test-key` takes packs signed with the repository's test key: dev builds alone, and
  `win/tools/stage-release.sh` refuses a program with that key in it (`release_keys.py`), and one Windows would show by its file's name, with no icon or as another version (`named.py`). Windows' rules for
  files that are open: a file is renamed over one that is mapped, but no directory is moved while anything in it is
  open, so there `ffi`'s `MappedFiles` reads the user's tables into memory, and renames go through `os-file`'s, which
  waits out a scanner. A file is written beside its place and renamed: under a fixed name in youmo's own folder, where what
  lies at that name is removed first and no link is written through (`create_anew`), under one nothing has where the
  user's files are (`create_beside`). **性能档位.** The other platforms choose 自动 by the CPU's name or facts (`settings`'
  `device::Profile`: MIDR, i8mm, dotprod) or fix it (iOS: `HIGH`); for x86-64 `Profile` knows only `MEDIUM`, unread, so
  Windows must not ask it. Windows starts at `HIGH` and times the models as it has opened (`desk`'s `pace`,
  `Typist::time_models`): on the engine's own thread after the warming, on a fixed text with the context read, five
  readings of six characters on the 4M model and two on the 25M, which is what a key the gate sends on costs. A first
  pass brings the models in and is not counted. The limit is **25 ms**: a space after which words that may follow are
  worked out costs up to six passes, and a program waits 400 ms for an answer (150 ms after a miss, until one came in time, and past 150 ms no more than 1 s in any 3: `wire`'s `link.rs`). The first pass within it ends the timing
  and `HIGH` stays; a pass past 150 ms ends it too, at `MEDIUM`; between them it is timed again, five passes at most (a
  process just started may sit on a small core), and `MEDIUM` if none is within the limit. Keys that wait are answered
  between two passes, and the level changes with no code typed, as the engine drops one then (`Desk::settle`). The
  `MEDIUM` is for this run of the process, said in the log, timed anew at the next start, and only where the level is
  自动, never over the user's own. A core of an i5-1235U's small ones takes 15 ms by VNNI, 21 by AVX2 or SSE4.1 and 95 by
  the scalar loop, so only a CPU without SSE4.1, or one far slower than these, drops.
- `ffi-ios` (`youmo-engine-ios`, `libyoumo_ios.a`): `Typist` and `Opener` exported to Swift by UniFFI (`Keyboard`,
  `Opener`), conversions only. `ios/tools/build.sh` builds the XCFramework, the Swift and the Xcode project (xcodegen,
  `ios/project.yml`); the store's build: specs/data-and-build.md, Resource packs. Its `replay` feature (never in the app's libraries) carries youmo-replay: `ios/tools/replay.sh` runs
  `replayCheck` from Swift on this Mac.
  `methods_door.rs` has the user's input methods (`InputMethods`), each one's keyboard, the tap's place and the words to
  remember. `editing.rs` (through `field_door.rs`) is the field behind `UITextDocumentProxy`: what the engine may delete
  there, and English's word, typed into the field letter by letter. The proxy shows what was written also where the app
  refused it (a full `<input maxlength>`), and an app says nothing of either, so nothing is deleted for the engine but after
  a look (`FieldReady.look`, the controller's `look`): the cursor goes back by one (a page counts
  characters, other fields UTF-16 units, so never over an emoji the proxy shows), the app's textDidChange tells what
  is really there, and it goes on again with the correction, in one turn. Its rules are at the top of the file, held by the
  random fields of `editing/typed_fields.rs` and `editing/typed_words.rs` (`YOUMO_FIELD_RUNS=<n>` for more).
  A panic in a door without `throws` traps in Swift and ends the keyboard, so every one the keyboard's Swift calls runs
  under `panics::calm`, which counts it, keeps its line for Swift's log and answers "nothing happened", but those
  `UNCAUGHT` in `panics/tests.rs` names with their reasons. The test finds the doors by itself, from `src/*.rs` and the
  Swift of `ios/Keyboard` and `ios/Shared`, and panics in each: a new one is called there or named in `UNCAUGHT`.
  Without 允许完全访问 (asked as each field starts, `Shared.tellAccess`) iOS lets a keyboard read the App Group and not write
  there: the engine opens on a copy of the user directory in the extension's own temporary one (`WordsCopy`: it writes where it
  reads; made at each open, its process's alone by a lock beside it, gone at the close, and one whose process ended first at
  the next open), told of no field to learn from, the settings are `ReadOnlySettings` (the
  group's, by the defaults system or else its plist; a change held in memory), the marks of `themes::guard` are in the
  extension's own directory until the group takes them (`guard::marks`), the pasteboard is not asked, and `FullAccess` has
  the sentences said. The simulator's sandbox does not enforce this; the tests make the directory read-only.
  The app's restore writes the settings through the App Group's `UserDefaults` and believes what it reads back, never
  `synchronize()`: on a phone that is false for any App Group (its any-user part is refused; a simulator allows it), and true
  for a value the system then drops. What is read back is this process's own view; the file follows within some 10 s, and
  is waited for only with under 1 MB free or after an attempt that ended for want of room (`Restores.write`). Else a gap
  remains: the crate's journal is on the disk at once with the step done, so a power cut (not the app's end) before the
  file is written, or a file the system cannot write with room free, leaves the old settings and no restore to go on with.
  The keyboard's panels (`ios/Keyboard/Panels`: emoji, the whole list of candidates,
  a held candidate's menu, the idle bar, the clipboard) are laid by `KeyboardPanels`; `menu_door.rs` and `panels_door.rs` hand them the
  typist's and the board crate's rules, and the keys' words for VoiceOver (`a11y_words`, one table for the three platforms). The list a held key opens has no elements: `PopupOpen::said` gives what is announced as it opens and as the finger slides. A panel with keys is a board of the scene's:
  `panel_layout` gives the shared layout a slot for its view, `theme_board_layout` the theme's own of it (specs/keys.md).
- `ffi-mac` (`youmo-engine-mac`, `libyoumo_mac.a`): the macOS input method's engine and what its shell (`mac/`) decides,
  exported to Swift by UniFFI. `engine`: `mac_open` starts `desk-socket`'s `serve` on a thread of its own, and `MacEngine`
  speaks to it through `wire`'s `Link` over `inside`, so a key waits 400 ms at most (150 ms just after a miss); its answer (`MacShown`) is only what
  goes into the program's text and whether there is a window. A key the program gets ends what is composed first; an
  engine that answers no more leaves the letters without their spaces, and the rest of that word is the program's. The
  window is `board`'s, measured by the shell (`MacMeasure`). `MacWindow` has with its scene where each item and arrow is and
  what a screen reader is told; what the mouse did comes back as `MacDid`, by the page it was on. A click begins another word, and is told as a key of no name (which also parts two words 加词 would join),
  as is a letter the engine does not get, so that a Shift held with it is no tap. `border`: no panic reaches Swift, where
  its message, which may quote what is typed, would go into the crash report; the letters go in as for an engine lost. At the first letter of a word the text before the cursor is
  asked for and told (`Request::Before`), in no password field, terminal or unknown program; a
  client may only be called on the main thread, so the key waits for it, and a program that took over 30 ms is not asked again
  for a minute. macOS may activate another field inside that wait: the key is then its program's. `faults`,
  behind a feature, is what the self-test breaks. The rest is values in and values out. `keys`: an event as fcitx's keysym and states, with
  Windows' virtual key beside it, by which every computer keeps its shortcuts: a letter or mark by what the layout has on
  the key, a digit by the key's place; a Shift is down or up by its own device bit. `field`: a password by the program and
  by who has secure input on, another program's only where that is one of its own, behind and by another name. `fields`: which field is typed in, by its program and name, as macOS may drop and remake a
  controller, or end and begin a session, at every key; a field let go is left after 150 ms or once another is typed in.
  `place`: the caret's line from points to px of its screen and the window's corner back, a caret on no screen not believed.
- `board`'s `letter_board`: what the keys of the 14 and 18 keys, the nine keys (pinyin, 双拼, English) and the two zhuyin
  keyboards send, on all three platforms; `parity/keys/letter-board.tsv` holds each press, and the app's
  `LetterBoardParityTest` holds Android's keyboards to the same file. Android asks it through `letter_door.rs`
  (`RustLetterBoard`), HarmonyOS through `ffi-ohos`'s `boards`.
- Whether typing goes on, as the touches need it, is `board::typing::TypingClock` (all three platforms; Android's through
  `RustTypingClock`, iOS's and HarmonyOS's inside `Touches`, told by `typed(composing)`, a letter by `letter(at)` in the
  touches' clock): `typing(now)` (something typed or a letter's report to come, at most `LETTER_WAIT`, 500ms, where none
  comes) gates 笔画筛选, with `page_stroke::Draws::keys` (Android's through the same door), and `key_swipe::guard`, which
  makes a text slot's or a `KeyCommand::edits` command's swipe `Outcome::Swallowed` on a key a stroke starts on; it is
  read at the key's down and kept to its lift (`KeySwipeTouch`). The code emptied (a pick, ⌫ to nothing) ends it at once. `stroke_lift::StrokeLift` turns 筛选灵敏度's stored name into pixels of the pressed key's height
  (0.32 / 0.48 / 0.8, clamped 16–64dp); `key_swipe::has_stroke_command` (a swipe down, or left or right while on, set to a text or command) is 只从没有下滑命令的键起笔's test, asked at a
  stroke's down (`board_touch::Port::key_only`). These (the guard, the key-height lift, the plain keys, a held quick stroke's flush and its tap only where its key
  still is) are not in ime-core's Kotlin: `GlideInputTouch` and `KeySwipe` keep the 0.7.2 rules, so replay and parity do not see
  them; the board crate's tests and the app's JVM UAT do.
- The keys' touches past Android are one state machine, `board::key_touches::Touches` (scripted fingers in its tests), with
  `popup_open` for the open long press: HarmonyOS's `ffi-ohos/src/touch_door.rs` and iOS's `ffi-ios/src/touch_door.rs` are its doors.
  One call per touch event; it answers the time to wake it, and what there is to do is fetched only where there is something.
  A platform names the commands it does (`DONE`): a swipe of any other does nothing, and `key_slots` draws no mark for
  it. iOS's `KeyFingers` hands UIKit's fingers to it, `SceneTouches` shows and does the answers, `FieldGestures` is what
  the space's slide, ⌫'s swipes and the commands do through a document proxy; `ffi-ios/src/clears.rs` keeps 清除's text for
  恢复, `ffi-ios/src/field_walk.rs` finds by moving the cursor what the proxy does not show (specs/pitfalls.md). Rust's own time windows on iOS (the field's `editing.rs` windows) read the clock the keyboard gives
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
- `themes` (`youmo-themes`): the user's themes where the app keeps them by id (iOS, HarmonyOS; Android's `ThemeFilesManager`
  keeps them by name): listed, imported, exported, restored; the platform decodes images and opens fonts (`Codec`).
  `skins` makes another input method's skin a theme's files, for Android too (`ffi`'s `skin_door`).
- `skin-zip` (`youmo-skin-zip`): another input method's skin file unpacked in memory, a ZIP spoiled against unpacking too
  (specs/themes.md); for `themes` and `ffi-web`, so it takes the GB18030 table from its caller (the engine's, the browser's) and
  not `core`, which the page's wasm must not carry. `names`: which picked files are themes and which skins.
- `golden`: the reading and recording of the golden files under `parity/`, for the crates' tests.
- `kept` (`youmo-kept`): the quick phrases (`phrases`, Android's files) and the clipboard's items (`clips`) where the app
  and the keyboard are two processes, for `ffi-ios` and `ffi-ohos` (their `kept_door`s): one lock file a directory, held
  for a change alone on iOS, nothing written over what did not read. The host's 简繁 and 标点 files (`confs`, the desk's
  too) are written with only what this host turned: a change refused stays owed and goes over the file once it reads, a
  file that is no settings file is first copied beside itself (`.broken`), and `desk/src/home.rs` tries again by time
  (2 s, then slower to a minute) and as the engine ends. A restore leaves a backup's favourites beside the
  clips (`TO_MERGE`); the next read takes them in under the lock, the newest first while there is room (2 MB of text on
  iOS), and counts those left out for the app's page. A restore takes in those of the one before it first, its own going
  over them, and before it holds the three locks (`LearningHold`, `StoreHold`): under them it would wait for itself. A
  failure is one of `files::Trouble` (busy, full, unread; ArkTS's `keptTrouble` of its message, Swift's
  `TypingError.Kept`): of unread alone (broken, of a newer version, a directory; not what the system does not give now) is a
  clear, favourites too, named as the way out. Where they cannot be taken in for want of space, a read shows the clips without
  them; a backup (`for_backup`) fails. Those that do not read themselves are put aside, which is told once (`lost`). An undo
  first gives those still waiting a name no restore has (`keep_restored`), whether or not the clips read. `lists`: 自定义短语 and
  常用词 (`host/pinyin/`), one lock for both: a page writes over only what it read (`put_list`; else it says so and reads again), and what the keyboard deletes from a held
  candidate is taken out of the file as it is then (`Typist::keep_lists`, `list_merged`); with no file yet, what each had read
  (HarmonyOS's old preferences key) is all there is. HarmonyOS reads the phrases' file at generation 0 too: a built-in date
  deleted before the app saved any made it. `panel`: 快速输入 opened with the files as they are,
  the clipboard's 切词 and search by the engine's words and readings. What a clip holds for the panel's 号码 链接 地址 is `board`'s
  `clipboard_kinds`, told anew each time the panel opens and kept nowhere. What is in
  doubt is told: one missed has to be hunted for, one too many is passed over. Its sets of made-up examples
  (`board/tests/data/clipboard_kinds*.tsv`) hold how many are found, a rule being worked on against the first alone, and
  `lib/ime-eval/data`'s ordinary text holds that under 5% of it is of any kind. The user's own folders of 收藏 are names
  alone, in the order shown (`folders` in `clips.json` and `favorites.json`, `folder` in each clip of one): the rules in
  `board`'s `clip_folders`, a name's in `host`'s `quickphrase_book::files::clip_folder`. Both files stay `v` 1: 0.8.0 passes
  over the fields and, writing `clips.json`, drops them with no clip lost, while of a `v` 2 it would read nothing. A name a
  backup may not have is no folder, nor is one past the 1000 a restore brings them to: no favourite is lost for it, nor
  left out of a backup, where the names have the room the favourites leave. Only a new folder or a restore makes a name: a
  clip put into one renamed or deleted meanwhile stays as it is (`no_folder`). A deleted folder's undo (`ClipFolderUndo`) names the clearing
  it is of, so none brings a name back after one.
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
  assemble whose APK lacks `libyoumo_engine_ffi.so` or `libjnidispatch.so` for an ABI, or any of whose libraries has a
  `PT_LOAD` aligned below 16 KB (the ELF headers read: legacy packaging compresses the .so, which `zipalign -P 16` skips). The app's
  JVM tests type on it; `EngineBridge` makes it through
  `RustEngineSetup` under Robolectric too, with JNA's doors alone (`jni` off: a library file's JNI natives bind in one class
  loader a JVM, and Robolectric has one a sandbox; `RustEditing`, which holds no engine, runs there on a copy of the file).
- `replay` (`youmo-replay`): the scripts of six layers replayed from a library — `engine` (`parity/engine`'s), `host`
  (`parity/host`'s, the app's module files around a `HostCore`), `scene` (`> shot <facade/shots.json shot>` → SceneText), and the board crate's `editing`, `touch` and `bar` (`parity/editing`,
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
  it reads, for a device without a checkout). Where it runs: `cargo test` (CI's x86_64 `rust` job and the arm64 one), the
  JVM's `RustReplayTest` (`verifyCore`), Swift's `ios/tools/replay.sh` (CI's `swift_replay.yml` on a hosted Mac, when what
  the replay reads changes); HarmonyOS's N-API has no host build, so its replay is checked on an emulator or phone, not in CI.
- `ffi-web` (`youmo-engine-web`): the Scene for the theme maker's page as a wasm module (specs/testing.md, the engine in
  the page), `skins.rs` its skins' and 3.0 themes' questions. It turns on `youmo-scene`'s `sealed-skins` (Sogou's key),
  so no other crate may depend on it; `ffi` has the feature too, off by default, for Android's builds alone.
- `scene` (`youmo-scene`): the keyboard's drawing engine: layouts, themes and skins read, checked, written and drawn, for every platform;
  `SceneText` is its snapshots' words.
  A layout's check (`layout/check/scenes.rs`) goes through some 100 sizes and inputs, but draws a board once for all inputs that
  show the same rows at the same size: a restore checks many layouts, on a phone. `expand::Asks` says what the rows read of
  the input, so a binding or condition that comes to read more of it changes there too, as does the drawing's own
  (`tests/layout_check.rs`, `scenes_alike_to_the_check_are_drawn_alike`, draws each and compares).
  - `look/`: a theme 3.0 (the json before theme.xml), Android's and the page's.
    `reader` reads its json strictly, `writer` writes it (`write` as the page's file has it,
    `saved` as Android's file has it, which differs only in how control characters are escaped), `theme` makes it a theme 4.0
    (`LookTheme`), `older` reads a file as Android does (kotlinx's looser JSON, 1.0–2.1
    brought to 3.0) and says why not in four kinds, no sentence. Names stay UTF-16 until written: JSON can name half a
    surrogate pair, which tells two keys apart in Kotlin and is `?` in its files. Limits: a 3.0 file's are Kotlin's
    (1,000,000 characters, 32 deep, a string 4,096, `Keys::MAX_OVERRIDES` or the caller's); `older` takes 4,000,000
    characters before its white space goes, where Kotlin has only its memory, and 400 deep as kotlinx does.
    A change to a rule here changes Kotlin's (`scene/look/`) with it, and the golden of specs/testing.md.
- `eval` (`youmo-eval`): the measurements: typing the sets on each keyboard, the learning, voice's, the releases' reports
  (its usage lists the commands; lib/ime-eval holds the sets and scripts).
- `dict` (`youmo-dict`): the engine data's compilers, which the app's build runs.
- `parity`: the golden files.
