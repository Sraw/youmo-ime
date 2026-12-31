# youmo-ime, 幽默输入法 (branched from fcitx5-android; never merged upstream)

Free to restructure; upstream compatibility is not a constraint.

This page is the summary. The long form is [`specs/`](specs/README.md): architecture, the engine,
the app, data and build, testing, conventions, pitfalls. Read the page for the area before changing
it, and keep it true. What a user sees and every setting: [`docs/`](docs/README.md), updated with
any change to behaviour or settings.

## Where code goes

- `lib/engine-rs` — the Rust workspace, outside Gradle, under all three platforms (specs/rust-engine.md). **Decision logic
  belongs here**: `core` the only engine, `host` the input method framework, `board` the keyboard's own rules (cursor/composing
  tracking, gestures, key policy, state machines), `voice`. Android calls it through `lib/engine-binding`.
  Its answers are held by golden files (`lib/engine-rs/*/tests`, `parity/`). The engines the app's JVM tests make (`EngineBridge` through `RustEngineSetup`,
  `TinyEngine`, `TestRustDoors`) are Rust's, the host's build of the library, JNA's doors alone under Robolectric;
  most keyboard tests (`KeyboardHarness` on `FakeHostApi`) have none. A library
  that does not load leaves the keyboard unable to type Chinese, said above it; a change to decoding re-records the golden files (`PARITY_RECORD=1 cargo test`).
- `lib/ime-core` — plain JVM module (`java-library`, no Android on the classpath): the plain values that pass to and from
  the Rust crates, and what only Android decides. Written so it is testable in milliseconds. Guarded by animal-sniffer (Android API 29 surface)
  and a Kover floor (77% overall).
- `app` — Android glue: Views, the `InputMethodService`, preferences, file-backed managers,
  `core/` (`KotlinHost`, which runs the Rust host (`lib/engine-rs/host`, through `HostSeam`/`RustHostDoor`) on one thread; ime-core's `host/` keeps the values that pass: keys, options, the profile). The service's editing session is Rust's too (`lib/engine-rs/board` through `RustEditing`). Keep it thin: read prefs / Android state, pass *values* to the Rust
  crates, apply the returned decision.
- One APK, no dictionaries or models in it (only the silero VAD both voices use and the built-in 自然码 aux-code table, `auxcode.data`): they are the two **resource packs** the user imports
  (`dev/design/060-asset-packs.md`; specs/data-and-build.md). The 文字包 (pinyin, English, 形码,
  strokes, sentence models, handwriting) and the optional 语音包 (sherpa-onnx streaming, X-ASR
  fine-tuned, the polish tagger; `VoiceDataPlugin`; or the enhanced one, Fun-ASR-Nano on `lib/funasr`, `engine: fun`) are made by `AssetPacksPlugin` (`:app:packs`),
  Ed25519-signed; `youmo-pack`'s shelf (`lib/engine-rs/pack`, through engine-binding's `RustPackShelf`) checks and installs them, `PackStore`/`AppData` (app
  `data/pack/`) read them. Without the text pack the keyboard is `PackGateView`; without the voice pack
  the microphone says so. `RECORD_AUDIO` is asked for on first voice use. JVM tests get packs from
  `TestShelves` (KeyboardHarness installs both; the app's Rust shelf, a new status object each read); devices through the debug build's `PackImportProvider`.
- Pattern to follow (see `board`'s `pending_input.rs`, `layout_switch.rs`, `backspace_swipe.rs`):
  a pure type, preferences passed in as arguments, a test beside it; in Kotlin no `AppPrefs`, no `Context`.
- Deliberately **not** done (measured, see `dev/archive/PLAN.md` P6 if present): an `ImeHost` interface
  over the service, injecting `AppPrefs` everywhere, a DI framework change.

## Commands

| What | Command |
|---|---|
| Everything CI checks, one list for CI and local runs (`verifyCore`, `verifyScene`, `verifyApp`, `verifyApp29`, `verifyPlay`, which makes the text pack; not the APK nor `:lib:ime-eval:uatTest`) | `./gradlew verify` |
| Whether the three platforms compile, their tests' sources too: **before a branch is merged**, as neither `verify` nor CI builds the HarmonyOS, iPhone and Mac apps (a part at a time: `rust`, a minute, `android`, `harmony`, `ios`, `mac`; exit 1 failed, 3 something this machine cannot build) | `tools/check-platforms.sh` |
| Core logic tests + API-level check + coverage floors | `./gradlew :lib:ime-core:check` |
| Drawing engine tests; snapshots anew: `PARITY_RECORD=1` before it | `cargo test -p youmo-scene` (in `lib/engine-rs`) |
| Its values as the app has them: tests, API-level check, coverage floors | `./gradlew :lib:keyboard-scene:check` |
| The theme maker's engine (the Rust scene as wasm, rustup's `wasm32-unknown-unknown`; specs/testing.md), then the page's node tests | `./gradlew :lib:keyboard-scene:youmoEngine`; `node --test web/theme-maker/test/*.test.mjs` |
| App JVM tests (Robolectric where needed) | `./gradlew :app:testDebugUnitTest` |
| The same at SDK 29 (Android 10, minSdk: must keep working; specs/testing.md) | `./gradlew :app:testDebugUnitTestAt29` |
| Engine UAT replay (uat/ cases through Engines with the app's data; not in check, minutes the first time) | `./gradlew :lib:ime-eval:uatTest` |
| The two resource packs (signed with `youmo.packKey` of local.properties if set, else the committed test key, which only debug and benchmark builds trust; the voice pack needs `youmo.voiceModelDir`, absolute or `~/`, in ~/.gradle/gradle.properties: without it `:app:packTextPack`, the text pack alone) | `./gradlew :app:packs` → `app/build/packs/` |
| A release's downloads: the APK, the text pack and both voice packs, each a file of its own, and which packs changed (the release key; needs `youmo.voiceFunModelDir` too) | `./gradlew :app:releaseBundles` |
| The enhanced voice pack (Fun-ASR-Nano; `youmo.voiceFunModelDir` in ~/.gradle/gradle.properties, like the voice pack's) | `./gradlew :app:packVoiceFunPack` → `app/build/packs/youmo-voice-enhanced-v<N>.youmopack` |
| The Fun-ASR runtime's C++ unit tests on this machine (no model; CI runs it; `host-golden.sh` against funasr-cli needs the model) | `lib/funasr/host-test.sh` |
| The Rust engine's binding (`lib/engine-binding`, the host's build of `lib/engine-rs/ffi`; the app's .so per ABI by cargo-ndk, release with cargo's release profile, each APK checked for both .so and 16 KB alignment), its Kotlin bindings and their JVM tests; debug and benchmark builds answer `adb shell content call --uri content://<package>.rust.engine --method get` (panics, the scene's too, restarts, a load failure, the mapped files) and `--method slow --arg <ms>`. Every build needs cargo (`-Pcargo=<path>` where it is not on the PATH), the APK also cargo-ndk (`~/.cargo/bin`) | `./gradlew :lib:engine-binding:test`; `./gradlew :app:assembleDebug` |
| Import the built packs into a debug build on an emulator (`--no-voice`: the text pack only; `--voice-fun`: the enhanced voice pack for the voice one; installs the debug APK first; a phone imports in Settings → 资源包) | `uat/tools/uat.py packs --port <port>` |
| The Rust engine's tests, golden files included (in `lib/engine-rs`; CI also runs `cargo fmt --check` and clippy) | `cargo test` |
| The golden files anew after a deliberate change to decoding, then read `git diff` | `cd lib/engine-rs && PARITY_RECORD=1 cargo test`; those the app's tests write (`ink-typed*`, the candidate frames): `./gradlew :app:testDebugUnitTest --tests '*InkKeysParityTest' --tests '*CandidateFramesParityTest' -Pparity.record=true` |
| The iOS build: the Rust engine as an XCFramework (`lib/engine-rs/ffi-ios`, rustup's `aarch64-apple-ios` and `-ios-sim`), UniFFI's Swift, the Xcode project from `ios/project.yml` (xcodegen, brew), the app and its keyboard for the simulator; then the keyboard typed on a headless simulator by XCUITest, with screenshots and footprints (a device needs the Apple Developer Program; Xcode 27.3, xcodegen 2.49.0; `build.sh app` refuses an engine library of other sources); youmo-replay's cases through the Swift binding, compiled for this Mac | `ios/tools/build.sh`; `ios/tools/sim-test.sh <text.youmopack>`; `ios/tools/replay.sh` |
| The iOS tests by tier (the build first): the unit bundles and the in-process keyboard harness, minutes; the smoke set of UI tests; smoke and everything, sharded over as many simulators at once as free memory allows (at most `SIMS=4`, by `ios/tools/sim-test-par.sh`; `SERIAL=1`: on one; specs/testing.md) | `ios/tools/sim-test.sh <text.youmopack> unit`; `… smoke`; `… full` |
| The macOS input method (`mac/`): its Rust (`lib/engine-rs/ffi-mac`), the app signed ad hoc, the settings program, their tests, and the self-test that types with the real engine and pack, all over ssh; nothing is installed or registered (`ENGINE_DATA`: another checkout's `app/build/generated`) | `mac/tools/build.sh [rust\|app\|settings\|test\|settings-test\|self <text pack>]` |
| The App Store's iOS build, unsigned and checked (`TEST_PACK=1` takes a text pack signed with the test key; `sign`/`upload <config>` with an account); the same arrangement typed on a simulator, without 完全访问 and with it | `ios/tools/release.sh`; `CONFIGURATION=Release RELEASE_HOOKS=off TEXT_PACK=<pack> ios/tools/build.sh app`, then `CONFIGURATION=Release ios/tools/sim-test.sh <pack> fresh`; its checks' own tests `python3 ios/tools/test_release.py` |
| The HarmonyOS build: the Rust engine's N-API library (`lib/engine-rs/ffi-ohos`), ohpm, hvigor's unsigned HAP (DevEco Studio 26.0.0's SDK and tools, rustup's `aarch64-unknown-linux-ohos`; the emulator takes the unsigned HAP, a phone the signed one, signed from `~/.ohos/config/youmo-signing.json` outside the repo; harmony/README.md) | `harmony/tools/build-hap.sh`; youmo-replay's cases through N-API on the emulator: `harmony/tools/replay.sh` |
| HarmonyOS's version from `Versions.kt` into `app.json5` (after raising `baseVersionName`, or `write <n>` for another upload of a version); AppGallery's `.app`, unsigned and checked, or signed (`sign <config>`, at the tag `hm-v<version>-<code>`) | `harmony/tools/version.sh write`; `harmony/tools/release.sh` |
| A release of any platform keeps its package with its symbols (mapping, dSYM, source maps, unstripped libraries), checked to be there, in `releases/<platform>-<version>-<build>/`, `-unsigned` after it for an unsigned one (`YOUMO_RELEASES=<dir>` elsewhere: a worktree's goes with it) | done by `:app:releaseBundles`, `:app:bundlePlay`, `harmony/tools/release.sh`, `ios/tools/release.sh` |
| The HarmonyOS keyboard harness on an emulator (hypium in `entry/src/ohosTest/ets/harness`: `Typing`, `KeyboardActs` and `Touches` on a `FakeField`, the real engine and text pack, a virtual clock; strict, every case must reach its end; harmony/README.md), then the uat cases it asserts by `// @Uat` | `harmony/tools/harness.sh [unit\|<Class>/<case>]`; `uat/tools/uat.py harmony-unit`; ArkTS's unit tests on this machine: `hvigorw test …` (harmony/README.md) |
| Linux (`linux/`, its own workspace: fcitx5's addon and the engine's process): checked and unit-tested on the Mac; compiled and typed in without a screen in a container on the home server (linux/README.md) | in `linux/`: `cargo clippy --locked --all-targets --all-features -- -D warnings`; `cargo test --locked --all-features`; `linux/test/compile.sh <results>`, then `linux/test/in-box.sh deb12 1200 <results> dbus-run-session -- python3 headless.py` |
| The Windows port (`win/`, its own workspace; specs/rust-engine.md): checked and built on the Mac by cargo-xwin, its tests run on Windows (CI, specs/testing.md); a dev build for the test VM | in `win/`: `cargo xwin clippy --locked --all-targets --all-features --target x86_64-pc-windows-msvc -- -D warnings`; `cargo test --locked`; `win/tools/stage-dev.sh` |
| Voice on Windows x64: the recognizers' library, made on the Mac (`ORT`: the finished onnxruntime, taken by its checksum; `win/tools/build-ort.sh` is how it was made, not run otherwise), then an installer with it (`fake`: made-up words, `wav`: hears a recording, both for tests) | `ORT=<folder> win/tools/build-voice.sh`; `VOICE=real win/tools/package.sh x64 [<text pack>]` |
| Static analysis (syntax rules only; type resolution doesn't work here) | `./gradlew detekt` |
| Accept current findings after a deliberate batch (run alone, not with `detekt`; `:<module>:detektBaseline` for one module, bare `detektBaseline` rewrites every module) | `./gradlew :<module>:detektBaseline` |
| The testbed app (every kind of field and app behaviour, for emulator and phone tests; uat/TESTBED.md) | `./gradlew :testbed:installDebug` |
| App coverage (report only, no floor) | `./gradlew :app:koverLogDebug` |
| Engine data into the text pack (part of `:app:packs`; downloads libime's sources, the mixed model of this fork's release `engine-data-*` and the curated new-word pack of `words-*`, SHA-256 checked, once) | `./gradlew :app:compileEngineData` |
| A new `engine-data` release's files (CommonCrawl crawl, cleaning, mix, new words, evaluation; ~100 GB down, an hour on a rented 16-core box via `dev/training/jobs/engine-data.json`) | `TOOL=… DICT=… EVAL=… SETS=… lib/ime-dict-tool/engine-data.sh <work dir>` |
| Sentence models into the text pack (part of `:app:packs`; fetched from this fork's release `sentence-models-*`, SHA-256 checked) | `./gradlew :app:copySentenceModels` |
| English's words and model into the text pack (part of `:app:packs`; the arpa of this fork's release `english-data-*`, SHA-256 checked, compiled) | `./gradlew :app:compileEnglishData` |
| A new `english-data` release's arpa (FineWeb sample-10BT shards, ~3 min, 7 GB resident; its manifest says which), then pruned (~1 min, 3.3 GB) | `JAVA_OPTS=-Xmx9g ime-dict-tool english-lm -o full.arpa --known en_dict.fscd --tokens 300000000 <shard.parquet>...` (`en_dict.fscd`: fcitx's spell dictionary, no longer in the repo; `spell-dict/en_dict.fscd` of github.com/fcitx5-android/prebuilt at 86ce2c95, SHA-256 4f1a4416ed0ce8ba7d13c9280bf6f83e66cee3903b330e5e1d136288fa841452, https://raw.githubusercontent.com/fcitx5-android/prebuilt/86ce2c95d42f1132746fbf60c278193aa1f4b758/spell-dict/en_dict.fscd); `JAVA_OPTS=-Xmx6g ime-dict-tool prune -o english.arpa --lm full.arpa --threshold 3e-8` |
| English typing measured: committed as meant, wrongly corrected, slips fixed, words offered before a key (`--keys nine`: the nine keys; `--hand s0.2`: taps with a place, read and not) | `youmo-eval english <english.data> lib/ime-eval/data/english.txt [--keys nine] [--hand s0.2] [--misses <out.tsv>]` |
| English glide typing measured on simulated paths: first, first three, time a word | `youmo-eval english-glide <english.data> lib/ime-eval/data/english.txt [--wobble 0.3] [--misses <out.tsv>]` |
| Pinyin glide typing measured the same way, a dictionary word at a time (`--word nihao`: one clean path's readings; 双拼, the nine keys, a table's codes instead) | `youmo-eval pinyin-glide <pinyin.data> lib/ime-eval/data/pinyin-chat.tsv [--shuangpin Ziranma \| --keys nine [--fuzzy off\|all] \| --table <wbx.data>] [--misses <out.tsv>]` |
| A table typed on keys of several letters (18, 14, nine, or a layout's own groups): first, in five, whole sentences, keys a character, a key's time (specs/testing.md) | `youmo-eval table-grouped <table.data> <pinyin.data> lib/ime-eval/data/pinyin-chat.tsv --table wubi98 --keys 14 --tier low` |
| 整句连打, codes typed on end: the sentence first and in five by short, whole or single characters' codes, on the 26 keys or on keys of several letters, a key's time (specs/testing.md) | `youmo-eval table-sentences <table.data> <pinyin.data> lib/ime-eval/data/pinyin-chat.tsv --table wubi --keys 26 --half held-out --tier medium --models <dir>` |
| What learning does to a table, and what a key costs with thousands of the user's own words, through the app's `Engines` (`<data>`: an unpacked text pack or `app/build/generated`; texts and labels are paths, none in the repo; specs/testing.md): first places wrong and gained for one who types the fixed order by heart; words got by typing characters apart, and the codes they stop from committing themselves; a key's time (nothing else running) | `youmo-eval table-blind <data> <text>...`; `youmo-eval table-words <data> <text>... --labels <labels.tsv>`; `youmo-eval key-times <data> lib/ime-eval/data/pinyin-chat.tsv` |
| 辅助码直接接着打 on against off: characters shown that change and sentences right for one who types no codes (`--codes on`: where one who does finds the character; `--touch`: with slips); fails past its bounds (specs/engine.md) | `youmo-eval aux-direct <pinyin.data> lib/ime-eval/data/pinyin-chat.tsv <auxcode.data> [--scheme <name>] [--tier low\|medium\|high --models <dir>] [--limit <n>]` |
| Where a syllable tapped lists the character meant, sentences typed and their wrong syllables tapped, each keyboard of several letters a key; the tap's time | `youmo-eval mark-readings <pinyin.data> <stroke.data> <out.tsv> lib/ime-eval/data/pinyin-chat.tsv [--half held-out] [--tier low\|medium\|high --models <dir>] [--limit <n>]` |
| Voice post-processing measured on recorded stretches (voice-eval's `seg_app.py <set>`, `ENDPOINTS=1` for the app's endpoint segments: the recognizer and rerank, each segment's n-best and time; no recognizer runs here): CER, written CER, marks P/R/F1, ends | `youmo-eval voice-post <seg-<set>.jsonl>... [--source app\|top\|tagged] [--tagger <polish-tagger.json>] [--guard on\|off] [--fun-marks strip\|keep] [--misses <out.tsv>] [--texts <out.tsv>] [--writing units[,<rules.txt>]\|<rules.txt>] [--words <lib/ime-eval/data/voice-words/words-*.tsv> --data app/build/generated/engine-assets [--bonus <added>,<learned>] [--picked <out dir>]]` (the user's words: lib/ime-eval/data/voice-words/README.md) |

Unit tests need no NDK or CMake (the repo has no submodules); they need python3 (the app's, `:app:rustLicenses`) and cargo for the Rust binding (the app's JVM tests
and `:lib:engine-binding`'s build it for this machine, `cargoHostFfi`), the APK also cargo-ndk. Instrumented tests (`HostTest`, `SoftKeyboardTest`)
need an APK build and an emulator; CI runs them weekly / on PRs labelled `emulator`.

## Conventions

- New logic gets a unit test in the same change. Prefer fakes over mockk: `FakeEditor`
  (ime-core testFixtures) and `FakeHostApi` (app test sources). `FakeEditor` is held to the real
  `BaseInputConnection` by a contract test; `FakeHostApi` is not (the real `KotlinHost` needs the engine's data), so keep
  it dumb: store config, record calls, simulate no input.
- `unitTests.isReturnDefaultValues = false` on purpose: a JVM test that reaches an android.jar
  stub should fail loudly. Anything needing the framework runs under Robolectric.
- `HostApi` (its parts `TypingApi`, `EngineSettingsApi.imOptions` and friends) is `suspend` and runs on the fcitx thread.
  Do not wait for it on the main thread: `HostConnection.cached` reads what the host keeps, `runOnReady` asks it from a
  coroutine. `runImmediately` blocks, and is for the save as the phone shuts down only.
- detekt findings are frozen in `config/detekt/baseline-*.xml`. New code must not add to them;
  don't regenerate the baseline just to silence a new finding.
- Comments are short and say *why* only (a bug that bit, an Android quirk, a hidden coupling): one sentence,
  two at most. No history, dates, review or design-page numbers, nor what the code or the name already says;
  git and `dev/` keep the stories.
