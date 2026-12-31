# Testing

A change is done when its tests pass, the checks pass, and, where it touches what a user sees or
how the engine ranks, it has been measured or tried. Reporting "done" on a change that was only
compiled is not done.

## The layers

| Layer | Where | Run | For |
|---|---|---|---|
| ime-core unit tests | `lib/ime-core/src/test` | `./gradlew :lib:ime-core:check` (tests + animal-sniffer + Kover floors) | every decision Kotlin still makes; milliseconds each |
| Drawing engine tests | `lib/engine-rs/scene/tests` | `cargo test -p youmo-scene` | parsing, cascade, placement, hit, marks, layouts' and themes' checks, skins; scene snapshots in `lib/keyboard-scene/src/commonTest/data/snapshots` (qwerty in every form, the other boards in block, split and landscape; the layout maker's examples in block only), the texts written (`data/writer`, `data/look-theme`) and the skins' corpus, written by `PARITY_RECORD=1 cargo test -p youmo-scene` and compared otherwise |
| The app's values of it | `lib/keyboard-scene/src/{commonTest,jvmTest}` | `./gradlew :lib:keyboard-scene:check` (animal-sniffer, Kover floors 90/60) | the cascade asked by the app's own views, names and default lists, the pet's machine; layouts, themes and scenes read by the Rust engine through `TestScenes` (engine-binding's test fixtures) |
| App JVM tests | `app/src/test` | `./gradlew :app:testDebugUnitTest` (cargo needed: the engine is the host's build of the Rust library, `:lib:engine-binding:cargoHostFfi`; `EngineBridge` makes it through `RustEngineSetup` as on a device, JNA's doors alone as the JNI door binds in one class loader a JVM; the tests' small engine, `TinyEngine`, is the same) | glue that needs Android types: Robolectric where the framework is reached; the scene's wiring key by key against `app/src/test/resources/wiring/`, recorded from the old keys by `WIRING_RECORD=1 ./gradlew :app:testDebugUnitTest --tests '*TextSceneWiringTest' --tests '*NineSceneGesturesTest'` |
| App JVM tests at minSdk | `app/src/test` | `./gradlew :app:testDebugUnitTestAt29` | the same tests at SDK 29, Android 10, which must keep working (below) |
| Engine UAT replay (counted as shared by the three platforms) | `lib/ime-eval/src/uatTest` | `./gradlew :lib:ime-eval:uatTest` (not in `check`) | the uat/ cases whose 预期 is what the engine types, through `Engines` with the app's own data: needs `:app`'s data tasks (minutes the first time), and a 2 GB heap; no network (its named keys are held to the host's `KeySyms`, which `KeySymsGoldenTest` holds to fcitx); each class has the `UserFileErrors` rule, by which an error of the user's files fails the case that made it |
| Tools | `lib/ime-dict-tool/src/test`, `build-logic/convention/src/test` | `:lib:ime-dict-tool:test`, `./gradlew -p build-logic test` | the corpus tools, build tasks (the data's compilers and the evaluation are crates, tested by `cargo test`) |
| Python tools | `lexicon/tools`, `lib/ime-eval/tools` | `python3 -m unittest discover -s lexicon/tools` (and `-s lib/ime-eval/tools`) | the lexicon and evaluation scripts |
| Static | all Kotlin modules | `./gradlew detekt` | syntax rules (type resolution does not work here); findings frozen in `config/detekt/baseline-*.xml` |
| Native host tests | `lib/sherpa-onnx/host-test.sh`, `lib/funasr/host-test.sh` | the scripts (CI runs both) | sherpa-onnx's C++ helpers; the Fun-ASR runtime's own logic (loop cut, UTF-8, token caps and the context's budget, draft checks against a fake model, a tick's and a block's tokens around the model's call (prefix, draft, cap, loop cut; fa-part.cpp) against a fake vocabulary, weight loading: short read, failed job, a worker's throw, core pinning), with googletest 1.13.0 and llama.cpp's pinned headers, no model; an encoder's weight where ggml, built for the plainest CPU, has no layout for it; then no-sve.cmake's patterns against lib/funasr/src/test/no-sve/ (every SVE/SME form caught, NEON passed, a listing without objdump's tabs refused; needs cmake) |
| The Rust engine | `lib/engine-rs` (`core/tests`, each module's own) | `cargo test` in it (CI too, with `cargo fmt --check` and clippy) | every rule of the engine, and its answers held to the golden files in `parity/` (specs/rust-engine.md) |
| The engine's gates beyond those | `lib/engine-binding/src/test`, `app/src/androidTest`, `uat/tools` | `:lib:engine-binding:test` (in `verifyCore`). On the emulator: `UAT_G12=1 uat.py run …` (a debug build; each case checks through `RustEngineProbe`'s `get` that the engine loaded and mapped its files), `HostRestartWritesStressTest` (`adb shell am instrument`, its class comment) | the binding, the probe. What a door's arguments and answers come to is held to `src/test/resources/told/*.txt` (`Told`); after a deliberate change `:lib:engine-binding:test -Ptold.record=true` writes them anew: compare `build/told/was` with `build/told` first |
| Fun-ASR golden | `lib/funasr/host-golden.sh` | the script, on a Mac with the model (`FA_MODEL_DIR` and the references its header names; not in CI) | the runtime against funasr-cli as measured: drafts off, the same text to the character; drafts on, the differences and CER; abort; a seam whose prefix is over the batch (seam-long); an encoder pack with a hyperparameter of another type (badpack) |
| Instrumented | `app/src/androidTest` | CI (`emulator` label / weekly); locally `connectedDebugAndroidTest`, after the two packs are imported (`uat/tools/uat.py packs`, which also enables and selects this keyboard: the `Host*` tests select another enabled keyboard and wait the service out of the process themselves (`unbindThisInputMethod`), `SetupActivityDeviceTest` also takes this one off the enabled list and puts both settings back after; CI's emulator job imports through the provider alone), CI leaving out G8 (`-Pandroid.testInstrumentationRunnerArguments.notClass=org.fcitx.fcitx5.android.engine.HostRestartWritesStressTest`) for its minutes (259 s on the Mac's emulator): it is a gate run by hand, and puts back what the engine reads of the user's data (held to the same state; not the backups), so it may run in the suite | the real host, engine and keyboard (`KotlinHost`, `TestHost`): `HostTest`, `SoftKeyboardTest`, `TypingHostActivityTest`, `NativeCpuTest` (the SDOT self-test on each core, the affinity calls, what pinning costs; the matrix kernels are held to each other by `lib/engine-rs/kernel`'s own tests), `HostConfigTest`, `HostEnglishTest`, `HostPreeditTest`, `SetupActivityDeviceTest`; `EngineEvalRunner` is the device runner behind `run-on-device.sh`, logging the settings it typed with first |
| iOS | `ios/Tests` (YoumoTests, the app), `ios/UnitTests` (YoumoKeyboardTests), `ios/HarnessTests` (YoumoHarnessTests), `ios/UITests` | `ios/tools/sim-test.sh <text.youmopack> unit` (the three unit bundles in one boot: minutes), `smoke` (sim-test.sh's SMOKE, 11 UI tests), `full` (every test, sharded over simulators by `sim-test-par.sh`, whose summary (`par-results.py`; `ios/tools/test_par_results.py`) also fails when the unit bundles' shard did not run them to their end a shard or the retry ended with a failure no test shows, or was killed before its checks after the tests (`finished` missing); before merging into a dev branch and before a release) | the harness runs the keyboard's view controller in the test's own process (HarnessHost), its document proxy a `FakeProxy` replaying the callbacks iOS was measured to make (`TestSupport/FieldNewsTable.swift`; testFieldNews holds the table to real fields, testProxySmoke holds `ProxyCases` to the real proxy through the Debug keyboard's `DebugProxy`), timers on `VirtualClock` (`KeyClock`), and Rust's own time windows (the field's `SILENT_MS` and the rest) on it too through ffi-ios's `key_clock` port, which the keyboard gives `KeyClock.now` (`RustClock`), read never going back (`youmo_board::forward_clock`); a test moved from XCUITest keeps its name (`// @From`) and asserts what it did; XCUITest keeps the app's pages, memory, the system's own keyboard, the host's lifecycle and what is checked by its screenshots (popups, the look, sizes and one-handed); under sim-test.sh (`YOUMO_HARNESS_STRICT`) a harness test without the pack or an engine file fails rather than skips; an element's property read where there is none fails, as XCUIElement's does, and a tap lands only where a hit test reaches the element (enabled) |
| macOS | `mac/Tests` | `mac/tools/build.sh` (`test` alone on the library already built); not in CI | the shell on a `FakeField`, a `FakeEngine` and a clock moved by hand, a new controller for every key; the candidate window drawn off screen from `Fixtures/window.scene`, `board`'s own window for five candidates. `mac/SelfTest` (`mac/tools/build.sh self <text pack>`) types with the real engine and pack on such fields, a process to a case: whole words, an engine that stalls or crashes, clicks and late words of macOS's, what is learned and where not, the shortcuts, other keyboard layouts (the system's, read and never selected), a pack put in while somebody types, a backup out and in, the settings pages in a web view on no screen (`YOUMO_SHOTS=<folder>` keeps pictures), how long a key takes, and, from where the installer puts the app on a folder that stands for the disk (`Installed.swift`), the installer's own scripts run over it as somebody types and the removal: when the process leaves, that no moment finds no app there, and what the next one knows. `cargo test -p youmo-settings-win` in `win/` has the settings program's way to an engine that runs, that does not and that cannot be started. No input method is installed and no window put up, so both run over ssh; what macOS itself does with an input method is not covered |
| HarmonyOS harness | `harmony/entry/src/ohosTest/ets/harness` | `harmony/tools/harness.sh` on an emulator (strict: a case that does not reach its end fails, and so does a HAP that does not go on the device: `install-tests.sh`, replay.sh's too, wants hdc's words of success, as its status is 0 either way, and takes an app signed otherwise off an emulator only), then `uat/tools/uat.py harmony-unit` (the cases with `needs=harmonyunit`, by `// @Uat`); not in CI, before merging a change to `harmony/` or `ffi-ohos` | the keyboard's code (`Typing`, `KeyboardActs`, `Touches`) on a `FakeField` with the real engine and text pack and a virtual clock that Rust's field windows read too (`keyClockAt`): typing, taps, slides and holds on the scene's keys, the field's answers as `measure-field.py` measured them (harmony/README.md); `Voice.ets` through a talk whose thread answers as the case says (`FakeTalk`, a `Voice` handed to `VOICE.began`), the microphone never opened: `VOICE.interrupted` is what the system's taking it calls |
| Windows | `win/*/src` (`common`'s `pipe` and `place`, `engine-win`'s `listen` and `manage`, `tsf-win`'s `service/tests.rs`), `desktop/settings/test` | `cargo test --locked --workspace --exclude youmo-tip` in `win/`, then `cargo test --locked -p youmo-tip -- --test-threads=1` (its tests share the foreground window and the keyboard's state), on Windows (CI's `windows.yml`, x64 and ARM64; on the Mac it runs only what needs no Windows, and `cargo xwin clippy` checks the rest) | the pipe between two real ends; the text service in Windows' own TSF, typing into a text store made there that can refuse an edit at once, be read-only, allow no composition, not be laid out or say it is a password's, and a program that draws the candidates itself, with an engine made there; the candidate window clicked, and read by Windows' own UIA client; where it goes and how it is laid out is `board`'s `candidate_window` tests, on any machine; the settings program's words against Android's (`node --test desktop/settings/test/strings.test.mjs`), what it asks being `desk`'s `manage` tests on any machine; CI also loads the DLL from 32-bit, x64 and ARM64 programs (`win/tools/load.ps1`). By hand in the test VM: typing in real programs through `youmo-winprobe` (the `HK-W` cases of uat/17), in `youmo-field` (two plain fields; a full-screen game, one that reads the candidates only at UpdateUIElement (`book`), one that says it draws them and does not, leaving the code to Windows as Source 2 games do (`source2`); `imelog`, which writes down every IMM message, IMM candidate list and UI element a program is told of, to set one input method beside another; built for 32-bit too), the installer (uat/17 HK-W72–W82, W87–W88: a standard user's tasks squatting in `\Youmo`, the task scheduler stopped, the CTF key gone, downgrades, reinstalling before a restart) and `youmo-attack` (what a program of low integrity, in an app container or of another user can do to the engine's pipe and its management door, the place it is told at and the field in front) |
| Linux | `linux/` (`addon/door`, `common`, `engine`, `settings`), `linux/test` | `cargo test --locked --all-features` in `linux/` (a Mac will do); `headless.py` in containers on the home server (linux/README.md; not in CI); `settings.py`: what the settings program asks and says, every system's backups; `pages.py` and `window.py`: its window, on X11 and in sway; `look.py`: the candidate window's colours and a candidate's menu | the door's rules without an engine; then a real fcitx5 (5.0.21, 5.1.19, the newest) with the real engine and text pack: keys, fields, what is learned where, the tray's menu, fcitx5's theme put in and out, an engine that dies, hangs or never starts, and the keys of `parity/keys/hardware-keys-in.txt` step by step as the engine answers them with no fcitx5 between |
| Evaluation | `lib/ime-eval` | see below | ranking: whether the first candidate is the sentence meant |
| On a device | the Android emulator (arm64) or a phone | by hand / scripts | what a user sees: layout, gestures, rotation, upgrade |

Instrumented tests one at a time, or again and again on one emulator: `connectedDebugAndroidTest` uninstalls the app when
it ends, and the imported packs with it, so install once and run through `am instrument` instead:
`./gradlew :app:assembleDebug :app:assembleDebugAndroidTest`, `adb install -r -t -g` both APKs, `uat/tools/uat.py packs --port <port>`, then
`adb shell am instrument -w -e class org.fcitx.fcitx5.android.input.SoftKeyboardTest#<test> io.github.sraw.youmo.debug.test/androidx.test.runner.AndroidJUnitRunner`
(`OK (1 test)` on a pass). Kill uat's Dumper first (`adb shell pkill -f Dumper`): it holds the one UiAutomation. `am instrument`
force-stops the package, and with it the input method's service; `SoftKeyboardTest` binds it again before each run (its
`@Before`), as without that the field's show request failed on API 36 and no keyboard came up.

Minimum before a commit, by what changed:
- `lib/engine-rs`: there, `cargo test`, `cargo fmt --check` and `cargo clippy`; then `./gradlew :lib:engine-binding:check :app:testDebugUnitTest`.
- Kotlin: `./gradlew :lib:keyboard-scene:check :lib:ime-core:check :app:testDebugUnitTest :app:testDebugUnitTestAt29 :app:lintDebug detekt --continue`.
- `harmony/` or `ios/`: that platform's harness (the table above).
- `uat/`: `cd uat/tools && python3 -m unittest test_uat`; build-logic: `./gradlew -p build-logic test`; a tool: its own tests.
- `specs/`, `CLAUDE.md`, or a rename or removal of what they name: `python3 tools/test_specs.py` (*The pages' names*, below).

Before a branch is merged, `tools/check-platforms.sh` too: CI compiles neither the HarmonyOS nor the iPhone app. Unit tests need
no NDK or CMake, but cargo.

CI's `unit_test.yml` runs `./gradlew verify` in parts, a job each: `verifyCore` (`core`), `verifyScene` (`web`), `verifyApp` with
`verifyPlay`, `verifyApp29` (`app`). `testDebugUnitTest` goes there in two shards, a job each (`-PtestShard=<k>/<n>`: the classes whose
path hashes to it, `testShard` in `app/build.gradle.kts`); without the property, as locally, every class runs. `:app:checkTestShards` (in
`verifyApp`) reads the shards `unit_test.yml` names and fails when a class is not in exactly one. A Gradle check goes into one of them, so that `verify` stays the one list. Beside `verify`, CI alone
puts together what is not Gradle's: `cargo test` (`rust`, `rust-arm64`), clippy, the native host tests and the Python tools (`core`), the
web makers' node and browser tests (`web`).

Gesture records (`app/src/test/resources/gestures/*.txt`, `GestureSnapshot`): what each key of a board does, line by line; recorded anew by `GESTURES_RECORD=1 ./gradlew :app:testDebugUnitTest --tests '<class>'` (review the diff before committing). `WindowThemeTest`'s T7a pictures are drawn only with `WINDOW_SHOTS=1`.

Touch recordings (`app/src/test/resources/board/*.board`, ime-core's `BoardDump`): a debug build records what a stretch of
typing took in and gave out (`BoardRecordProvider`, `adb shell content call --uri content://<package>.board --method start`,
then `stop --arg <name>`; `BoardLog` is the app's side, whose sink a release or benchmark build never takes): the settings, the
fields, every touch on the input view with its time and the key under it, the actions, the host's replies, the edits and the cursor
reports (a field already open when the recording starts is written first, its text as it is then). `uat/tools/board_corpus.py --port <port>`
records the starter corpus on an emulator; `UAT_BOARD=<dir> uat.py run …` records each case it runs. `BoardReplayTest` feeds each
one's touches back through the keyboard on the virtual clock over the real engine on `build/generated`'s data, twice: the actions
must be the device's (a held backspace's repeats one more or fewer at most), the edits and the field's end too, but for the
few edits its `OTHER_WORDS` names, each with what is written here instead (the engine here lacks the text pack's sentence models,
so those words differ; the test fails once one matches), and the actions, edits and end the `.golden` beside it
(`BOARD_RECORD=1 ./gradlew :app:testDebugUnitTest --tests '*BoardReplayTest'` writes them; a recording at most 64 KB, the corpus
1 MB). The format's versions (`board <major>.<minor>`: a new kind of line is a minor, anything else a major and the corpus
recorded or rewritten anew) and how an `act` line writes an action (`BoardDump.act`: fixed field order, floats in thousandths
rounded half up, strings by `quote`'s escapes, the line's own escaping of `\` on top) are in `BoardDump`'s KDoc, for the Rust reader to keep to as well.

The app's test tasks run two test JVMs at once (`maxParallelForks`, `-PtestForks=<n>` for another
count; `1` to rule out one test's state reaching another), each a fresh one every 40 classes. A test
that leaves a preference, a file or a static set where the next test in its JVM reads it fails only
in some orders: `KeyboardHarness.close` puts back what a harness test may change, and a test
that moves the floating keyboard puts its place back in its own teardown (`FloatingUatTest`, `FloatingCodeStripUatTest`, `FloatingPlacerTest`,
`FloatingControllerTest`; `KeyboardHarness.close` cannot, `FloatingUatTest` reads the place a closed
harness left; `PrefsRule` sets the place, the 竖屏 and 横屏 places and widths back to never kept at each test's start), and a screenshot of the floating keyboard pins the place it is drawn at. Memory the same way: a JVM runs 40 classes in one 3 GB heap, so a harness's
close lets go of every Android object it made (the input method's window, its field's activity, a
`SettingsHarness`'s MainActivity destroyed: one alive keeps its views in the main thread's GapWorker
list for the rest of the JVM), held by `HarnessLeakTest`; an OOM ends the JVM and leaves its heap in
`app/build/test-oom/<task>/<run>/` (the newest two runs kept; `-PtestGcLog` writes the GC's log beside it). `-PskipExhaustive` leaves out `KeyMarksEverywhereUatTest` (every key
of every keyboard, every pair of mark places; half an app run's time): CI's app jobs do, and
`key_marks.yml` runs it alone, at 35 and 29, when the keys' code changes and weekly. Run it locally after a
change to how keys are laid out or marked (not with `-PskipExhaustive`: the exclusion wins over `--tests`).

## Writing tests

- A key on the keyboard is a `ShownKey` (060-render-p2 S3): `KeyboardHarness.key(label)`,
  `keysLabelled`, `keyNamed(id, copy)` (the scene's id, a view's theme name: `q`, `space`, a split
  row's second G copy 1), `describedKey(description)`, `keys()`; tap, press, long press, swipe, drag
  take it, by its place in the window: the canvas's scene key (`SceneShownKey`). A keyboard made
  alone (no input view) is read through `shownKeys()` once laid out (`laidOut()`, BoardKeys.kt). `keyWithId(R.id.button_*)` finds a key by its view's id, the scene's node's resource
  name; `drawn(text)`, `textSize(text)`, `drawnTexts` and `drawnIcons` read what is drawn on a key
  (a scene's text's box a guess from its size: compare places, not pixels). A popup's keys are
  `popupChoices()` (`focused`, `cell`, `size`) and a menu's icons `shownIcons()`. The tests that
  compared the scene with the key views keep the scene's side since S8a deleted the views
  (the `…SceneGesturesTest`s, `SceneTouchTest`, `SceneSpeechTest`).
- On a real host (`HostKeyboardRule`, `keyboardOn`) a candidate is tapped with `h.pick(text)`, not a view found by its text:
  the list before the last key stays drawn till the host is done with it and may have the word too, at another
  index, and the host refuses such a tap (`HostCore::select`).
- New logic gets a test in the same change, beside the logic: a Rust crate's, ime-core's.
- Prefer fakes over mockk. `FakeEditor` (ime-core `testFixtures`) stands in for an
  `InputConnection` and is held to the real `BaseInputConnection` by a contract test. Its app-side
  actions (`appSetsText`, `appReplace`, `appDropSpan`, `appSelect`: an app's own edits, a `TextWatcher`'s,
  a selection): `appReplace` and `appDropSpan` are held there too (`InputEditorContractTest.appEdits`),
  `appSetsText` and `appSelect` not yet; its `rewriter` (an `InputFilter`
  upper-casing or cutting the whole text) and `isAvailable = false` (a connection the framework closed
  after the app finished the text) are the fake's alone: a closed connection's dropped calls are the
  framework's wrapper, not `BaseInputConnection`'s, and were measured on devices (061-code-in-field M2, M3).
  The golden `lib/engine-rs/parity/editing/session.tsv` drives Rust's own (`youmo-board`'s `fake`) at random against the code in the field.
  `FakeHostApi` (app test sources) cannot be held to the real host (`KotlinHost` needs the engine's data), so keep it dumb:
  store config, record calls, simulate no input.
- The files `ConfigHome` moves: `MemoryFiles` (ime-core testFixtures), a `UserFiles` in memory that
  behaves as a disk does (a write needs its directory, a rename replaces, an appender on a file
  renamed over writes no more). Use a `TemporaryFolder` with `JvmFiles` only where the bytes on the
  disk, a symbolic link or a directory the disk refuses to write are what is tested.
- `unitTests.isReturnDefaultValues = false` on purpose: a JVM test that reaches an android.jar stub
  fails loudly. Anything needing the framework runs under Robolectric.
- Android 10 (API 29, minSdk) must keep working. Every debug Robolectric test runs at SDK 29 and 35
  (`robolectric.properties`), one SDK a task and a JVM (`robolectric.enabledSdks`): the 35s in
  `testDebugUnitTest`, the 29s in `testDebugUnitTestAt29`, every test drawing natively there
  (one sandbox a JVM: Robolectric's native runtime goes into the first sandbox's class loader only).
  The normal tasks enable 30 to 36 alone, so a pin outside 29..36 runs nowhere, unreported. `RobolectricSdks` fails
  if 29 leaves `robolectric.properties` (the At29 task would pass with nothing left in it).
  Screenshots and the theme maker's testdata are compared at 35 alone (`SCREENSHOT_SDK`); at 29 a
  capture still lays out and draws. A test of behaviour that only exists from some level on pins
  `@Config(sdk = [35])`, as does a check that is itself above 29 (`View.hasOnLongClickListeners`).
  Two layers, each catching what the other cannot: lint's `NewApi` is fatal (a release build's
  lintVital fails on a call above minSdk), but lint does not see an implicit cast to an interface a
  class implements only later (`TypedArray.use {}`: AutoCloseable from 31), which only running the
  code at 29 shows. 0.5.1 shipped both kinds (`e1e5c7489`). On a device: the AVD `youmo29`
  (`UAT_AVD=youmo29 UAT_API=29 uat/tools/avd.sh`, then `UAT_AVD=youmo29 uat.py up`), no test page
  browser there (the WebView shell needs 34), the debug build's `TypingHostActivity` as the field;
  CI's instrumented tests run at API 29 and 35.
- Under `KeyboardHarness` each frame an animation asks for moves the clock on 15 ms: at 29 a pressed button's ripple takes its
  whole 225 ms within one `after(16)`, so a 200 ms tap is held past the long press. What is timed over an animation goes in
  `framesInTime { }` (top level in `KeyboardHarness.kt`: any Robolectric test may use it).
- A class reading `AppPrefs` in its initialiser needs `AppPrefs.init(sharedPreferences)` in the test
  (a relaxed mock is enough); the error message says so.
- 键盘样式 in an app test: `PrefsRule.setStyle(style, landscape = null /* both */, side)` and
  `setStyleDefault()` (each shape's default by its width), or `TestStyles` (uat/) outside the rule, which
  writes what is under before the style, as the service and the input view are told of the style. Put
  back with the store after the test.
- Test the behaviour a user would notice, named so ("a coarse word the user typed is not lowered"),
  with the case that bit as the example. A test that only restates the implementation is not worth
  its maintenance.
- Engine tests (`lib/engine-rs/core/tests`) build small data in memory rather than loading the
  real model (`pinyin.data`); the evaluation is where the real data is judged.
- 生僻字屏蔽's tests beside the engine's own (`./gradlew verify` does not run the first):
  - `RareCharsUatTest` (`:lib:ime-eval:uatTest`, the real data, minutes): every `LISTED` Chinese method
    with every group held (注音, 双拼, the 14/18 keys, every table, handwriting over their keys), the real table's edges, 五笔's
    auto-commit, 借手机.
  The levels in tests are `TestCharLevels` (ime-core testFixtures); the app's JVM tests have no APK
  assets and pass them to `RareCharsManager.useLevels`.
  The page itself: `RareCharsPageUatTest`, `RareCharsCardsUatTest` (over `RarePageUat`'s grid), `GroupCardTest`.
- The card pages laid out (061-settings-cards §8.1): `SettingsCardsLayoutTest` opens 生僻字屏蔽, 按键字符和快捷键,
  its multi-select and a key's editor on the phones and font sizes that matter (360×640 and its 360×568 window,
  393×851 at 1.3, on the side; Chinese and English) and asserts what must show unscrolled is in the window, no
  name or count cut, the badge clear of the picture and the name, the editor's titles and OK in view with its
  buttons stacked or not. Robolectric has no status or navigation bar: a window is given as the screen's
  qualifiers. A change to a card's size or a page's top keeps it green.
- No `@Ignore`, `.only`, skipped or placeholder tests left behind.
- Kover: 77% lines overall in ime-core. New logic needs its tests. Only ime-core's own tests count: one moved to engine-binding
  for the Rust rules it asks takes along only the cases that ask them.

Keeping the suite lean. In 2026-10 a one-off PIT mutation run found 22 tests that killed no
mutant: 3 were deleted, 1 merged and 18 kept with a reason. It also found about 150 tests that
differed only in their inputs; they became 27 tables.

- A new case of a behaviour already tested is a row in that test, not a new test. Look in the class's
  test file first.
- Tests that differ only in inputs (two or more, where the reasons read better as a list) become one
  table: `assertRows("why" to { … }, …)`, or `assertRows(rows, why) { … }` for rows of data (ime-core testFixtures, `AssertRows.kt`: one implementation). Each row keeps its own setup and
  state. The table checks every row, then fails once, naming each failed row by its why.
- Don't write a test of a bare default (a case that only says a thing starts idle). Assert the default as the first line of a
  test that uses it, unless it is a default the user sees.
- A test pinned to a bug says which: its `@Uat("…")`, or the failing scenario in plain words (its name or
  a one-sentence comment); no review or item numbers, no commits (git keeps those). It is never deleted
  or folded into another test's assertions. It may become a row, keeping its name as the row's why
  and its comment.
- A test of a contract that mutation cannot see (a C++ header, a data file, a format, a fixture)
  says `contract:` in a comment. Golden-file tests collect every file's first difference, so one run lists every file that differs.
- A big end-to-end test that happens to cover a small one is no reason to delete the small one.
  Only a sibling testing the same behaviour is.
- In a mutation run, when one is at hand: a test that kills nothing its siblings miss becomes a row
  or gets a reason from the rules above. A method the tool made no mutants of is a blind spot, not
  a sign the test is redundant.

## The evaluation (`lib/ime-eval`)

Required for any change to segmentation, decoding, penalties, scoring, the sentence models'
use, learning, layers, the dictionary or the data: a change that "looks right" on three examples
routinely costs a point on the sets.

```shell
./gradlew :app:compileEngineData :app:copySentenceModels
(cd lib/engine-rs && cargo build --release -p youmo-eval)
E=lib/engine-rs/target/release/youmo-eval
D=app/build/generated/engine-assets/engine/pinyin.data
M=app/build/generated/engine-models/engine
$E pinyin $D lib/ime-eval/data/pinyin.tsv out.tsv --neighbours on --tier high --models $M
```

`--tier low|medium|high` runs the sentence models as that 性能档位 does; `--models <dir>` holds
`sentence-model.safetensors` and `sentence-model-large.safetensors` (with `--models` alone the tier is high).
At high `pinyin` also prints the keys its gate sent to the large model.

### The tier guard

Required for any change to the sentence pickers, decoding or the models, and not in `verify` (it
needs the built data, and minutes):

```shell
EVAL=$E DATA=$D MODELS=$M lib/ime-eval/tools/tier-guard.sh
```

It types five sets at the three tiers, every reading with neighbouring keys as the app's default:
`pinyin-chat` as full pinyin, the same typed on the nine keys (`t9`, read `t9-strict` with
`--latin on`) and in 小鹤 (`shuangpin xiaohe`), `pinyin`, and `pinyin-long` (`tools/make-long-set.py`:
web runs after 110–200 chars of the web set's lines joined, past the large model's window, so the start it
reads from is held; joined fragments, mostly of other pages, not one text). `pinyin-long-docs`
(`make-long-set.py --docs`: runs of docs/'s help pages after 110–200 chars of the same page) is one text
each and is not in the guard: measure a change to how much the models read before on it as well, at
medium and high, with `$E pinyin $D lib/ime-eval/data/pinyin-long-docs.tsv out.tsv --neighbours on --tier high --models $M`
and the first candidates counted against the second column. Each set and tier gives its rows, its
first-candidate and first-five rows, and at high the keys escalated; `lib/ime-eval/data/tier-baseline.tsv`
keeps them as integers with the SHA-256 of `pinyin.data` and both models. Every number must equal the
baseline's (exit 1 otherwise; exit 3, no verdict, when the data or a model is not the baseline's).
A change meant to move them is rebaselined with `--rebaseline`, said why in its commit, and written
only where: full pinyin and 小鹤 escalate 25–55% of their keys and the nine keys 0.5–10%; high's first
is ahead of medium's on full pinyin and 小鹤 and nowhere more than 0.2 points behind; medium is nowhere
behind low. Without a work dir it works in a temporary one, removed at the end.

The app against the command line, end to end: with a work dir and an emulator or the phone connected, `--device`
also types every set at each tier through `EngineEvalRunner` (`run-on-device.sh` with `LEVEL=`, emoji off as youmo-eval has none, the
generated sets pushed, each set on its own input method and keys: the nine keys `NINE=1`, 小鹤 on
`engine-shuangpin`), and compares each row's input and first five candidates, no timing, with the command line's
(`<set>-<tier>.shown.tsv` and `.device.tsv`), where the device row has more of the app's built-in date, time and weekday phrases (they follow the clock and youmo-eval
doesn't add them), after dropping them on both sides and cutting the command line's row first by as many as the app added (they pushed
that many off the device's five); every other row is held whole, so a short device row or a 周一 placed otherwise still counts; one row otherwise exits 4 and leaves `<set>-<tier>.diff`.
The runner refuses a device whose candidate-shaping settings (scheme, fuzzy, typos, prediction, Latin words, 拆字, phrases, nine-key letters)
are not the app's defaults, so a phone set by hand fails at once rather than as row differences. The debug APK must be built from the same data and models. Tables and handwriting are checked by their own runs (`table --pinyin`, `handwriting`):
medium no worse than low.

The sets (`lib/ime-eval/data/*.tsv`): `pinyin` (main, everyday and written sentences), `pinyin-web`
(recent pages, held out from training), `pinyin-chat` and `pinyin-dialog` (LCCC: research use, for
measuring only), `pinyin-new` (new words), `pinyin-collide` (a common word that reads as a new
one), `pinyin-context`, `pinyin-slips`, `pinyin-mixed`, `shuangpin-xiaohe`, `pinyin-near-vulgar` (plain sentences near
the words `lexicon/apart.tsv` parts: `LexiconUatTest` holds how many come first at low and high), `predict/`,
`english.txt`. A case on the real data never names a first candidate that leads by a hair: the data keeps each score in
8 bits, so compiling it anew may swap two that are 0.01 apart (after 他, `dl` has 的脸 at −3.8495 and 得了 at −3.8549;
the next compile may round them the other way round, and as one of a segmentation's words is kept, 的脸 is then not listed
for the large model to pick). It asks for the same first as before it learned instead (PY-54). Other commands: `predict` (联想), `english`, `learn` (what learning brings back and
costs, learning through the learning record as the app does, `EvalUser`; rows typed once, again and
twice; `--user-counts none|multi|full` and `--short-guard off` change a channel of what is learned in
the scores, `LearningUse`, to see what it is worth; `--misses <out.tsv>` writes what was not first), `learn-ux` (scripted user behaviour,
`data/learn-ux/*.txt`: type, pick, a context, then the order the learning spec says, each
expectation PASS, FAIL or PENDING where the engine cannot do it yet; `--seed <n>` commits n real
samples first, `--gate` fails on a FAIL or when nothing was checked, and runs on the medium tier with `:lib:ime-eval:uatTest` (`learnUx`, some seconds): a script asks for what holds on every tier, as the tiers' models put unlearned words differently; a `space` with only 联想 shown stops the scenario), `ksc` (keystrokes, and the share found first, in the first three and on the first page;
`--user` with an empty user dictionary as the app has it, `--merged <source>` with a base dictionary merged in, `--imports <list>` with a
list imported into the user dictionary), `t9` (a set turned into digits, then read with `pinyin --scheme
t9-strict`, as the app types it; `--presses once`, 连按 off, the default, or `letters`, each letter
spelt by 连按, a letter past its key's first as the letter typed as itself, as the session has it;
`--keys nine|14|18|<qw,er,…>`, the nine keys by default (a layout's own groups read with `--scheme <qw,er,…>-strict`), `14` the 14 keys' codes read with `--scheme g14-strict`,
`18` pinyin's 18 keys' read with `--scheme g18-strict`, neither taking `--presses letters`; the schemes
`g14`/`g14-strict` and `g18`/`g18-strict` are `T9Segmenter` over `NineKeyLetters.G14` and `G18`, only
the `-strict` ones reading as the app does (its grouped sessions take no abbreviations); `release-report.sh` reports `g14-chat` and `g14-pinyin` at weight 0, as
`t9-chat`, never in the weighted score; `shuangpin <scheme> … --keys 18|14|nine|<qw,er,…> [--same <kept.tsv>]` types
a set on 双拼's grouped keys, samples with a Latin letter left out, `--same` keeping the samples typed
as they were for the full keyboard to be scored on, read with `--scheme <scheme>-18`, `<scheme>-14`, `<scheme>-nine` or `<scheme>-<qw,er,…>`
(`GroupedShuangpinSegmenter`; on the 14 keys a sample needing `;`, 微软's ing, is left out too); `sp18-chat` and `spnine-chat` (小鹤) are reported at weight 0 too; a `--keys` a command does not
take is a usage error, exit 2), `english-glide` (glide
typing on simulated paths, `--wobble` the key-width noise), `pinyin-glide` (the same per dictionary word
of a pinyin set; `--shuangpin <scheme>`, `--keys nine`, `--table <table.data>`, `--word <pinyin>` one
clean path's readings; `--keys nine --fuzzy off|all|<pair>,...` also types each word's first reading glided into a
nine-key session with those pairs and counts it first there), `tune` (penalties); `pinyin --typos off` reads no common slip (`zhagn`, 双拼's `jv`), as with 纠错 off; `pinyin --touch <keyboard>:<hand>:<clean|slip|miss|twice|swap>[:<seed>]` taps each key with a place (`TouchSim`: qwerty, qwerty-ms, nine, k14, k18 (laid out as GroupedKeyboard lays the 18 keys), or a layout's own, `qw,er*1.5/*1.5,asd,…`: rows by `/`, keys by `,`, each its letters, those stacked apart by a space, and its width in QWERTY keys, a width alone a gap; a hand `s<σ>[down]` or `s<σ>/<dx>/<dy>/<halves>` in key widths, `side` after it on a layout's own keys: aimed at the letter's part of the key, not the key's middle), `clean` each in its own key, `slip` one key a sample landed on a neighbour, `miss` one left out, `twice` one doubled, `swap` one before the one it follows (nothing reads these three back), and `--touched <set.tsv>` writes the set so tapped, each key's `Touch.text` in a fifth column, for `run-on-device.sh` to type the same (061-neighbour-correction); with `--places on` (the default) on k14, k18 and a layout's own keys every tap goes with where across its key it fell, to the nearest of the app's 17 places (`TouchSim.placed`, as the app sends it, a key of one letter's for a slip from it; 061-neighbour-18key), in a sixth column of `--touched` for `run-on-device.sh` to send as the keys do, and `--taps <hand>:<α>[:<seed>]` taps the 14 or the 18 keys aiming at the letter meant (`Taps`, k14-tap-position); a slip floor is picked by the clean gate (the user's 2026-11-16): typed on target is a tap in the key's middle, not by its edge, so `clean` at the hand `s0.15` (95% of taps in the middle 60% of the key), seeds 1–3, both halves, must turn no sentence or word wrong with the slips read against without, while recovery is measured on `slip` at `s0.2` and `s0.3` (061-neighbour-correction's amendment), `score` (compare a result with a baseline), `handwriting` (handwriting's sentence reading), `table` (a table's codes, optionally with pinyin and the models), `table-slips` (a table's codes tapped as `TouchSim` taps QWERTY, clean and with one key slipped, each word in a fresh session, with the slips read and without: what was typed on target and changed (0 at σ 0.15 at the topping floor −1, the loosest so, by the user's 2026-11-16 rule; 9 of 315 000 at σ 0.2 and 0.3), the slips that made an empty code and how they went off → on, right / wrong / none; each word's code then the next word's first key, as a typist types on over a code that waits; `--floor` the `SlipCost` floor, `--topping-floor` the floor where the key would commit what is shown (顶字, or a code read so that waits), `--plan prefix` each word typed by the shortest part of a code that shows it first (a whole code too) then the next word's first key, as one who watches the candidates types, `--words <pinyin.data>` the app's word model for the tables that have one (as the app ranks and weighs a topped key's neighbour; without it no word is weighed), `--touched` the taps as a set for `run-on-device.sh`; 061-neighbour-table), `sentences` (each sample's sentences written out), `predict-learn` (联想 after learning; `--continuations off`: without the whole phrases, U-73), `predict-set` (a 联想 set made from a set), `history` (a history of the dictionary's likeliest words, for `pinyin --history` and `run-on-device.sh`'s `HISTORY`), `history-log` (it as a learning record, which that script pushes), `shuangpin` (a set turned into a 双拼 scheme's keys), `slips` (a set with slips put in; `--scheme <双拼 scheme>`: typed in that scheme, its fuzzy partners, ü typed with its own key and a key slipped onto its neighbour), `chars` (the data's characters), `lm` (a sentence model's scores of texts);
run `youmo-eval` with no arguments for the full usage.

**Learning in the tables and 笔画** has four commands of its own, typing through the app's `Engines` (`eval/src/typist.rs`). `<data>` is
an unpacked text pack or `app/build/generated` (after `:app:compileEngineData :app:compileEngineTables
:app:copySentenceModels`); a text is a file with a message a line, or a set (`.tsv`, its texts). Chat corpora and the
labels stay out of the repo, their paths given; `eval/tests/learning` types made-up words.

- `table-grouped <table.data> <pinyin.data> <set> --table <preset> --keys 18|17|14|9|6|<rows by /, keys by ,>`: a table on keys of several letters, whole
  sentences through its session after the text before: words first and among five, sentences all first, keys a character, a key's time, first once one letter is told, whole codes whose next key would put in another word
  (`another first`) and whether that key tops (`next key tops`), and (`--learned`) first and among five over four times through the set, one learning record for all of it. Words are cut as the word model cuts them, each in the table's fewest, by the longest code (`--typing full`) or the shortest it is first at on
  the 26 keys (`simple`). `--typing table` with no `--keys` is `table`'s own typist, and gives its numbers (a test holds it to them). `--tier low|medium`, `--picked-char <log10>|off` (the sentence model's
  weight a character, or not asked), `--hand` with `--by-place`, `--half` to tune on one half and report the other, `--scan <n>`: what random keys list against a scan of the whole table,
  and the time of keys after wildcards. `--own <n>`: with n words of the user's own, with `--learned` the record's; `--merged <n>`: with a dictionary of n words merged in; `--top off`: 顶字 off.
- `table-sentences <table.data> <pinyin.data> <set> --table wubi|wubi98|wubipinyin|wubipinyin98 [--keys 26|18|17|14|9|<rows>] [--codes short,full,chars,mixed,some,half,pinyin] [--tier low|medium|high --models <dir>]`: 整句连打, each sentence's codes typed on end through its session after
  the text before: the sentence first and among five, keys a character, a key's time, and that of a key put in the middle of the sentence and of its Backspace. `short`: each word by the shortest code it is first of; `full`: by its longest; `chars`: a character at a time by its longest; `mixed`: every other word as in `full`. `--type <keys>`: the row and the candidates after each key.
  Held on the held-out half at the medium tier, 86 and 98: `short` 80% first, `full` 85.5%, `chars` 96.5%. `mixed` has no line: it is there to see what the charge for words typed the other way than most costs one who types both ways, about a point. Keys of several letters have none either.
  五笔拼音's table takes `some`, `half` and `pinyin` too: every fourth word, every other and all in the table's pinyin, the rest as in `short`. They have no line; they are there to see that `SPELT` breaks nothing. On the held-out half at the medium tier, 86, 26 keys: `short` 82.7%, `full` 91.4%, `some` 77.8%, `half` 74.3%, `pinyin` 68.1%, its first five 83.4% (98 within 3 points);
  on the nine keys `short` 22% as 五笔's, `pinyin` 32%. A key costs what 五笔's does on the same keys: 95% within 1.2 ms on the 26 keys and 2.5 ms on nine, the slowest 5.5 ms, on the Mac busy with other work.
  `--learn <times>` types the half so many times over in one session that learns, each sentence read wrong put right by 分词 and by tapping its parts, then the other half once, nothing put in. What is put in twice is the user's word from then on, as in the app; how many came to be is said at the end. The third time `short` on 26 keys stays at 95% or more, and the other half within a point of what it is unlearned.
- `table-blind <data> <text>...`: one who knows a table's fixed order by heart (the table alone: no habits, no model)
  types 20,000 characters a text at each tier, and what goes in wrong is counted per 1,000 characters, 简码 (one or
  two keys) and longer codes apart, with the words not first in the table that are first now and the codes that no longer put themselves in. The typists: one learning nothing, one
  never looking, some looking part of the time (`--sight`; they pick as soon as the word is on the page), and some with
  words of their own from the start (`--own 5000,50000`: likely characters and words joined to ones the dictionary
  has not, the same for a `--seed`; each typed twice in pinyin and once by a table). One never looking still looks for a 重码 (`--by-place on`: takes it
  by its place).
- `table-words <data> <text>... [--labels <tsv>]`: the words that are the user's after typing word by word and a character at a time
  (`--spell 0,1`); which of those the table has not are no words, by the labels (`word<TAB>W|P|X`: a word, a whole phrase,
  a piece; one with no label is counted apart and in no share); and the codes that put their one entry in by themselves in the table
  alone and no more with these words, also for `--own` made-up ones.
- `stroke-sentences <pinyin.data> <stroke.data> <set.tsv>...`: each sentence by 分词, `--strokes` of each character (`all`: written out): how often it is
  first and in five, how often its first word is on a page of `--page`, the time of a key at 6 and 12 parts and of a pick that leaves 11.
- `key-times <data> <set.tsv>`: median, p95 and longest of a key in a table, 全拼 and 笔画 (words by 分词, three strokes a
  character) with 0, 5,000 and 50,000 words of the user's, apart the first key after a commit, the first after a word became the user's,
  笔画's first 分词 after a commit and its 分词 after two characters or more. `--imported <n>` adds n imported words (left out: none). The learning record is in memory, 联想 is on. One thread, on a machine doing nothing else; compare
  runs taken in turn.

A change to `merged.ymd`'s layout or reader is gated per key: `youmo-eval pinyin <pinyin.data> <set.tsv>
<out.tsv> --merged <source.txt> [--stale]` compiles the text with `DictionaryCompiler.compile` into a
temp directory (the base split from the eval's own data) and reads it as the app does; `--stale` sets
`merged_stale`. Old reader against new, same frost source, same idle box, runs alternated, median of
≥ 3: p95 ms per key within +10%, candidates identical (2026-10-23 v1 → v2: p95 3.2 → 3.3 ms,
`--stale` 3.2 → 3.5; every sample's ten the same). A table's `.ymc` over it is timed once with it
(`CodedIndex.build`, wbx over frost, ~1.9M text lookups, 3 runs each): v1 5.0–5.6 s, v2 5.9–6.1 s
(5.2 → 6.0 s by median, +15%), once a stamp, in the background.

Report top-1 (and the change in samples won and lost) on at least the main, web, chat and new sets,
with the default reading (neighbouring keys on, both models). `release-report.sh` runs the full gate
used for a data release: against a baseline, no gate set may lose significantly more samples than it
wins (McNemar, Bonferroni-corrected), learning must bring back what was typed, and the candidate readings (候选词注音) must read
`data/readings/chat.tsv` right at the gate of `youmo-eval readings --gate` (98%).
A held candidate's card reads it as the bar does: `WordCardUatTest` (`:lib:ime-eval:uatTest`: the first 100 of `pinyin-chat.tsv` and every
`misreadings.tsv` word, both styles) hold the card's readings to `Snapshot.readings`, a code point at a time.

`run-on-device.sh` runs a set through the APK's own engine on a device, for checking that the app
decodes as the tool does (`NINE=1`: a set of digits typed as pinyin's nine keys send them; `GROUPED=14` or `18`: a
set of pinyin's 14 or 18 keys' codes as those keys send them; `sp18`, `sp14`, `sp9`, `zy9`, `zy`: 双拼's 18, 14 and nine
keys' and 注音九键's and 大千's alike; `HISTORY=<words.txt>`: typed on that history, pushed to the app and put in
place of its learning record, as `pinyin --history` counts it, the same lines for both, for timing what
hangs on words typed; a history from the tree is `youmo-eval history <pinyin.data> <n> <words.txt>`; `LEVEL=low|medium|high`:
typed at that 性能档位 with no emoji, the app's put back after, into `<set>-<ime>-<level>.tsv`; a set given as a path to a `.tsv` is pushed
and typed from the app's eval dir, for a set youmo-eval made).

Roborazzi goldens (`app/src/test/screenshots/`) show the bar with its microphone and the space's
voice hint: since 0.6.0 there is one build, and voice is everyone's default (the voice pack's absence
is a notice, not a hidden button).

The resource packs in JVM tests: `TestShelves` (app test sources) makes tiny packs signed with the
committed test key (`TestPacks`, ime-core testFixtures) and installs them through `PackStore.useShelf`,
on the app's own shelf (`RustPackShelf` over the host's build of the library; `TestShelves.rustShelf` for a test's own
root): it makes a new status object each read, as on a device, so a `===` between two reads fails here too (0.7.2's
voice hung on one that ime-core's `PackShelf`, holding one object till the next load, let pass; `VoiceModelsOutdatedTest`);
the generated binding (`engine.rs.ffi`) is loaded once a JVM, not per sandbox (`SharedBindingConfigurer`, Robolectric's
`AndroidConfigurer` by its META-INF/services entry): the library keeps one table of callbacks a process, which each
sandbox's own copy set over the others' (a refused import, an engine's "Invalid handle");
`KeyboardHarness` installs both, so a keyboard test sees the keyboard, not the gate. The text pack has the engine
data the test tasks declare linked in (`compileEngineData`'s pinyin, `compileEngineTables`' tables and strokes; no
English, no sentence models), which a Rust engine opened through `RustEngineFiles` maps as from an imported pack;
Robolectric's `ParcelFileDescriptor.detachFd` dies on the JVM, `DetachableFdShadow` (robolectric.properties) detaches a
file opened by path as a device does. The APK's assets (emoji, character info, 拆字, OpenCC) are not a device's path
there: the tests' assets are compressed, so `RustEngineFiles` takes its copy fallback (and finds only
`src/test/assets`' emoji; the rest are missing). A test of the
gate or the voice pack's notice takes one away (`TestShelves.use(text = false)`, `PacksUatTest`). The
import's checks (signature, a file's hash, format, space, a killed import, the same pack again, voice
before text) are `youmo-pack`'s own tests (RFC 8032's vectors among them), on real zips in a temporary directory. A Rust test that
needs a folder asks `youmo_pack::testing::scratch`: those of a process lie in `youmo-tests` of the system's temporary
folder, and the next process of tests takes them away; made by hand they stay, a hundred megabytes a run. Engine-data
tests read the build's generated data (`TablesSettingsUatTest` through that text pack, `:lib:ime-eval:uatTest` directly):
the packs are made from those same directories.

Every app JVM test runs with 编码行 = 嵌入 (`OneDefaultPreferencesShadow`), not the floating strip a new install gets: this keeps 0.5.0's goldens and geometry. A test of the floating strip sets it itself and puts it back.

`ThemeLookScreenshotTest` draws five sample themes (colours, a frosted picture, the picture cut out
by the keys, nine-slice images with fonts, an image per key), light and dark, on eight boards in
portrait, one-handed, floating and turned split; its pictures and images are made in the test. Only
a few of those 320 are goldens (each theme's 26 keys, every board of the per-key theme, one of each
mode). `-PthemeShots=<dir>` writes all 320 there as full-size PNGs, for looking through after a
drawing change (the goldens still compare).

## Trying it on a device

Unit tests do not see the keyboard. Anything a user sees or touches (layout, a gesture, the bar,
a settings page, rotation, a field type, an upgrade) is tried on a device before it is called done.

- **The Android emulator** is the default (since 2026-11, development on an Apple-silicon Mac;
  redroid, Android in a Docker container on a Linux host kernel, was until then): the AVD `youmo`,
  android-36 google_apis **arm64-v8a**, native under Hypervisor.framework, 1080x2340 at 440 dpi with
  three-button nav as redroid had (the scripts' coordinates hold), booted headless from a snapshot
  read-only in ~5 s, so every boot is a clean device and two run at once (2.6-3.9 GB resident each).
  It runs the release's own ABI (build `-PbuildABI=arm64-v8a`), voice included, and
  has its own kernel: the hardware keyboard (a uinput one, `uat/tools/emu-keyboard.sh`) is tested on
  the same device as the rest; a uinput keyboard is still made nowhere but an emulator. Install,
  `ime enable` / `ime set` the service, drive it with `adb shell input tap/swipe` at measured key
  coordinates, read the field back, screenshot the bar. Scripted, that is `uat/tools/uat.py`
  (below); `uat/tools/avd.sh` makes the AVD and its snapshot `clean`. Root via `adb root`.
  Voice (UAT 12) is said with clips made by `uat/tools/voice-clips.py` (Kokoro, offline, into
  `dev/uat-out/voice-clips/`, not in git), played by the debug build's clip microphone (the voice pack imported):
  `VoiceClipMic` stands in for what `DeviceVoiceModels` reads from the AudioRecord (still opened,
  started and released; the permission still checked), a window at a time at the microphone's
  pace, the queued clips and pauses in order, then a faint noise (never exact zero) till the talk
  ends, so the endpoint, the live text and the level run as on a phone. The shell drives it
  through `VoiceClipProvider` (debug source set only, shell or root uid only): `content write`
  a clip into the app's files, `content call --method queue --arg a.wav,800,b.wav` (on, clear,
  state too); `Device.say` does both. It is reached only under `BuildConfig.DEBUG`, so R8 drops it
  from a release. What it cannot test, left to a phone and a person: a real microphone and its
  HAL (AudioRecord's failures, its timestamps, the zeroes before it opens), noise and distance, accents.
- A real phone (arm64) for performance, voice latency and a real microphone.
- Performance numbers are taken on the **benchmark** build type, not debug: release's R8, not
  debuggable (a debuggable app runs its code interpreted and JIT'd differently, its frames up to
  twice as slow and noisier), signed with the debug key, id `io.github.sraw.youmo.bench`, with debug's
  typing host (`TypingHostActivity`) and its pack provider (import the text pack as for debug: it trusts
  the test key as debug does), no unit tests of its own. Instrumentation
  runs against it as against debug (same key):
  `./gradlew :app:connectedBenchmarkAndroidTest -Pyoumo.testBuildType=benchmark
  -Pandroid.testInstrumentationRunnerArguments.class=org.fcitx.fcitx5.android.input.KeyboardPerfBaselineTest
  -Pandroid.testInstrumentationRunnerArguments.perfRuns=20`,
  its rows (`KeyboardPerf` in logcat) read with `adb logcat -d -s KeyboardPerf:I`: median, p90 and the
  mean of all samples, ms, and what each step allocated (`Debug.getRuntimeStat`'s
  `art.gc.bytes-allocated` and `art.gc.gc-count` read before and after it, the process's, a press's
  shared by the keys of its run) as KiB and GCs. Two builds' numbers are
  compared only from one emulator session, in at least three pairs, the order alternated (one first,
  then the other, ...): a run's medians move by up to 30% from session to session, and neither
  side should always be the one run on the emulator longer up.
  `uat/tools/perf.py A [B]` does all of that for two commits or trees: builds each as benchmark with
  its text pack, runs them alternately (A1 B1 B2 A2 ...), installs and imports the text pack through
  `PackImportProvider` each run (not the connected task: it uninstalls the app and the pack with it),
  keeps the `KeyboardPerf` lines and writes a table of both and B against A; `--trace` builds profileable
  and sums the `canvas anim` sections, `--lock DIR` holds a mkdir mutex for each run on a shared device.
  `uat/tools/perf_picture.py` makes the animated picture of the A4 rows (`perf-picture.webp` in
  `app/src/androidTest/assets`).
  Systrace sections of the app: `adb shell atrace --async_start -c -b 32768
  -a io.github.sraw.youmo.bench view`, the test, then `atrace --async_dump` (a non-debuggable app's
  `Trace` sections show only when it is named with `-a`).

Worth checking by hand for keyboard changes: portrait and landscape; a password field (nothing
learned, no hold-to-talk); a URL and an email field (address keys); a search field (Enter acts);
switching input methods mid-input; rotating with Chinese half-typed; the app upgraded in place over
the last release (`adb install -r`), not only a clean install.

Observing the keyboard: `uiautomator dump` does not see the keys or popups (the IME window is not in
its tree), and icon-only controls have no text; tap by coordinates and judge by screenshots and by
reading the field's text back. In Chrome, read a field through DevTools (`adb forward tcp:9222
localabstract:chrome_devtools_remote`, then `Runtime.evaluate` over the page's websocket): exact,
composing text included. A web field's `autocomplete="off"` reaches the input method as
`TYPE_TEXT_FLAG_NO_SUGGESTIONS`, which English takes as any other field (words offered, corrected and capitalised by the settings).

### The iPhone keyboard's memory

- **Ended for memory, or crashed?** A crash leaves a report named `YoumoKeyboard` with a stack, read with the dSYM kept in
  `releases/`. The system's end for memory leaves none, only a JetsamEvent in the phone's 分析与改进 data. Before it the
  keyboard's journal (实时日志, kept with 完全访问 alone) has `memory warning` or `memory short` with the MB left.
- **The gate**: `CONFIGURATION=Release ios/tools/sim-test.sh <pack> test5Levels,test5LevelsHeavy,testShowings`.
  The run fails when a step's dirty and swapped memory passes `LEVEL_LIMIT_MB` (60, under the 77 MB an iPhone 11 on
  iOS 26.4 allows). Not judged by the footprint: its peak was 32 to 45 MB for the same code, by what the Mac had swapped out.
- A simulator has no limit and tells the keyboard of none left, so what passes there is tried on a phone too.
  What the keyboard does when short is `testMemoryShort`'s, in a Debug build alone, which `-testMemoryLeftMB` gives a number to run
  short of, and `MemoryWatchTests`'.

## User acceptance tests (`uat/`)

What a user does and sees, case by case, each on its own from a stated baseline (B0: reset, pinyin and
English, the test page `uat/fixtures/fields.html` open), run on a device by hand or by script, never in
place of the unit tests. A change in behaviour changes its cases in the same change; when a case and
`docs/` disagree, find which is wrong. A run is written down in `uat/runs/<date>-<device>-<version>.md`;
the case files hold no results. `uat/README.md` has the format, the baselines and the reset.

A case is the shared code's, not Android's, when all its 预期 is decided by Rust every platform runs and a test there
(or in the engine replay) carries its `@Uat`: its heading says `[共用]`. Any other leaves each platform its own part to show,
shown by a test of that platform's code or its script (a test of `ffi*`, `voice-ohos`, `typist`, `themes` or `kept` shows none: it
stops at the door, and is counted apart); `uat/platforms.tsv` says which platform has no such feature.
`uat.py counts` (CI) checks the marks against the tests and tells each platform's part asserted of applicable (P0 apart), and of the cases Android has too, how many each has asserted;
`--gaps <platform>` lists what is missing. A rule tested only through Android's shell is worth a small Rust test: it then holds
for all three.

The runner, `uat/tools/uat.py`: `up` / `down` (two emulators, emulator-5554 and emulator-5556, from the
AVD's snapshot), `run [--areas] [--ids] [--devices]` (`UAT_BUILD=release`: on the signed arm64
release APK, the debug package uninstalled first and installed back only for the cases that type into
its `TypingHostActivity`; the canvas is the app's default, so no switch is written), `release` (a release's whole device
run: that, then the cases a release build cannot do, and the `novoice:` ones, on the debug APK, in one record that says which
build each ran on; both APKs, of one version, and the packs are looked for before a device starts; it exits non-zero, naming
them, when cases failed or were blocked), `mark` (a visual case after its sheet is seen). One
script per case file (`uat/scripts/<file>.py`; handwriting's strokes in `hw_strokes.py`); a case in a
.md with no script is reported blocked (没有脚本), never left out, unless it has a **JVM** line: then it is a
`jvm:` case, its tests the ones carrying its `@Uat`; a case whose `needs=` names another
place (a run without the voice pack, the debug build, a release by hand, a real phone, the JVM) is listed as 在别处跑, not counted
as skipped. `debug:` is not written by hand: `mark_debug` gives it to a case whose script goes through `run-as` or a provider of
`app/src/debug`, itself or in a helper (`debug_door` follows the code), unless the helper or the case is marked `@both_builds`,
having another way on a release build; the case's .md says so in a **注** line, which `uat.py counts` holds to the marks. A run
works on its own clone of the APKs and packs (`hold_files`), so a build may go on beside it. The UI is read back by a resident `Dumper.java`, which waits for the screen to settle, so
the runner polls for what it waits on rather than sleeping; visual cases go on contact sheets, reviewed
per `uat/tools/sheet-review.md`. The debug build's `TypingHostActivity` is the native field for what the
WebView test page cannot set (an IME_ACTION_NEXT field, no personalized learning, a sensitive clip).
The composing row is read by its ids (`Device.code_row`, `preedit` and `syllables`: `code_row_text`, and
`code_row_syllables` for the 14 keys' syllable strip), not by its class: the strip scrolls too.
The two emulators share the Mac's cores unpinned (redroid's per-device `cpusets()` once took the
steady cases from 30/45 to 39/45, 2026-10-23); how flaky the timing-bound cases are on the emulators
is not measured yet: before taking a case that fails then passes for an app bug, compare
`uat.py flakes` over a few two-emulator runs (and `UAT_SLOW=1`), and record the counts here.
Details in `uat/README.md`.

Release gates 2 and 3 of the host replacement (0.4.0) (in-place upgrade from the `uat/fixtures/upgrade`
releases; the new build's backup round the other platforms and back, those releases' restored) are one command each, `uat/gates/gates.py upgrade|backups`, run
before every release from 0.6.1 (DECISIONS.md B14; gate 2 is paused, see below), each on uat.py's emulator of its own (`--port`,
default 5560, up from the clean snapshot and down after); the new build gets the text pack after the
fixture's files are in place. Results in `uat/runs/` (`uat/gates/README.md`). A `.debug` build is
upgraded by putting the fixture's files into its own directories and gets backups retargeted to its id;
the release APK is upgraded with `install -r`. Gate 5 (start, latency, memory side by side) is gone:
`uat/tools/perf.py` measures that. `uat/fixtures/upgrade/make.py` still exits (made for redroid): the
fixtures are the ones it made on 0.3.x/0.4.0, an in-place upgrade this build no longer supports, so gate 2
is paused till there are 0.5.x fixtures; till then the release's in-place upgrade is the manual cases
PR-14, ST-64, ST-67, ST-195 and TB-76.

## The pages' names (`tools/test_specs.py`)

What specs/ and CLAUDE.md name in backquotes (files, classes, functions, settings) must be in the committed code, comments
left out, and their links must open: `python3 tools/test_specs.py`, seconds; CI runs it with the other tests of `tools/`. A name it
says is gone was renamed or deleted: mend the sentence, not only the name. `ALLOWED` is for names that are not this
repository's (a system's, a Gradle task's, a script kept elsewhere), each under its reason; one no longer needed fails too.
It cannot tell a name moved to other code, nor whether a sentence is true.

## The testbed app (`:testbed`)

`testbed/` is a separate app, `org.fcitx.fcitx5.android.testbed` (输入测试台), with every kind of
native field (input types, imeOptions, focus chains), app behaviours an IME meets (clearing on send with
and without `restartInput`, rewriting TextWatchers, timed `setText`/`setSelection`, an InputConnection
that answers null, TYPE_NULL, dialogs, a shared view id) and a local WebView page, one page each,
opened by `--es page <name>`. It is a tool, not shipped and not depended on; framework Views only, so
it adds nothing to verification-metadata, and minSdk 29 like the app (the WebView test page's shell
needs 34). Each page logs its fields' events to a folding panel and to logcat (tag `Testbed`, JSON);
its debug build's `StateProvider` hands the fields' text, selection and composing span to `adb shell
content query` and to no app (it answers the shell and root uids only). `uat.py`'s `Device.testbed(page)`
and `testbed_state()`; pages and fields in `uat/TESTBED.md`. Compose fields are not there yet (no
Compose dependency in the repository).

## The theme maker's shared files (`web/theme-maker/test/testdata/`)

In 0.5.x the app and the user docs did not link the page; from 0.6.0 they do (新增主题 → 在网页上制作, `Const.themeMakerUrl`).
Its tests below run either way: the app reads the same format.
UAT cases that need a theme file take `from-app.theme` from this directory and rewrite it in python (as `push_theme` does), as each says.

The theme maker page reads the app's theme files (a 3.0 one it opens and makes 4.0), so the app makes
the files its tests read (`ThemeMakerRulesTest`): `migration.json` (a 2.1 theme, a whole one and one
missing what an older 2.1 left out, and each brought to 3.0 as the app brings it), `theme.json` (a 3.0
theme with everything), `from-app.theme` and `from-app-2.1.theme` (an export of this app's and of one
before 3.0). Each test compares its file with the repo's and fails on a difference;
`./gradlew :app:testDebugUnitTest --tests '*ThemeMakerRulesTest' -PupdateThemeMaker` writes them again,
and the page's own test then shows what it must follow.

The page's side: `node --test web/theme-maker/test/format.test.mjs` (Node 24; CI's `web` job and
the Pages workflow run it) loads `src/lib.js` as the page runs it and holds it to `migration.json`
(2.1 → 3.0 as the app does it), reads `theme.json` and writes it again as the app writes it, opens both
`from-app` theme files and refuses what the app's import refuses (the zip's limits, names, image sizes).
`from-web.theme` is the 3.0 file of `theme.json` the maker before 0.6.0 exported (that page is gone since
0.6.3; the file stays as it was).
`ThemeMakerFormatTest` (app JVM) closes the loop: `from-web.theme` imports as `theme.json`, and an app
export of it imports the same; and the maker's generated block `youmo-format` (the file's version, every
type's fields in the order written, held to what the engine's `look/reader.rs` reads and its
`look/writer.rs` writes: each field there, none left out, none more, every kind of each sealed type and
every value met; the limits; the defaults) is what the app has, through `ThemeMakerTestdata.block`, which
`-PupdateThemeMaker` lets write it, to `web/theme-maker/generated/<id>.json` (in git; the pages read
them from there). The test task takes `web/theme-maker` as an
input, so a change to the page reruns it. Nothing in those blocks is edited by hand.

Two pages: `index.html`, the maker (060-render-p3 M1) (`src/`: `page.html` with slots for the rest,
`style.css`, `maker.js`: the document, held to the engine by `test/maker.test.mjs`, `form.js` and
`panels/*.js`: the editing's forms (M2: one file a tab, put in as one script in their names' order),
held to the engine by `test/form.test.mjs`, `drawn.js`: the picture, toolbar and pop-ups as drawn, for the page and the skill, and a whole keyboard with its bar, for the skill and the skins' page, `browser.js`: what the pages ask of the browser (a skin's pictures decoded, a file saved, the fonts), `crops.js`: the crops let go and not cut yet, what is saved or undone waiting for them, their timing held by `test/crops.test.mjs`, `form-dom.js`: a tab drawn again under the field being typed in, for both pages, `ui.js`: the page), and `examples/` (`examples.json` and a folder of each example, put in the
maker's `youmo-examples` block); and `layout/index.html`, the layout maker (061-custom-layout §12; `src/layout/`: its `page.html`, `style.css`, `layout-maker.js`, `layout-edit.js`, `ui.js`, with the maker's engine, `lib.js`, the theme file's format, `form.js`, `form-dom.js` and `maker.js`: a `.theme` opened is read as the maker reads it), its examples `examples/layouts/` (`layouts.json` and a `.layout` each, put in its `youmo-layout-examples` block as they are, with `name=` as the label; `scene/tests/example_layouts.rs` checks each clean and holds its scenes, upright, turned, compact and split, the number one in each of its pads, to `src/commonTest/data/example-layouts/` on the JVM and in node). The maker and the layout maker run `src/lib.js` (everything the tests hold to the app's
3.0 file and zip). Neither page is in git (R25 B12): `node web/theme-maker/tools/assemble.mjs` makes
them from their sources (`web/theme-maker/.gitignore` keeps them out): the sources put in, each page's
generated blocks read from `generated/<id>.json` (each carries only the ones its `page.html` has a slot
for: the maker `youmo-format`, `youmo-engine-icons`, `youmo-bar-icons` and `youmo-examples` (from `examples/`), the layout maker `youmo-layout-examples`, `youmo-format`,
`youmo-engine-icons` and the engine), and the
Content-Security-Policy's `script-src` set to each script's SHA-256 (twelve on the maker and on the layout maker, seven on the skins' page;
nothing else runs, a script not hashed is refused). The pages' tests (`maker.test.mjs`, `layout-maker.test.mjs` for the layout page) assemble them in memory and fails
when a generated block is missing or the CSP's hashes are not its scripts'. Commit `src/` and
`generated/`; CI, the tests and `dev/serve.mjs` assemble the pages.
`test/maker.test.mjs` (node, needs the built engine; CI runs it with the other two): a document
saved opens the same (theme.xml first, files, `layouts/` kept as they are), 3.0 and 2.1 files open
as 4.0 through the engine's `convert30`, undo and redo (at most 100 back), the draft kept and given
back (a failing store is no draft, never a throw), every board and form of the preview's
environment builds; a picture picked always encoded anew (`PICTURE_SAVE`: long side ≤ 2560, JPEG
0.85, PNG only with transparency; one not an image refused before a decode), only images within the
app's limits decoded, save refusing what the import would (`saveProblems`), a pack's odd entries
opened as the app unpacks them, and the key picker's choice (`pickKey`: one key, adding one, tapping one off, the last stays chosen). `test/form.test.mjs` (the same): each tab's form operations write
the style text meant (a form edit changes the `<style>` of exactly that `select=`, the last that gives
the property, else adds one at the end; a style left with only its `select=` goes; what the form does
not know, comments and spacing kept), the engine reads every result, and the cascade check
(`YoumoEngine.sources`, `Cascade.sources`) names the style each value comes from; the forms write numbers within the engine's bounds (`YoumoEngine.limits`), and an icon the app would refuse (a PNG, an SVG past `SvgSubset`, which the engine's `readIcon` runs) is named and blocks the save. `from-maker.theme` and `from-maker-picture.theme` (the panels' save: a real PNG cut for each orientation, see-through keys, a gradient, an SVG icon) are
its saves, which `ThemePackImportTest` imports. `test/names-and-files.test.mjs` (the same): names and files as theme.xml has them: a name with XML's special characters, values with `>`, which files are still named, the effect images the app checks (≤ 256 px a side, size limit, .png/.webp only), theme.xml's size limit, the draft's files written once. The
site is `index.html` with the engine put in: the Pages workflow leaves `src/`, `tools/`, `test/`,
`fonts/`, `examples/`, `generated/`, `dev/` and `build/` out and writes its `index.html` (and `layout/index.html` beside it) with `assemble.mjs --engine <file>`; the workflow fails where the layout page lacks its script, its examples or its engine.
`test/layout-maker.test.mjs` (node, with the others) holds the layout page's document, editing and examples to the engine, a `.theme`'s boards offered as the app's import makes them (`themeBoards`), and its size to a budget (the number is the test's; `format.test.mjs` holds the engine's the same way); `node web/theme-maker/test/layout-smoke.mjs` (CI's unit test job, Chrome as panels-smoke) drives the page in a browser in a 1400 px wide window (`cdp.mjs`) and at 360 px: new from a base and from each example (the id given by the page, under 更多), editing, save, help, a `.theme` opened (its theme the preview's, a board of it started from); a key added to a full row narrowing it as a step of its own, a save with only a split row's warning not asking, a merge leaving no warning of keys it did not touch and the grouped board's input methods said under the preview, a group key named 「AD（分组）」, the icons in words and pictures, 加选 by touch, and 保存 among a phone's tabs.
`test/composing.mjs`, run by both smoke tests, composes a word in a field while another control changes and while the tab is drawn anew: the letters stay, the tab waits for the word (`form-dom.js`), which is in the file once.

The banner that recommends the skill (`.ai-tip`, once under the top bar and once in 新建, which covers the page on a first visit) and its
steps (`#ai-panel`) are both pages': `src/ai.js` measures its height for the preview;
`src/ai-steps.html` is how the skill is installed, put in both by `assemble.mjs`. `test/ai-tip.mjs`, run by both smoke tests, drives it.

The two tabs at the top (`#pages`: 做主题, 做键盘) are both pages' too: links between two pages, `src/tabs.js` in the head. Two rules hold them: whatever is on the page
when a tab is pressed is in the draft or asked about, and what opens on coming back is the newest of this window's or asked about.
- Pressed, a tab waits for what is being worked on (files read, pictures made: `T.during`; not the picking of a file, which an older browser never says was cancelled), 15 s
  at most, and leaves only with what the page shows in the draft: written again where it is not there any more, asked about (`#leave-panel`) where it cannot be (the store
  refusing, a layout past its size, the limit) or where another window's draft has taken its place.
- Each draft has an id. The window's `sessionStorage` note (`youmo-tabs`) lists the ids it wrote or took up on each page: a draft of another id is another window's, also in a
  duplicated tab, whose copy of the note ends at the copying. The note also keeps the preview's environment and the editing's tab with the draft they were left with.
- A new keyboard nothing was changed in goes in the draft over the one before, kept with it (`under`): 撤销 gives that one back, 丢弃 asks about it.
- That a tab was pressed is in the note too (`to`, `when`), read once as the next page's head runs and taken away, good for a minute: a reload, a bookmark, another window or
  a tab opened with the middle button is none, and asks. With no `sessionStorage` every page asks.
- The drafts' database is opened again where the browser closed it (its `close`, or `InvalidStateError`) or did not open it (`maker.js` `idbStore`).
- A draft that could not be read as the page opened is not taken for none: the read is tried twice more (`firstDraft`), then the page says so and
  writes no draft until it is loaded again, so the one there stays (`tabs-lost.mjs`). A file dropped meanwhile waits for it, else the draft or the new one would go over the file.
- What a table's keyboard is told (`TABLES`: `tableExtra`, `tableLookUp`, `roots`) and the words for what a board lacks (`lacks`) are in `maker.js` alone; the layout page and the skill read them there.
- A draft is written in one IndexedDB transaction (`maker.js` `keepDraft`): two windows' writes one after another, a page closed half way through leaving the one before. A page being
  closed asks for all of it at once, first the words alone over the files already there (`draft-late`): a file of some 2 MB does not get there before the page is gone. What opens is the newest whose files are there.
  It asks on `beforeunload`: Chromium may say `pagehide` seconds late, with the page open anew by then.
  A big file put in within the last half second before closing can still be lost.
- A page 后退 gives back older than this window's draft is loaded anew. 新建 and the draft's question take `#pages` in while open, so the tabs work over them.

The layout page's preview offers the theme maker's draft (正在做的主题, `making` in `src/layout/ui.js`), its choice until another is made; it only reads that draft.
- The kept choice is `making` also while there is no draft that draws; the default theme is drawn and shown then. So a theme begun later is taken up, and nothing is asked.
  A draft's environment says `chosen`; one without it is from before this choice was there, and its Material is read as `making`.
- The layout does not wait for it: a draft that is damaged, past the format's sizes or never answered leaves the default theme.
- It is read as the page opens and on coming back to the window, by the draft's id (`draftHead`), and again a second later: the other page writes as it is hidden.
  A read that fails leaves what is shown and is asked again on the next look.
- The theme's `<layout>`s are not given to the engine. Its picture is laid under the bar and the keys as one, as the app has it, though this page draws no bar.
`test/tabs-theme.mjs` (run by `tabs-smoke.mjs`) holds this.

`node web/theme-maker/test/tabs-smoke.mjs` (CI's `web` job, with the other two; `SHOTS=<folder>` for its pictures) drives all of it (`tabs-lost.mjs`: what must not be lost), and holds
the top parts to one place on both pages at five sizes. Headless Chromium loads a page again on 后退, so a page given back as it was is told by the event alone.

The skill for AI agents (`web/theme-maker/skill/`, `youmo-theme-layout.zip` beside the page): `node web/theme-maker/tools/pack-skill.mjs <out.zip | folder>`
puts in the format's reference (`docs/`), the examples, the engine built and the maker's own scripts, none of them kept twice.
`src/drawn.js` is what both the theme maker's preview and the skill's `preview` draw around the engine's scenes (the theme's
picture blurred and dimmed, which the layout page draws too, the toolbar's buttons, a sample pop-up): change it there, never in one of them. The pet's place in
the skill's picture is still its own, rougher sum.
`test/skill.test.mjs` (node, needs the built engine; with the others) unpacks that zip and runs it as an agent does: every
example passes its check, files the app refuses give an error and exit code 1, every element and attribute the readers in
`lib/engine-rs/scene` read, and every action, `when=` switch and
role, is named in the reference (so a new one goes in `docs/` first), and a picture is drawn where a browser is (the toolbar's
icons in the size the theme gives, a blurred picture whole to its edges).

### The engine in the page (060-render-p3 W1)

The page carries the Rust drawing engine: `lib/engine-rs/ffi-web`, `youmo-scene` as a wasm module (no wasm-bindgen: a
request's bytes in, an answer's out, and the page's text sizes asked for through one import). `web.rs` answers every
question (read a theme 4 or a layout with problems as values, build a scene, a popup or the bar in an environment given
as its json, check, convert and write layouts, the built-in layouts and themes, and where a key gets each property
(`sources`, the maker's cascade check) and its own `class=` names (`keyClasses`, the maker's 一组键)); a scene comes back
as `wire.rs`'s bytes, the encoding Android's and HarmonyOS's painters read. The page holds a theme or a layout as its
text and sends it each time, the last few read kept in the module, so there is nothing to free. `web/theme-maker/src/engine/`
is the page's side: `bytes.js` (the encoding), `canvas.js` (`CanvasMeasurer`, measureText's boxes; `CanvasPainter`,
ScenePainter op for op) and `engine.js` (`YoumoEngine`, which checks the page's values). Another input method's skin and a
theme 3.0 are converted there too (`skins.rs`; the file is unpacked by `youmo-skin-zip`, the apps' own reader): the page decrypts Sogou's container (WebCrypto), decodes pictures
and writes PNGs; a conversion lacking a picture answers `wanted` and is asked again with it, GB18030 is read by the
browser's `TextDecoder` through an import, and `late` ends one past its 60 s. The pet's preview, its sheets' limits and
the letters hard to read are the engine's answers as well (`petFrame`, `petSheet`, `lowContrast`), the words the page's.
wasm cannot unwind: a panic traps, that question answers `ok: false` with what it said, and the next has a new instance
(one is kept made, as an old Chromium makes none at once on the page's thread). A skin it falls over is told as a broken
file, after once more without key layouts (the app leaves only a bad one out), or, where it had no more memory, as a skin too big (`MEMORY`); an instance grown past 64 MB by a skin is
not kept, as its memory never shrinks.
`./gradlew :lib:keyboard-scene:youmoEngine` (cargo with rustup's `wasm32-unknown-unknown`) writes
`build/youmo-engine/youmo-engine.js`: the module gzipped in base64 and the three scripts in one (indents and
comments dropped, `<!--` and `</` escaped), node's `require` of it ready at once, a page's global `youmo-engine` once
its `ready` is (`ui.js` awaits it; undefined where the browser cannot run it, which the page then says). The page's CSP
has `'wasm-unsafe-eval'` for it (Chrome 97, Firefox 102, Safari 16; unpacking it needs `DecompressionStream`: Firefox
113, Safari 16.4). The engine is not
in git: the page assembled without `--engine` has `NO_ENGINE` (a comment) in its `youmo-engine` script. `node web/theme-maker/tools/assemble.mjs --engine [out]` writes
the page with the build's engine in that script and the CSP's hash of it (`out`: `build/index.html`,
not in git); the Pages workflow publishes that, and `dev/serve.mjs` serves it at `/theme-maker/` (the layout maker at `/theme-maker/layout/`, the skins' page at `/theme-maker/convert/`, so the pages' links to each other work). The
four subset fonts (`fonts/`, `tools/subset-fonts.py`: Roboto and Noto Sans CJK SC from Robolectric's
runtime, cut to what a keyboard shows, 160 KB) are in git, in a `youmo-fonts` style as data URLs: they
depend on no engine code, as `youmo-engine-icons` depends on the app's drawables only. The page's test
holds the page assembled without it to `NO_ENGINE`, and the page assembled with the build's engine (in
memory) to the build, to its budget (`format.test.mjs`), to its scripts and their hashes, and to the other but for that script; CI builds
the engine and assembles the page before the node tests, in the `web` job and the Pages workflow.
A page that uses the engine needs it put in: opened straight from the repository, `index.html` has none.

#### The skins' page (`src/convert/`, `/theme-maker/convert/`)

A skin file chosen or dropped, converted and shown, its `.theme` saved or the maker opened with it: for who only wants the
conversion. No rule of its own: `M.openSkin`, `skinLayouts`, `save` and the words are `maker.js`'s, the drawing `drawn.js`'s
`keyboard`, the engine the makers'; what a skin's file is refused for is always said as a skin's (`openSkin`, not `open`: a
`.theme` is none). The conversion holds the page's thread, so 正在转换 is painted first, its ring turned by a transform
alone; the keyboards are drawn one at a time. The night is shown where it looks other than the day. 去制作页接着改
leaves the file itself in a store of its own (`handSkin`, `youmo-skin-convert`; the draft's store would lose the draft) and
goes to `../#skin`; the maker takes it out (`handedSkin`), asks about its draft first as ever, then opens the file as one
dropped; a browser that keeps nothing stays here and says to download it. `node web/theme-maker/test/convert-smoke.mjs` (CI's `web` job) drives it at 360 and 1280 px, light and dark
(`SHOTS=<folder>` for its pictures, `SKIN=<file>` for those of one more); its size is held by `format.test.mjs`.

What holds the library to the app:
- `scene/tests/facade_shots.rs` writes `data/facade/shots.json`: how each snapshot was asked for (the
  board, the environment's json, the theme as a recipe of a test file, its styles and fonts; a
  popup's request), and `data/facade/look-3.0.xml`/`look-3.0-files.txt`: the test theme 3.0 made 4.0
  by `look/theme.rs`. Recorded with the snapshots (`PARITY_RECORD=1`), compared otherwise.
- `web/theme-maker/test/engine.test.mjs` (node, needs the built engine; CI's `web` job runs it
  with format.test.mjs) builds every snapshot through the facade from shots.json and compares
  `scene.text()` with it, converts look-3.0.json, writes a theme, reads layouts with and without
  their fragments, and paints each scene of `testdata/paint.txt` on a recording 2D context. Raster icons and
  stickers, which paint.txt has not, are its own cases: the recording context writes a `raster <tag> <box> a=<alpha>`
  line for each picture laid and ` within` on a fill laid `source-in` (a tinted icon's colour in its shape), so the
  test holds the 3-times cap, the tint's alpha and a sticker over the face with its words where it is not in.
- `paint.txt` is the app's `EnginePaintTest` (Robolectric, NATIVE graphics):
  ScenePainter's calls on a recording Canvas for 20 shots, normalized to device pixels to a tenth
  (fills, fills less a shape, blurs as their sigma, strokes, text with its weight, size, squeeze,
  spacing, stroke and shadow, icons by name, clips); the node test compares them line for line, a
  tenth's difference allowed (floats against doubles). Its recording context makes the painter's
  layers and writes what is drawn on one as it is laid (a shape cut out of a fill its `less=`, the
  alpha laid with the colour's, a shadow's colour and blur). A `blur=` holds the painter's sigma
  arithmetic to the app's and no more: both sides write the sigma from the op's radius by the same
  formula (the app's line from the op, not from Skia's mask, which a Canvas does not show), so the
  comparison cannot see a blur drawn wrong; the pixel smoke below does. The test also writes the icons the scenes name
  into the page's `youmo-engine-icons` block and each shot's picture to `app/build/w1-pixel/`.
  `-PupdateThemeMaker` writes them again.
- The nine-slice, the picture, a gradient and a ripple, which no snapshot has, are `test/painter.test.mjs`'s
  (`canvas.js` alone, no engine built; its cut held to NineSliceLayout's cases), and the layers' calls: a shape
  less a path that crosses itself (cut by the nonzero rule, as Path.op's DIFFERENCE of winding fills),
  an inner shadow, outlined text not opaque laid once, an outlined text's shadow, letters set one by
  one on a canvas without `letterSpacing`, an icon's stroke defaults; and the measurer's cache (the last 1024 asked
  for; none kept while its font is not in: a page awaits `document.fonts` before it builds), the page's fonts' extents
  (their sources' head yMax and yMin, Android's FontMetrics top and bottom) and fallbacks.
  `ScenePainterGradientTest` (app, NATIVE graphics) holds the app's gradient to its colours in pixels.
  `VectorIconJsonTest`: a drawable the page would draw otherwise (a clip-path, a path of no colour or
  of a fill and a stroke, a stroke's alpha, cap, join or miter limit not VectorDrawable's default) is
  refused when the icons are written.
- `node web/theme-maker/test/pixel-smoke.mjs` (local, not CI: needs Playwright's headless shell or
  `CHROMIUM=`) draws six groups of shots in Chromium through `dev/engine.html` and compares them
  with `app/build/w1-pixel/`: under 2% of pixels off by more than 48, under 0.2% in 5x5 areas off by
  more than 16 (the plain board against the app's with q pressed must fail it, and does).
- `node web/theme-maker/test/panels-smoke.mjs` (CI's `web` job on every push and PR, with the runner's
  Chrome, DECISIONS.md B13; locally the same Chromium as pixel-smoke) drives the maker's 字和图标 tab by mouse and by touch: a field edited, then the next field typed into or a box tapped, both kept (a value edit updates the controls in place, never draws the tab anew); after undo with a field focused every field shows the document; a colour row after undoing a rename edits the colour it names, and the crop shows a picture replaced by one of its size (a row of another name, a box of another data-key is put in whole). The colour codes are hidden until 显示颜色代码; the crop, zoomed and dragged, is cut when let go (no button), each an undoable step, the focus kept in the tab; the tabs 栏, 弹出, 面板和窗口, 尺寸, 动效 and 信息 each draw, an 信息 edit keeps the next field focused, 试一下 plays, and the environment's typing bar grows the preview; the keyboards are a row over the preview (注音 and 乱序17 among them, 打开 .layout… last), a Shift-click adds a key to the one picked (a selector each on 按键) and 加选 on makes a tap drop it again. `test/usability.mjs` (run after `newcomer.mjs`): 只改 q's 单独改 and yellow picked over 45% see-through letters write opaque colours, its opacity said and each control named by its colour; a key face 1600×1200 and a sticker 900×700 taken and saved at 1024 and 512; a theme that cannot be drawn leaves the preview faded and said, three missing colours one line whose 用默认颜色补上 leaves no error; a photo and a cut-short .theme opened say where a picture goes and to download again; 换手机看 shows its numbers under 自定义 only. `test/late.mjs` (last): with every decode slowed, a crop let go is in the file saved at once, undone by ↶ at once, in the draft of a page closed before it is ready, and never put on another picture or theme; 保存 pressed twice meanwhile saves one file; one that fails stops that 保存 with a message and puts its box back; one that never ends is given up (its 15 s made short), ↶ and the next crop working after it; a draft whose crop fails opens all the same and keeps the crop while it is tried; the five uploads that are drawn smaller are left out, and said, where another theme was made meanwhile; 横屏放大 keeps the focus and a key held on it is one step; another theme that cannot be drawn leaves no keyboard of the last one.
- `web/theme-maker/test/skin-import.test.mjs` (node, needs the built engine; with the others): the skins of
  `tools/make-skin-fixtures.mjs`, made afresh each run (none in the repository: a Baidu `.bds`, a Sogou skin sealed
  with the public key, sealed in a ZIP and plain, an iFlytek `.it`, a Trime theme on its `__include`, a Finder ZIP,
  a 仓 `.cskin`), each converted and opened as the app converts it, the sealed and the plain alike, the notes and
  errors in the app's words, the layouts' box not ticked, a broken `.theme` not taken for a skin, ZIPs as skin tools
  write them and as they spoil them against unpacking (`SPOILS`, a test each), and the pixel and byte budgets. `pet.test.mjs` (the same): the 宠物 panel's `<pet>` read by the engine,
  its sheets held to `PetLimits` as the app's import holds them, a theme with a pet saved with `min-app` 0.6.3 (one
  standing on the keyboard, 0.7.0).
  `panels-smoke.mjs` also drops `sea.bds` on the page (新建 open, or another dialog: each closed while it converts),
  then the sealed Sogou skin, the `.cskin` and a broken `.theme`.
- The app's side of a skin: the door's own (`lib/engine-rs/ffi/src/skin_tests.rs`: each refusal, the time, a close, bad files), the app's `ThemeSkinImportTest`,
  `AndroidSkinCodecTest` (pictures, AES), `ThemeImportLayoutsTest`, and
  `uat/SkinImportUatTest` (ST-200–211, ST-213, ST-214 on samples `SkinUatSamples` makes in memory: the converted
  `theme.xml`, the pixels of the files it writes, the confirmation's text, the export, `ThemeLayoutsToList` into
  `CustomLayouts`, the 0.6.0/0.6.3 `min-app` and an older app's refusal). A real skin, which the repository never
  holds, is tried by hand: `UAT_SKINS=<dir>` for ST-101 on a device.
- A skin's conversion (`lib/engine-rs/scene/src/skin/`): skins of every format, and direct calls of `yaml`, `json`,
  `rime_compose` and `layout_writer`, are in `lib/keyboard-scene/src/commonTest/data/skin-corpus` with what comes of each.
  `scene/tests/skin_corpus.rs` makes each again byte for byte (`PARITY_RECORD=1` writes them anew, `SKIN_CASE=<stem>` makes one) and
  converts the corpus cut and flipped. What no conversion shows: `skin_refusals.rs` (why a skin is refused, the
  sealed container, limits), `skin_looks.rs` (looks made by hand, the pack's room), `skin_parts.rs` (the readers' own parts, 10⁵-key texts held to a time), `hostile_skins.rs`.
- `node web/theme-maker/dev/serve.mjs` serves `dev/engine.html`, a preview of any board, theme,
  size and form drawn by the engine; development only, never published.

## Custom layouts (061-custom-layout L1–L8)

The `.layout` format and its check are the scene crate's, held by its tests: `layout_reader.rs`, `layout_writer.rs`,
`layout_check.rs` (every finding's key, said by the app's strings and the page's table), `layout_lacks.rs`
(`split-scaled` too), `pack_layouts.rs` (a theme pack's board made a layout of the user's), `example_layouts.rs` (the
page's examples). ime-core holds what the app decides with them:
`CustomLayoutFilesTest`, `KeyShortcutPagesTest`;
engine-binding's, on the Rust rules: `LayoutImportTest` (an import, its warnings and refusals), `RestorableLayoutsTest`,
`CustomLayoutChoicesTest`, `OfferedLayoutsTest` (what is stored and listed), `PanelLayoutsTest`, `RenamedKeysTest`, `ImKeyboardsTest`, `OfferedLayoutsUseTest`, `ThemeLayoutSwitchTest`. The app's: `CustomLayoutsTest`, `CustomKeyboardTest`, `BackupLayoutsTest`,
`PopupOverridesLayoutTabTest`, `SceneLayoutsTest`, `ThemeLayoutsToListTest`, `LayoutTextsTest`, `LayoutAddMenuTest`
(and At29). The layout page: `test/layout-maker.test.mjs` (node: its edits, the page assembled and its budget), with
`test/layout-smoke.mjs` driving it in a browser. Devices: uat ST-150–188, PY-153–155, SP-51.

## Themes 3.0's golden files

`lib/engine-rs/parity/looks/`: `looks-in.txt` (a theme file's text a line) and `looks.tsv` (what is made of it: the
reader's word, the app's, theme.xml, its files' names, the json written and as the app saves it), held to by
`lib/engine-rs/scene/tests/looks.rs`. The cases: every theme 3.0 and older in the repository, the edges of each limit, and
made-up themes, whole and spoiled. `looks.tsv` anew: `PARITY_RECORD=1 cargo test -p youmo-scene --test looks`.

## Rust's values through the app's door

Kotlin's own readers, writers, checkers and converters are gone (0.8.1): the Rust scene crate alone has them, and its golden
files are made anew by it. What the app gets of it is held in `:lib:engine-binding:test` by the digest of every answer,
`src/test/resources/told/` (`SceneFilesValuesTest`: each question of `SceneFiles` over the app's, the page's and the tests'
layouts, themes, icons and sounds, whole and spoiled; `RustScenesTest`: every built-in board and popup), written by
`-Ptold.record=true`. A test that needs a layout, theme or scene has it from `TestScenes`, a constant with no door from
`SceneConsts` (ime-core's test fixtures), which reads the Rust source.

## The keys' golden table (060-keys-unify)

Every key's long press, first and marks on every keyboard is one reviewed table,
`lib/ime-core/src/test/resources/keys-golden.tsv`: columns `keyid board state items first up down`; in `items` a
bare text is `AsKey`, a `=` suffix `AsIs`, `#N` `Keypad(N)`, `@action` an `Action`, the row and the symbols split by `|`.
The boards (`board`) are pinyin full, nine, 14, 18, 双拼 nine and 18 (微软),
English full and nine, a theme's own groups (`theme-k18`: 0.6.0's theme maker example 薄荷 17 键's `layouts/k18.xml`, keyboard-scene's test data `mint-k17` since L8), both 注音,
the number pad, the symbol picker, emoji, kaomoji, emoji search and the expanded candidates; the states
`default`, `shift`, `zh` (Chinese punctuation) and `roots` (a table's roots).

- Made once: before the resolver, a throwaway export test on the old code wrote what each key did then,
  a file of its own; the resolver wrote `keys-golden.tsv`; the two were
  diffed and every difference tied in the commit message to the design's D1–D9 / I1–I18. A later change to the
  golden table says why in its commit message.
- The resolver (`youmo-board`'s `key_resolver`) is held to `lib/engine-rs/parity/keys/key-resolver.tsv`, recorded from the
  Kotlin one that passed this table: every key of every board as built in, and under made-up lists. Of the table itself only
  its names are read (`scene/tests/layout_small.rs`; what each built-in board's keys hold is `parity/keys/built-in-boards.tsv`). App
  `KeysEverywhereUatTest` holds what the keyboards really pop up and draw to hand-written expectations, and
  `DisplayIsTypedUatTest` the real popups to the resolver's result: neither reads the table.
- The format and the migration: `KeyListsFormatTest` (every rule of the grammar), `KeyIdRoundTripTest` (every name the
  built-in layouts and 0.6.0's 17 keys example pack (`mint-k17`) give, and odd orphan names, through `serialize → parse`), `KeyListsWithTest`
  (when a line is dropped; the `@3` marks), `DowngradeTo060Test` (0.6.0's own reading of `key_lists` and `key_swipes`,
  frozen: a marked list its defaults never written over, a `vtext:` slot its default, the rest kept), the golden
  `key-resolver.tsv` (items of variables and as they are among its lists), `youmo-board`'s `tests/key_lists.rs` (0.5.2 and
  beta1 prefs in `tests/keys-migration/` to `@1`; the golden `key-lists-migration.tsv` has `upgrade`'s `@1` → `@2`), app `KeyListsUpgradeTest` (0.5.2
  backups built in memory, `v052()`, imported through `UserDataManager.import`, restarted, reset, and
  before the first unlock; `uat/fixtures/upgrade/` holds only v0.3.x and v0.4.0 backups).
- The web page and the app agree: `scene/tests/default_marks.rs` compares the default marks of every built-in
  layout with `src/commonTest/data/default-marks/<layout>.json` (recorded with
  `PARITY_RECORD=1`). The app has no test of its own holding `KeyResolver.marks` with no user settings to the same json: the resolver
  and the page share keyboard-scene `keys/` (`KeyDefaults`, `SlotDefaults`), which is what keeps them alike.
- Lint: `scene/tests/built_in_layout_lint.rs` reads only the built-in `layouts/` (a theme's own layouts may keep the
  old attributes): no `swipe-up`/`alt` on a character key, no `<popup>`/`long-press`/`swipe-up` on a function key, no
  `mark="false"` but on the address keys, qwerty's `;` and `*` and 注音's two layouts (`zhuyin.xml`, `zhuyin-nine.xml`:
  no room for a corner) (`mark_off_kept`), a `shortcut=` on every editable key that `KeyId.of` reads but the address keys,
  `number-row.xml`, `emoji-search.xml`, the roles back/lock/reading/lookup, the keys search/emoji/emoticon/page-up/page-down,
  the number pad's operator keys and qwerty's `;`/`*` (`unnamed_kept`).

## Golden files from upstream fcitx

The host is fcitx ported to Rust, and the native sources are not in the tree. What fcitx does is kept
as golden files, made by scripts that fetch upstream at the commits the host was ported from, so they
regenerate without a checkout of fcitx:

- Key symbols: `lib/ime-core/tools/keysyms-gen.py` downloads fcitx5's `keydata.h`, `keynametable.h`,
  `keynametable-compat.h` and `keysymgen.h` at 442edbc9 (SHA-256 pinned) and
  writes the committed `host/KeySymUnicodeTable.kt`, `host/KeySymNameTable.kt`, their Rust twins in `lib/engine-rs/host/src/key/`
  and `src/test/resources/keysyms/*.tsv` (what `Key::keySymFromString`/`keySymFromUnicode`/`keySymToUnicode` return);
  `KeySymsGoldenTest` and the `youmo-host` crate's `tests/key.rs` run `KeySyms` over every name, every keysym to 0xffff
  and every code point against them.
  Not part of the build; rerun by hand.
- Quick input, Unicode and the INI rules: `lib/ime-core/tools/host-golden` and `tools/fcitx-ini` compile
  fcitx5's own code at 442edbc9, fetched by `tools/upstream.sh` (GitHub tarball, SHA-256 pinned; also
  fcitx5-chinese-addons 0d3fd040), and write `src/test/resources/host/{charselect,quickphrase}-*.tsv` and
  `host/ini/` (specs/host.md). Rerun by hand: `build.sh <out>` then `gen.py`,
  but not `fcitx-ini`'s over the whole set: it would drop the options added since, which are written into the files by hand
  (specs/host.md, the golden files under `host/ini`).
- OpenCC: `lib/ime-eval/tools/opencc/build.sh <work>` builds OpenCC ver.1.2.0 from its tarball
  (SHA-256 pinned; its `.ocd2` came out byte-identical to those 0.3.x shipped), and `golden.py <work>`
  runs `opencc -c <config>` for all 14 shipped configs over every dictionary key of the release, every
  Chinese sentence of `lib/ime-eval/data` and edge cases, into
  `lib/engine-rs/host/tests/opencc/golden.tsv.gz` (82,800 cases, 1.6 MB).
- scel2org5: `uat/fixtures/scel/` holds `.scel` inputs and what the 0.3.2 release's `libscel2org5.so`
  writes for each, made on redroid by its `make.sh` (README there). The import reads `.scel` in
  the engine (`user::imports`); its tests hold it to these byte for byte, the two broken files
  failing as `IOException`.

## Parity of the two hosts (history)

While the native fcitx host and the Kotlin one both built (fcitx-replacement §7.2), a device tool
(`uat/parity`: a test editor app, a recorder, `ime-eval parity-*` to generate, seal and compare key
sequences, with the engine's fingerprint in each file's header) ran the same
sequences on both and compared what the user saw, call by call. The native host is gone (the tag
`native-last`), its recording can never be made again, and the device side was made for redroid; it
was deleted in 0.6.1 (the user decided on 2026-11-13 not to keep a device tool no device can run; git history before that has it). What is left is the JVM side's
model of a device run: `ParityReplay` (`lib/ime-eval/src/uatTest`, with `Step`, `Sequence`, `State`
and `Output` of `eval/parity/ParityFile.kt`, given the input methods as a list) runs a sequence on `HostReplay` as the driver did
(the editor apps' uids and fields, the bar kept over another app, the keyboard put away by a single-line
field's Enter, keys 200 ms apart on the replay's clock, `HostReplay.TAP_MILLIS`), and
`HostReplayUatTest` holds the host to what the devices showed.
