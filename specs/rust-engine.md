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
  crate's `Language` trait.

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
- `kernel` (`youmo-engine-kernel`): youmo-matrix's C++ kernel as that `MatrixKernel`, the one crate besides the
  bindings with `unsafe`: SDOT where the CPU has dotprod (detected at run time) and the columns are 16s, NEON's
  widening multiplies (MLAL) for several vectors, else the scalar loop; the scalar bits on each, held by its tests,
  and `cargo bench -p youmo-engine-kernel` times them on the models' shapes.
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
  `RustTypingClock`, iOS's and HarmonyOS's inside `Touches`, told by `typed(composing, at)` in the touches' clock):
  `strokes_ok` (something typed or a letter's report to come, at most `LETTER_WAIT`, 500ms, where none comes) gates
  笔画筛选, with `page_stroke::Draws::keys` (Android's through the same door), `guarded(now)` (that, or the code emptied
  under `TYPING_GRACE`, 700ms) gates `key_swipe::guard`, which makes a text slot's or a `KeyCommand::edits` command's
  swipe `Outcome::Swallowed` on a key a stroke starts on; it is read at the key's down and kept to its lift
  (`KeySwipeTouch`). `stroke_lift::StrokeLift` turns 笔画筛选灵敏度's stored name into pixels of the pressed key's height
  (0.32 / 0.48 / 0.8, clamped 16–64dp); `key_swipe::has_stroke_command` (a swipe down, or left or right while on, set to a text or command) is 只从没有下滑命令的键起笔's test, asked at a
  stroke's down (`board_touch::Port::key_only`). These three (the guard, the key-height lift, the plain keys) have no
  Kotlin oracle: ime-core's `GlideInputTouch` and `KeySwipe` keep the 0.7.2 rules, so replay and parity do not see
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
