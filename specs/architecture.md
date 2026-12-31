# Architecture

## Modules

| Module | Kind | What it holds |
|---|---|---|
| `lib/ime-core` | plain JVM (`java-library`), no Android on the classpath | What Kotlin still holds beside the Rust crates: the values that pass to and from them (`engine/`: settings, snapshots, learning's operations, the `EngineDoors` the app calls; `host/`: keys, options, config files, the profile; `input/`: gestures, layouts, sizes) and a few decisions only Android or the JVM makes (`input/`: `PasswordField`, editor traits; `input/voice`: the microphone button and the space bar's hold; `pack/`: Play's own pack; the `device/` pinning). No engine and no host: those are `lib/engine-rs`. Tested in milliseconds. |
| `lib/engine-rs` | Cargo workspace, outside Gradle | The engine (`core`), the input method host (`host`), the keyboard's decisions (`board`), the drawing engine (`scene`), voice's (`voice`), the settings, packs, backups and themes every platform shares, and each platform's binding (`ffi` Android, `ffi-ios`, `ffi-ohos`, `ffi-web`). [rust-engine.md](rust-engine.md), [host.md](host.md), [engine.md](engine.md). |
| `mac` | Swift, built by `mac/tools/build.sh` (swiftc, no Xcode project) | The macOS input method, its engine in the same process (`lib/engine-rs/ffi-mac`; `Engine` is the seam, `Host` what the engine asks of the app): `YoumoController` (InputMethodKit's, which keeps nothing), `Shell` (the process's one: what goes into the program's text), `CandidateWindow` and `WindowPainter` (a scene drawn with Core Text, so emoji keep their colours). `SceneBytes.swift` and `ScenePainterShapes.swift` are iOS's files, compiled here too. `Installer`: what the package runs (specs/data-and-build.md) |
| `lib/engine-binding` | plain JVM (`java-library`; its tests on the host's build of the library) | `lib/engine-rs/ffi` for Kotlin: the generated bindings and the `Rust…` classes the app calls (`RustHostDoor`, `RustEngines`, `RustKeyGesture`, `RustEditing`, …). |
| `app` | Android application | The `InputMethodService`, the keyboard's views and windows, the settings UI, file-backed managers (clipboard, themes, dictionaries, backups), `core/`: `KotlinHost` (the `HostApi` over the Rust host, on one thread), `EngineBridge` (the engine's Android side). No native code of its own. |
| `lib/keyboard-scene` | Kotlin Multiplatform (JVM alone), no dependency but the standard library | The values of layouts, themes and scenes as the app has them, what the Rust `scene` reads and draws handed over by `lib/engine-binding`; the cascade the app asks of a theme for its own views; the keys' names and default lists; the built-in layout and theme files. In detail: [lib/keyboard-scene](#libkeyboard-scene) below. |
| `lib/ime-eval` | test sets and JVM tests | The sets typing is measured on (`data/`; measured by `youmo-eval`, `lib/engine-rs/eval`) and the UAT cases run through the app's data (`:lib:ime-eval:uatTest`). Never shipped. |
| `lib/ime-dict-tool` | JVM CLI | Cleans corpora, mixes and prunes language models, finds new words, for data releases. The engine's data files are compiled by `youmo-dict` (`lib/engine-rs/dict`). Runs on the build host only. |
| `lib/sherpa-onnx` | native | The speech recognizer, vendored and built from source; its models are the voice pack's. |
| `lib/funasr` | Android library, native | The enhanced voice pack's recognizer: Fun-ASR's `runtime/llama.cpp` (vendored, then made a library) on llama.cpp/ggml, CPU only, arm64 only; `FunAsr` is its JNI (`libfunasr-jni`), ggml's CPU backend picked at open by the phone's features. Its README says what changed upstream. The scheduling over it is `youmo-voice`'s (`lib/engine-rs/voice/src/fun`); its Kotlin side (`FunRecognizer`, cores, heat, calibration) is ime-core's `input/voice/funasr`. |
| `lib/handwriting` | Android library, native | The handwriting recognizers' runtime: onnxruntime (the very file sherpa-onnx links, so the APK packs one) and a small JNI to it, `OrtModel`, which runs an ORT-format model mapped from its file (the text pack's models, and the voice pack's polish tagger); and `libyoumo-cpu`, the cores' affinity and the SDOT self-test, without onnxruntime. |
| `codegen` | annotation processing | Generates the app's key and scancode mapping tables. |
| `harmony/` | HarmonyOS app and input method, ArkTS (hvigor) | The keyboard and the app over `ffi-ohos` and `typist`; its files: [harmony/README.md](../harmony/README.md). |
| `ios/` | iPhone app and keyboard extension, Swift (xcodegen, `ios/project.yml`) | The same over `ffi-ios` and `typist`; its files: [The iPhone's files](#the-iphones-files) below. |
| `web/theme-maker` | static pages | The theme and layout makers over the Rust `scene` as wasm. |
| `build-logic` | included build | Gradle convention plugins: Android conventions, data download and compile, voice data, permission check, version from tags, detekt. |
| `lexicon/` | data | The curated new words, removed and corrected readings, misreadings, Latin words: decisions kept in the repository. |

Dependencies point one way: `app` → `lib/ime-core` → `lib/keyboard-scene` (an `api` dependency, so the app sees it too); `lib/engine-binding`, the doors to
`lib/engine-rs`, → `lib/ime-core`; `lib/ime-eval`'s UAT cases → the binding. Nothing in `ime-core` knows Android or the app.

The engine core reaches files, threads and the clock only through the ports its binding hands it (files mapped or
read by path, an `Executor`, a clock; [rust-engine.md](rust-engine.md#the-boundary)). `UserFiles` / `LogFile` of ime-core's
`engine/platform` are for the config files Kotlin still keeps (`ConfigHome`), a test handing `MemoryFiles`.

### lib/keyboard-scene

The values the app has of the Rust scene engine (`lib/engine-rs/scene`; specs/rust-engine.md), which alone reads, checks, writes and draws: `Scene` and its ops, `Layout`, `Theme` with its `Cascades`, `ThemeLook` (3.0), `Env`, `Parsed`. The app asks the cascade itself for what its own views take of a theme (`BarLook`, `PanelLooks`, `WindowLooks`). A key's names, default lists and marks (`keys/`), the pet's machine and the screen's shape are here too, each with its Rust twin. The engine reads layout format 1 and theme format 4 (problems as values with lines; a theme read gives warnings too: names of a later stage of 060-render-p3, `Values.RESERVED`, read and ignored rather than refused, so a theme for a newer app still imports; a theme has a light version, a dark one or both (`variants=`, `<colors variant="dark">` over the light one's), `system(name, fallback)` colours, in `<colors>` and in style values alike, from the `SystemColors` the caller passes (a light and a dark map: the light `<colors>` take the light roles, the dark version the dark ones), and `<meta>` whose `min-app` newer than the app's version refuses it; the app passes the system colours (`ThemeMonet.systemColors`) to its built-in themes since T3, the theme 4.0 files of `src/commonMain/themes/` (copied into its raw resources as the layouts are), and, at a pack's import, its release's version (T8a: `ThemePackFiles.check`). The authors' reference of format 4 is [docs/theme-format.md](../docs/theme-format.md), its property and reserved tables held to `Values.PROPERTIES` and `Values.RESERVED` by `scene/tests/theme_format_doc.rs`. The reserved lists: `Values.RESERVED` (style properties; no new value of today's is left reserved since T4b and T7a; T7b's `blur`, `ink-color`, `ink-width`, `grid-color`, `grid` read since; A1's `transition`, `press-scale`, `press-sink` read since into a key's `Motion` in the scene, `SceneText`'s `motion` line, on what is not a key or a key's part warned of, A2's `appear` on `popup`, `preview`, `menu` and `transition` on `popup`, `preview` read since into `SceneBuilder.popupMotion`, elsewhere warned of; A3's `effect` (`theme/Effect`, the scene's `KeyEffect` in `Motion.effect`, `SceneText`'s `effect` line), the elements (`<picture animated>` read since A4: `Picture.animated`, a blur beside it warned of; empty since `<sounds>` is read, 060-theme-sounds-icons: `Theme.soundFiles` as written, a later version's `<sound key>` warned of and its file kept, `Theme.sounds` by `SoundKey`, each file checked by the shared `theme/SoundFile` (Ogg Vorbis, 8/16-bit PCM WAV, MP3 with its frames counted); a style's `icon(name)` names the app's `Icons.ALL` or the theme's own `<icon>`, an `<icon>` neither replacing an app's nor named warned of as not drawn), the widgets (the window round the keys, `Selector.WINDOW_WIDGETS`, is read since T7a: `engine/WindowLooks`, the app's `SceneWindow`; a property one of them does not read warned of, `theme::reader::window_reads`; in a state only `side-button:pressed`'s overlay is read; a side button's shape but circle, rect, bar warned of by T4b's face rules and drawn a circle; the app's panels, `Selector.PANEL_WIDGETS` with `panel_parts` `picker categories` and `voice mic`, read since T7b (a state may follow any part, `picker categories:selected` being `picker:selected categories`; 0.7.0 refuses that spelling, so `theme::writer`, `LookTheme` and the built-in packs write the other; every built-in theme gives the one shown a fill of its own, `PickerCategoryShownTest`): `engine/PanelLooks`, the app's `ScenePanels`, what one does not read warned of, `theme::reader::panel_reads`; the ink handwriting is written in over the letters (the toolbar's 手写) is the `handwriting/pad` style's `ink-color`/`ink-width`, `PanelLooks.pad`, its keyboard gone since 0.6.1; its grid (田字格, `engine/Pads`) drawn nowhere since), `Selector.CANDIDATE_PARTS` (`label` and `comment` read since T6a); the candidates' widgets, `Selector.BAR_WIDGETS` (`candidate` and its `:first`, `candidates-divider`, `bar`, `candidates-panel`), are read since T6a into `engine/BarLook`, data the app's views draw (`candidates/SceneBar`), with a fixed sample bar (`engine/bar_sample.rs`) the app's views are held to; a property or state one of them does not read warned of (`theme::reader::bar_reads`), a gradient or image fill there too; the `@im=` `@field=` `@keyboard=` scenes select since T5, from `Env.typed`, which the app's `KeyboardWindow` tells through the board's `scene_typing` (Kotlin's door: `RustSceneTyping`) (`SceneEnvs.typing`, which tells every keyboard shown, a `BaseKeyboard` watching it while attached; iOS's `SceneView` and HarmonyOS's `KeyboardPage` through the ffi's `scene_typed`, the board crate's `scene_typing`, so a table's name and every 双拼 scheme match there too since 0.7.3), else the `Input`, and `Env.board`; an `@im=` of none of `Selector.IMS` (the kinds, T9 and zhuyin being `pinyin`, and the tables' names) is warned of; a keyboard size ignored is warned of by its cause (a scene, a state, a list with other widgets); a keyboard's `height` `side-padding` `bottom-padding` under no scene are `Theme.keyboardSizes`), writes a theme back as format 4's canonical text (`theme::writer`: the elements in the reader's order, a style's properties in `Values.PROPERTIES`' order, colours `#aarrggbb`, the colour table resolved; read back, the same theme), expands, places rows, cascades the theme, places labels and marks through a `TextMeasurer` the platform gives (since 060-render-p3 T4a a key's text as the theme has it too: `align`, `letter-spacing`, `stroke`, `text-shadow`, `font-han`/`font-latin` (a label in runs of each script's font, `engine/Scripts`), `space-content`, `return-icon-<action>`, `hidden` on `key mark`, `key shortcut` (a character key's shortcut) and `key hint` (the function keys' swipe marks, styled by `key shortcut` like every shortcut mark); `align` and `space-content` read from a key's `label` part, `return-icon-*` from its `icon`, a style setting them on another part warned of; an `icon(name)` one of the app's (`scene/Icons.ALL`, held to the app's `SceneIcons` by a test) or the theme's own `<icon>`, another refused; a space or no-break space in the run before it, or after it where it leads; runs with an outline or shadow drawn every outline and shadow first, then every fill, so no run's outline covers another's fill; a theme's text on the space or Return sized as a class of its own, so a long one does not shrink the function keys'; an aligned text too wide shrunk about its anchor; previews and popups measured as keys are (letter spacing, each script's font); since T4b a key's shape and cap: `shape="path(…)"`, SVG's M L H V C Q Z 0–1 in the cell less its inset, read by `theme/ShapePath` (every point in the box and to six decimals, 256 at most, some sub-path enclosing something; written back absolute by `theme::writer`) and its curves made straight edges no more than 0.5 px off (1024 points at most in all, the whole path coarser where more), so the scene's `Shape.Path` stays MoveTo/LineTo and the hit area the cell; `inner-shadow`, an `Op.InnerShadow` (a ring less the face moved, blurred, clipped to the face); `depth`/`depth-color`, the face that much up and a band of the face moved down under it; the bubble's `shape="bubble"` with its `tail`, `size` 100–160% and `offset`, all in the scene so the app places it as ever; `popup:selected`'s radius and border drawn, its border, inner shadow and shape from a style naming `:selected` only, not the panel's; the band less the face (`Op.Fill.less`); a `path(…)` or `inner-shadow` on a widget no face is drawn of, a `tail` beside a shape that is no bubble warned of, a `size` in % but on the preview alone warned of and dropped), and returns a `Scene` of keys (shape, hit, anchor, up, ops per state). The app draws every keyboard with it, the only drawing since 060-render-p2 S8a: the 26 keys (`TextKeyboard`) drawn by `input/keyboard/canvas/KeyboardCanvasView` from qwerty.xml (`src/commonMain/layouts/`, the engine's tests reading the same file; copied into the app's raw resources at build time; a table's roots `{root:x}` the app fills; corners come from the resolver by the key's name, `{alt:x}` kept only for a theme's old layouts), with a theme that builds no scene drawn in the built-in theme of its lightness, and a layout that does not read drawing nothing (a log, no fall back to the views) and the theme 3.0 look converted to format 4 (`scene/look/`: `ThemeLook`, theme file 3.0's model, `LookDefaults` and `LookTheme`, moved from ime-core in 060-render-p3 T2 so the web converts 3.0 with the same code; `look::theme::theme` makes the format 4 theme itself and `look::theme::xml` is that theme as `theme::writer` writes it; `look::reader` reads 3.0's json (the web's and the app's) through `scene/src/json`, a JSON reader with Xml's limits (size, depth, a string's length), and `look::writer` writes it (the app's theme files); `TextBoardState` and `SceneMarks` turn the keyboard's state into the scene's `Input` and marks). `BaseKeyboard` takes every touch and hands each finger to the scene key the scene's hit areas name; there are no key views. `scene/rules/` holds `KeyTextScale` and `SplitKeyboard` (the app's too; ime-core's copies went in 0.6.3) and `KeyNames` (ime-core's delegates to it); its `KeyMarks` and `key_mark_yield` are the only ones (ime-core's went in 060-keys-unify S6). The theme maker's page draws, checks and converts with the Rust engine (`lib/engine-rs/ffi-web`; specs/testing.md, the engine in the page).

Its `skin/` converts other input methods' skins to a theme 4.0 pack: each format's reader (`sogou.rs`, `sogou_diy.rs` (Sogou's own skin maker: looks only, no keys' places), `baidu.rs`, `baidu_bda.rs` (`.bda`'s protobuf through `proto_wire.rs`), `xunfei.rs`, `xunfei_own.rs` (iFlytek's published template), `floris.rs`,
`trime.rs` (`__include`/`__patch` expanded first by `rime_compose.rs`); `converter.rs` picks one by the file names,
in the folder of them nearest the top, four deep at most, where one surely reads: its `folder`) that gives each of its
versions as a look in theme terms (`look.rs`), and `theme.rs` writes the looks as `theme.xml` and its files :
raster icons by `icons.rs`, a word no one could read on its ground made one that can be (`legible`), letters drawn as pictures as stickers, a dark picture, the skin's boards as layouts by
`layout_writer.rs` (the app's built-in board, its keys moved to the skin's places), and
`min-app="0.6.3"` only where one of those is written, else 0.6.0. It takes off macOS's extras, opens Sogou's sealed container (`sogou_container.rs`) and a ZIP holding one
skin; `unsupported` names, by file name and structure, the formats said to be not supported yet
(手心, Gboard, 仓 and 元书, an APK). What the apps ask of it: specs/themes.md, Skins of other input methods. iOS and HarmonyOS build that without `sealed-skins`: no Sogou key and no
decryption in their binaries (export compliance), so a sealed container is refused as `SogouEncrypted` in its own words.
It touches no disk and decodes no picture: it is handed the files unpacked in memory, and the platform decodes images. Hostile input throughout: every number and length is
held to the bytes there, images to `limits::MAX_IMAGE_PIXELS` before decoding, names never become paths. Trime's
YAML and FlorisBoard's JSON are read by its own small readers (`yaml.rs`: the subset themes use, anchors and merges,
never throws, depth 64; `json.rs`: none for what is no JSON), no library.

It builds every scene the app draws: the keyboards, key cells, popups, the swipe-fates page and the layout thumbnails
(`RustScenes`, through the engine's binding), and the web makers', as wasm.

### The iPhone's files

| Path | What |
|---|---|
| `ios/Keyboard/KeyboardViewController.swift` | the extension: a key is one call to the shared typist, its reply applied to the field; no typing logic |
| `ios/Keyboard/Typing.swift` | the engine of this process, made as the keyboard shows and closed as it hides, which frees the learning store for the app |
| `ios/Keyboard/CandidateBar.swift`, `ios/Keyboard/Panels/ExpandedCandidates.swift` | the bar's candidates and the whole list |
| `ios/Keyboard/Scene/` | the Rust scene's bytes read and drawn, its touches, the themes' files |
| `ios/Keyboard/Panels/` | clipboard, emoji, quick phrases, text editing, the toolbar and its menu |
| `ios/Keyboard/KeyboardGestures.swift`, `FieldGestures.swift` | the commands and swipes, and what they do through a document proxy |
| `ios/Keyboard/KeySettings.swift` | the keys' settings, read as a field starts |
| `ios/Keyboard/WordsCopy.swift`, `ios/Shared/FullAccess.swift` | typing without 允许完全访问, and what it says |
| `ios/Shared/` | what the app and the keyboard share in the App Group: `Shared` (its places), `KeyboardSettings` (by the shared schema's keys), `SettingsMigration`, `KeyboardGate`, themes, the clock tests replace (`KeyClock`) |
| `ios/App/` | the app: the first page's steps (`SetupSteps`), the pack's import (`PackImport`), files opened from other apps (`OpenedFiles`), `Settings/` (Android's pages, one view each), `Backup/`, `Guide/`, themes (`ThemesView`) |
| `ios/HarnessTests/`, `ios/UnitTests/`, `ios/Tests/`, `ios/UITests/` | [testing.md](testing.md) |
| `ios/tools/` | build, simulator tests, replay, release |

- A keyboard may not use the microphone nor open its app: there is no voice, and what must be set in the app is said, with where.
- Memory: `MemoryWatch` is told what is left after each key and asked between words. Short of it, it has the engine closed and
  opened again, then runs HIGH as MEDIUM, each once a process and never back. Anything kept for the process's life counts
  against the limit (`Shared.footprint`, what the system ends a process by). How it is measured, and how an end for memory
  is told from a crash: [testing.md](testing.md#the-iphone-keyboards-memory).
- A name kept before the shared schema is moved once by `SettingsMigration`, run by the app and the keyboard, whichever starts first.

### Decided for three platforms

| Decided | Why |
|---|---|
| The drawing engine is Rust, not Kotlin Multiplatform | HarmonyOS has no official Kotlin target, and a Kotlin runtime would not fit an iPhone keyboard's memory |
| Each platform has its own painter over the same `Scene` | a full keyboard's bitmap is 4–5 MB, twice with two buffers, and text and emoji are the platform's to draw anyway |
| Settings are defined in Rust and stored by each platform | one store for all would move Android's keys and every listener; what travels between them is the backup |
| The system's font where a theme names none, a theme's own registered on all three | the same rules place it; the shapes of the letters differ |
| iPhone and HarmonyOS call the engine on the main thread | a key is 1–2 ms on a Mac; the order kept is right either way, so a thread can come later |
| iPhone has no handwriting | its models do not fit the keyboard's memory |

## Where logic goes

Decision logic every platform needs goes in `lib/engine-rs` (the keyboard's in `board`, typing in `core` and `host`,
voice's in `voice`), once for Android, iOS and HarmonyOS; Android reaches it through `lib/engine-binding`. `app` reads
Android state and preferences, passes plain values in, and applies what is returned. The pattern to copy is `board`'s
`pending_input.rs`, `layout_switch.rs`, `sticky_numbers.rs`, `backspace_swipe.rs`: pure functions, preferences as
arguments. `lib/ime-core` takes the values that pass (`PendingInputPolicy.Resolution`) and what only Android or the
JVM decides (`PasswordField`): a pure class, no `AppPrefs`, no `Context`. Measured and deliberately not done: an
interface over the service, injecting `AppPrefs` everywhere, a DI framework.

`ime-core` is checked against Android's API 29 surface by animal-sniffer (it runs on the phone),
and held to a Kover floor: 77% line coverage overall.

### Screen class: phone, phone turned, large

One rule on every platform decides how wide screens are laid out: `screen_class(width_dp, height_dp, caps)` (Rust
`scene::rules::screen_shape`, Kotlin `ScreenShape.screenClass` in keyboard-scene, held by
`scene/tests/wide_side.rs`). Large is a short side of 600 dp or more *and* a platform that can split or
draw a side area (`caps`): Android and HarmonyOS pass both; iOS runs on an iPhone alone (an iPad in compatibility mode) and asks for no class. It goes by size,
never by fold state (a window's size is known everywhere, a fold's is not). The rows' large heights go by the short side
alone (`large_short_side`), caps or not. A split docked to a side puts the `wide_side` area beside a
narrow keyboard on any screen, a phone turned too, where there is room, else the dock stays as it is (`SplitKeyboard.wide`: the `wide-pad` or `wide-columns` board, ordinary keys); Android places it in
`InputView` through `WideSidePlacing` (`decide`, `place`; a `WideSideKeyboard`), HarmonyOS gets the same answers through ffi-ohos
(the board crate's `shell_style::split_place`: `SplitKeyboard.docks` and `placement` for the window shown, the keys' box, the side area's and
the swap button's; `split_dock_offered` for the settings; `KeyboardStyle.placeSplit` pads `KeyboardPage`'s keys to the
box and draws the area as a second canvas with its own fingers, the letters alone built split by the scene as Android's
`TextKeyboard`). What a size change keeps and ends is `board::resized`; its `Kept` is the one both use, Android's service through engine-binding's
`RustResizeKept` (`RustResizedTest` holds it to the steps the Kotlin had) and HarmonyOS through `resized_door` (a field there is its app, ability, pattern, Return's kind,
capitalize mode and placeholder: IME Kit gives no field id nor name). 分体时其他面板's offer is `keyboard_style::split_dock_offered` on both too, and a board's own style (每个键盘单独设置) `board_styles`: `KeyboardActs.styleBoard` names the
letter keyboard, `KeyboardStyle.splitsFor` asks.

The iPhone asks the same `shell_style` through ffi-ios's `style_door`, what shows named by `split_showing`.
`ios/Keyboard/SplitKeyboard.swift` holds the keys' `SceneView`: `arrange` gives it its frame before each of its builds,
so a board docked at a side is built at its own width, as Android's and HarmonyOS's; the letters in place get the env's
`split`. The side area is a second `SceneView` (`wide-pad`, `wide-columns`), there only while shown, its keys acted on by
the first's, which passes on what it is told itself (`themeChanged`, `letGo`, `leaves`, `memoryShort`). `CandidateBar.beside` puts the bar over the keys, for 单手 and a dock alike. There is no floating: a
backup's shows what is under it (`shell_style::docked`) and stays stored.

`SceneView` and HarmonyOS's `KeyboardActs` keep the last four scenes built, as Android's `SceneBoard` (`KeptScenes` on both): typing goes
back and forth between two or three. One is known by its theme, its layout, its measurer (on the iPhone the theme holds the sizes) and its
env's text, its maps written in one order: whatever else the keys come to be drawn of goes into the env. The time in a key's corner is
in the env's marks; as it turns only those keys are changed (`turnCorners`), on HarmonyOS in place, so the kept ones go then. Memory
running short drops them, the password's number row's too; HarmonyOS lets them go with their theme or layout as well. On the iPhone `SceneView.atOnce` builds once for several settings (a field's start, another input method, an
engine's reply): in it the scene is still the last one. On HarmonyOS a press draws its own key alone (`KeyNode.drawnIn`, as far as
any of its faces reaches), all of them where the theme moves it, its press ends other keys' fades or it is no longer in the scene. Short of memory, HarmonyOS's keyboard lets go of its engine too
while no field is typed into (`Typing.restEngine`): the next field opens another. A theme's still picture is kept at the last three
sizes asked for (the keys', the bar's, the side area's), the decoded original 3 s (`ThemeFiles.restOriginal`).

## Processes and threads

One process. Inside it:

- **Main thread**: the service, views, settings UI.
- **The host thread** (`fcitx-main`, still called the fcitx thread): `HostDispatcher`, one
  scheduled executor, is both the coroutine dispatcher every `HostApi` call (`suspend`) runs on
  and the `HostClock` whose timers (the input method name overlay among them) run strictly
  in order with the calls around them. The Rust host and the engine's sessions live on it alone, so
  nothing in them locks. `KotlinHost.stop` runs a last job (flush the config writer, close the
  engine) and drops timers not yet due.
- **`host-config`** (`ConfigWriter`): writes each changed config file in the background, merged
  per file, atomically; flushed at stop and before `save()` returns.
- **`host-quickphrase`**: reads the quick phrase tables (and the user's `mine.mb`/`mine.used`, `QuickPhraseBook.load`) once at start, beside the engine's load; a
  lookup before they are read waits. charselect's search index is built on a thread of its own
  after the first Unicode trigger.
- **IO / Default dispatchers**: file work (imports, backups, the clipboard database), and the
  engine's own background saves.
- **`engine-phrases`** (`EngineBridge`): one thread saving the custom phrases file and the common
  words file (`WordsFile`, a replacement deleted from the keyboard), one save at a time, in order.
  One not saved is said once a process (`user_lists_unkept`, `EngineNotices.failedOnce`), in its own words:
  not `learning_unkept` (below), whose once would be spent on it and which says something else failed.
- **`engine-bg`** (`Background::writes`, `lib/engine-rs/ffi`): one thread for the compactions of the user logs (`RecordStore`,
  at most every few thousand records) and the backups' writes. The host thread, which learns, reads the
  counts; this thread writes and syncs them to a new file, which the next append on the host
  thread (what typing learns: on `engine-learn`) puts in place. Closing the engine (`EngineBridge.close`, through `EngineSlot`) waits on the host thread up
  to 5 s for this engine's own compactions and backups, counted apart from the process's `BackgroundWork`; if they
  outlast that, the next engine is made only after they end (up to 30 s more); past that the one given up on
  changes the record no more (rust-engine.md, `Claim`).
  A stop called on the main thread (the last client's `HostDaemon.disconnect`, from `onDestroy`/`onCleared`) waits
  for the host thread, so there the close does not wait: the next engine's make waits those 5 s instead, on the host
  thread. `HostDaemon.stopFcitx`, before files are replaced, waits for an engine closed so (`EngineSlot.awaitClosed`).
- **The engine's own threads** (rust-engine.md#the-boundary): the engine is called on the
  host thread alone (another thread's call is refused). Beside `engine-bg`: `engine-warm` (the tables' index
  warm-ups), `engine-open` (pinyin's data read at the start) and `engine-model` (the small sentence model, read from the
  start where the settings run it). The rest of the warm-up (the engine made, the word
  index, the sentence models, 笔画's order and word buckets, English's keys) runs on the host thread between keys through the
  binding's `warmUp` door, a piece at a time, as does a commit's reading ahead, 2 ms at a time; both queued behind
  the keys (`EngineBridge.between`). Its library is loaded on `engine-preload` as the application starts, while the host starts.
  An engine that panicked opening is remade by a host restart from `engine-remake` (at most twice a process), as the restart waits for the host thread.
- **Voice** (with the voice pack): the microphone reader on an IO thread (`DeviceVoiceModels`' capture, each block
  pushed with its timestamp), `youmo-voice`'s `VoiceRun` pushed on `voice-run` (`VoiceListener`'s one thread, its
  tasks in order): silero (both voice packs' model, the APK's v6.3), the streaming recognizer and the polish tagger
  run there as the run's ops ask; Fun-ASR-Nano on `FunEngine.thread`, its answer pushed back; the UI's ops to the
  main thread.
- **`handwriting`** (`HandwritingRecognition`): the handwriting recognizers, one read at a time; a
  read made stale by a newer stroke is skipped. Its reading goes to the engine as a host job: a key
  (`Keyboard.INK`) carrying it (`EngineBridge.ink`, `KeyEvent.payload`), in order with the keys and
  taps around it; a glide goes so too (`Keyboard.GLIDE`).

Access to the host from outside the service goes through `HostDaemon` → `HostConnection`
(`runOnReady`, `runIfReady`; `cached` for what the host keeps, `HostCached`: volatile fields the host thread writes,
read on the caller's thread with nothing dispatched; `runImmediately` blocks, for the save as the phone shuts down
only, and `KeyboardHarness` refuses it). Never
`runBlocking` on the main thread to wait for the host. `HostDaemon` starts `KotlinHost` with the
first client and stops it after the last.

## A key, from the finger to the editor

1. A `SceneKey` (a key of the scene a `KeyboardCanvasView` draws for a `BaseKeyboard`: `TextKeyboard`,
   `T9Keyboard`, `NumberKeyboard`…) recognizes the gesture (`RustKeyGesture`, over `board`'s
   `key_gesture.rs` and `hold.rs`, decides tap, swipe, long press, repeat) and emits a `KeyAction` from its `KeyDef`
   (`SceneKeyDef`, made from the layout's node).
2. `CommonKeyActionListener` turns it into a call on the service: most become
   `service.postFcitxJob { sendKey(...) }`, onto the host thread, in order; a job that throws is logged and
   dropped (the host's scope has no handler: a door with no engine behind it would end the process).
3. `KotlinHost.sendKey` calls the Rust host's `send_key` (`RustHostDoor`, specs/host.md) on the active input context, within the kernel's `CorePin` as every entry that may decode is (`RustHostDoor.enterPinned`: a pick, the cursor, a page, a candidate's action, 清除's retyping), which runs the key
   through `key_pipeline.rs`, fcitx's phases in order: an active temp mode (quick phrase, Unicode) takes
   every key; else the engine (`key_router.rs`) maps it to an engine event for the input method's session; then the modules' hooks (fullwidth, Ctrl+. for punctuation,
   Ctrl+Shift+F for 简繁); a key nobody accepted goes back to the app. See [host.md](host.md).
4. The engine (`lib/engine-rs/core`'s `runtime`, in the same call) applies an
   `Action` to the input method's session (`PinyinSession`, `TableSession`, `EnglishSession`, …)
   and gets a `Snapshot` back: text to commit, the preedit, the page of candidates, hints.
5. `key_router.rs` shows the snapshot as the context's panel; commits go through the commit filters
   (punctuation, 简繁) and the panel through the output filters (简繁 converts every candidate).
   The call returns what it told, in order (`HostOut.told`: commits and keys handed back, the panel once at the end
   of the key); `KotlinHost` puts the events as they are (`Candidates`,
   `Commit`, `ClientPreedit`, `InputPanel` …) on `eventFlow`, which keeps every event however slow
   its collector.
6. On the main thread, `FcitxInputMethodService` applies commits and the composing text through
   `EditingSession` (Rust, `lib/engine-rs/board`, through `RustEditing`), which keeps its own idea of cursor and selection ahead of the
   editor's lagging reports (`CursorTracker`); `InputView` broadcasts panel events to the bar
   (`KawaiiBarComponent`), the candidate views and the preedit.

The engine also reads the editor: on a field focused or the cursor moved, the service reads the
text before the cursor (`ContextReads`, gated by the board crate's `policy.rs`: nothing from a password or a field
that asks not to be learned from) and sends it as `Action.Context`, so the language model and the
sentence models score what follows it. What stands in the field is all the context there is: a message
sent is none for the next. `FieldWritten` counts what was written in each field, never its text, so one read
empty that held some is told as `Action.Context.cleared` (`FieldPolicy.told`; the typist's `field` for the other
two platforms): nothing is learned as following what was sent. Only an iPhone app that shows none of its text has
the engine go on after what it wrote there (`unseen_field`, cleared too), as whether that was sent cannot be known.

Where the preedit shows is the input method's (`KeyRouter.composesText`, set as the
input context's `preedit_enabled` on activation and again at each event the engine sends; turned off as
quick phrase or Unicode starts, so their code shows above the candidates in English too): English's
word is the text itself and goes into the app's text as composing
text, where the field takes it (`CapabilityFlag.Preedit`), kept there as the keyboard goes. A code
(pinyin, the nine keys', a table's), and what is written over the keys (the toolbar's 手写, in the code row as the input method it is written over has it), are not text, and are shown in the keyboard's own row above the
candidates (`PreeditComponent`, `KawaiiBarComponent.preeditHeight`: 18 dp, 32 where the input method has the syllable strip; there whether or not a code is
typed so the keyboard keeps its height; the floating window's `PreeditUi`), as 搜狗 shows its own,
covering nothing of the app: in the app,
a tap on another field or app had the app finish it as text before the input method heard of it
(`InputMethodManager`), leaving `ni` in the field, and an app that made its activity anew on a
turn saved it with the field's text. Dropped with the engine's input as the keyboard goes, a code
never reaches the app's text, so nothing has to be taken out of it afterwards. The row scrolls to
keep the cursor in sight, and a tap on it puts the cursor there (`HostApi.moveCursor`, the
engine's `EngineEvent.CURSOR` with the place in the preedit), for a key missed in the middle of a
long code to be typed or deleted there; arrows and the swipe on space move it too (`Action.Step`).
Within the code the tap also lists the syllable it falls in alone (`HostApi.tapCode`, `EngineEvent.TAP`; [engine.md](engine.md)),
in the field too with 编码行 输入框里 ([keyboard.md](keyboard.md#the-code-row)).
编码行 输入框里 (实验性) is the user's choice to have the code in the field anyway, as the app's
composing text, under the rule that nothing the keyboard cannot prove it wrote is deleted (`EditingSession.Kind.CODE`,
`FieldCode`, `CodeInField`; [keyboard.md](keyboard.md#the-code-row) and [pitfalls.md](pitfalls.md#composing-text-in-the-app-outlives-the-keyboard)).

## The engine host

`InputMethodCatalog` (`engine/`) lists the input methods by name (`PINYIN`, `SHUANGPIN`,
`TABLES`, `ENGLISH` = `keyboard-us`; `HANDWRITING_RETIRED`, 0.6.0's handwriting, is no longer listed and turns
into the toolbar's 手写 (`HandwritingRetire`): writing on the keys is an `InkOver` with its own `HandwritingSession`
(learned under `Kinds.HANDWRITING`) over another input method's keys, not an input method; the nine, 18 and 14 keys are keyboards of
pinyin and 双拼, not input methods: their sessions `T9`, `PINYIN_KEYS18`, `PINYIN_KEYS`, `PINYIN_KEYS_OWN` (a theme's own groups),
`SHUANGPIN_KEYS18`, `SHUANGPIN_KEYS14`, `SHUANGPIN_KEYS_OWN`, `SHUANGPIN_NINE` live inside `KeyboardPair`, as a table's `#keys18`, `#keys14`, `#keys9`, `#keysOwn` do), what the host lists of each, the keys each types
with and the data files' names: fixed, read by `host/` and `input/`, which never name the engine.
The core's `Engines` (`lib/engine-rs/core`'s `runtime`, which the app calls through `EngineDoors`: [rust-engine.md](rust-engine.md)) makes each
session at first use, and is the one door to the learning record, the user's words and the field typed in. Its `EngineAssets` reads the data
through `AppData` (the text pack's files; a few small ones are the APK's assets, data-and-build.md#resource-packs): `engine/pinyin.data`, `engine/table/<name>.data`, `engine/english.data`,
`engine/stroke.data`, `engine/emoji.data`, `engine/chaizi.data` and the two `.safetensors` models. They are stored uncompressed and
memory-mapped in place (`EngineBridge.asset`, `AppData.map`), so the language model (about
156 MB of `pinyin.data`) costs no heap. The core's `TableRegistry` loads tables on demand; its `user` module
owns the user's words (learned, added, blocked, imported dictionaries, custom phrases) shared
across every input method.

Settings for the engine live in fcitx's file, `conf/androidengine.conf` under the host's config directory (`files/host-config`, below), in fcitx's INI
(`EngineOptions`, the option table of the former `androidengine` addon, keyed as libime's pinyin
config was so old settings carry over; 0.4 moved them). `HostCore.configure`
gives the router the page size and English suggestions and the engines the rest as typed values
(`EngineOptions.toSettings`, an `EngineSettings`; the app adds the nine keys' letters, its own preference). The settings UI edits it through `HostApi.imOptions`/`setImOptions`
(see [app.md](app.md#settings)).

## Where data lives on the phone

| What | Where | Written by |
|---|---|---|
| Engine data (read-only) | the resource packs, `files/packs/` in device-protected storage (`PackStore`: generation directories and a `current` pointer per pack), memory-mapped; a few small files in APK assets | the user's import (`youmo-pack`'s `Shelf`, through `RustPackShelf`); made by the build (`AssetPacksPlugin` from `EngineDataPlugin`, `VoiceDataPlugin`, `HandwritingDataPlugin`) |
| fcitx's built-in data (the zh_CN punctuation table, quick phrase's emoji and LaTeX tables, `charselectdata`) | APK assets under `pkgdata/`, read from assets (`charselectdata` whole into the heap the first time Unicode input is opened, the tables parsed; `KotlinHost.BUILT_IN`; sources and SHA-256 in `app/src/main/host-assets.md`) | repository |
| What the engine learned | `files/engine/` (`EngineBridge.userDir`): pinyin's user log, each table's and English's, the word lists (added, blocked) | engine: append-only logs (`RecordStore`), lists written whole |
| fcitx config | `files/host-config/` (`ConfigHome.DIR`, `HostConfigDir`): the profile, `conf/*.conf` incl. the input methods' options. Up to 0.4 it was `config/` on the external files dir (or `files/config` at a start without one); the first start that can moves that in once (`ConfigHome.settle`: copied, read back, renamed in, then the old deleted), so a cleaner emptying `Android/data` or a start without the external storage no longer resets 通用输入 | the host (`ConfigWriter`) |
| fcitx data | `files/host-data/` (`ConfigHome.DATA`, `HostConfigDir.inUse`): `pinyin/customphrase`, `pinyin/commonwords.txt` (常用词: `CommonWordsManager`, the settings page and the keyboard each laying its change over the file as it is then), `pinyin/rarechars.txt` (生僻字屏蔽: `RareCharsManager`, the page and a user word's 「放行」 each laying its change over the file as it is then; none is off; a later version's is read as off and never written; one that cannot be read is never written over), `voice/writing.txt` (语音写法's own rules: `VoiceWritingManager`, the settings page alone writing it; a later version's is read as none and never written), `pinyin/dictionaries/` (imported dictionaries, as text, and `merged.ymd` compiled from those on; not in a backup), `data/quickphrase.d`, `punctuation/punc.mb.*` (no page writes it since 0.6.1: an edited one is deleted once at 0.6.1's first start, `HostConfigDir.resetPunctuationOnce` marking `punctuation_reset_061` in the place's `made` callback, which `ConfigHome` runs before any reader sees the place; and after every restore, `PunctuationMaps.dropEdited`; tests still save one). Up to 0.4 `data/` on the external files dir; moved in as the config is, by the host's start or whichever editor asks first | the host, the app's managers |
| themes | `files/host-theme/` (`ConfigHome.THEME`): the custom themes. Up to 0.4 `theme/` on the external files dir; moved in as the config is, by the theme list at the app's start | `ThemeFilesManager` |
| App preferences | `shared_prefs` (`AppPrefs`, `ThemePrefs`) | app |
| Clipboard | Room database in `databases/` (`ClipboardManager`) | app |

In direct-boot mode (before the first unlock) there is no `userDir`: the engine keeps what it
learns in memory, and the app restarts into normal mode on unlock. Whatever the cause of learning in
memory (that, `files/engine` not made, `learn.log` not opened, a write of it refused), the first thing
learned that does not reach the disk tells `Engines.unkept`, and the user is told once a process
(`learning_unkept` as a failure, `EngineNotices.failedOnce`; in direct-boot mode, as meant till the restart,
`learning_unkept_locked` as news, `EngineNotices.toldOnce`):
0.5.2's fresh installs learned in memory alone for days, unseen, and lost it all with the process. A backup (`UserDataManager`)
is one zip of `shared_prefs`, the clipboard database (without entries an app marked sensitive), the
config, fcitx's data and the themes (as `external/config`, `external/data`, `external/theme` in the zip, where they always were), the rest of the external files dir and `files/engine/`: everything above but the read-only data.
