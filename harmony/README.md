# 幽默输入法 for HarmonyOS

An ArkTS project: the app (`EntryAbility`: the text pack's import, the settings, how to turn the keyboard on) and the input method
(`InputMethodExtensionAbility` `YoumoIme`, one soft keyboard panel: docked `FLG_FIXED`, or `FLG_FLOATING` while the keyboard floats, `ime/KeyboardStyle.ets`). Typing goes to the Rust engine through
`libyoumo_ohos.so` (`lib/engine-rs/ffi-ohos`, N-API by napi-ohos): one call a key, a reply with what to delete,
commit and show.

What it does: Android's keyboard on the same engine; what differs is in `docs/platforms.md` (the system's limits). Email, URL, number, phone, date and one-time-code fields type keys as they are (`,` `.`), as password
fields do: email and URL fields get their keyboards and the bar's address suffixes (TB-314, TB-326), number, phone
and date fields the number pad. 🌐 goes round the input methods the app's 输入法 page lists: 拼音 (26, 18 or 14 keys, 九键, 注音九键 or 注音全键盘), 双拼 (26, 18 or 14 keys, 九键; 乱序17 its own), 五笔, 五笔拼音, 仓颉, 自然码, 二笔, 笔画 and English (26 keys or 九键). Brackets and quotes close themselves (a setting). 手写, a button of the bar, has one write on the letters, as on Android. 语音输入 (the bar's 🎤): tap to talk, or hold the space
(let go to type, slide up to cancel), the voice pack's models on the phone. The pack is imported on the home page, streamed
from the picked file onto youmo-pack's shelf in the data group (`voice/`, a generation per import, the old one swept at the
app's next start or once the keyboard let go of it); the microphone is granted in the app (the home page's voice row, 设置 →
语音输入). 设置 → 语音输入 and 语音写法 are Android's pages; the writing's file is `host/voice/writing.txt`, in backups.
Fun-ASR's calibration is kept in the data group (`voice-calibration.txt`).

## Layout

| Path | What |
|---|---|
| `AppScope/app.json5` | bundle `io.github.sraw.youmo`, version |
| `build-profile.json5` | one product, HarmonyOS, API 20 (6.0.0) and up, target API 24; no signing config (never put one here: see "Signing") |
| `hvigorfile.ts` | signs with `~/.ohos/config/youmo-signing.json` (or `YOUMO_OHOS_SIGNING`) if it is there, through hvigor's `overrides.signingConfig`; refuses any HAP whose `entry/libs` holds the replay test library (`tools/replay.sh`'s) unless `YOUMO_OHOS_FEATURES` names replay, a release always |
| `entry/src/main/module.json5` | the app's ability and the `inputMethod` extension with its subtype (`profile/input_method_config.json`) |
| `entry/src/main/ets/ime/YoumoIme.ets` | the extension: the panel, `inputStart`/`inputStop` |
| `entry/src/main/ets/ime/Typing.ets` | keys to the engine, its reply written into the field (`InputClient`) as youmo-board's editing session (`Editing`) says |
| `entry/src/main/ets/ime/FieldVoice.ets` | a voice talk in the field: its preview, its text, whether the field is still the talk's, and 改错后问要不要记住; `Typing.voice`, over Typing's doors |
| `entry/src/main/ets/ime/KeyboardPage.ets`, `ime/SmallBoard.ets` | the keyboard: the bar, and the Rust engine's scene on a canvas (taps hit-test its keys); a board beside the keys (the expanded candidates' side keys and filter bar, the wide side area) is a `SmallBoard`: its canvas, scene, painter and fingers |
| `entry/src/main/ets/ime/Speech.ets` | the drawn keys for the screen reader: a transparent node a key over the canvas, there only while touches explore (`TouchGuide`), its words from youmo-board's `a11y_tree` (`keysSaid`); a double tap held reaches the canvas as a finger |
| `entry/src/main/ets/ime/scene/` | the scene's bytes read (`SceneBytes`, as engine-binding's) and drawn (`ScenePainter`, as web/theme-maker's `CanvasPainter`) |
| `entry/src/main/resources/rawfile/scene/` | the built-in themes (all but monet), layouts (`tools/build-hap.sh` names them) and app icons, copied by `tools/build-hap.sh`, not committed |
| `entry/src/main/ets/pages/Index.ets`, `common/PackImports.ets`, `common/OneImport.ets` | the app's home page: how to turn the input method on, the text pack in use (the app's own, or a newer one imported, which can be deleted), the voice pack's import |
| `textpack/` | the module (HSP) that carries the text pack, installed with the app: `rawfile/text.youmopack`, stored, not committed, put there by `tools/build-hap.sh` (`TEXT_PACK`). Both processes map it where it lies in the .hsp: one copy on the phone. A release without it does not build |
| `entry/src/main/ets/common/Packs.ets`, `SystemPacks.ets` | which text pack is used: `textpack`'s, or `text.youmopack` in the data group, beside the learning (`engine/`), where one imported is newer; one no newer is deleted by the keyboard once its engine has opened on the app's own; the keyboard compares the file at each field (`PackWatch`) and shows its gate where there is none, or one that fails its checks; a good one that does not open leaves the letters typing and is tried at the next field (`ime/PackSession.ets`, which also reads the settings again before an engine opens, and opens it again once a busy learning directory is free). Before the first unlock the group's directory does not read: letters type as they are, and the pack is looked for again at each field and key |
| `entry/src/main/ets/pages/Settings.ets`, `About.ets`, `Licenses.ets` | the settings, under Android's names and defaults (the keyboard reads them at the next field), 关于, and 开源软件许可 with each licence's text (`rawfile/licenses.json`, which `tools/build-hap.sh` has `app/licenses/licenses.py` write; not committed) |
| `entry/src/main/ets/pages/Developer.ets`, `Logs.ets`, `common/Journal.ets`, `common/FieldInfo.ets` | 开发者: the log both processes keep (`ffi-ohos/src/journal.rs`: event names and numbers, no text), its export, 编辑器信息检查器, the engine's panics |
| `entry/src/main/ets/pages/CustomPhrases.ets`, `common/Phrases.ets` | 自定义短语: the user's phrase file (read and written by the engine's `customPhrases`/`formatPhrases`, a file picked laid over it by its `importCustomPhrases`) in `host/pinyin/customphrase`, where a backup finds it; the keyboard hands it to its engine (`setAdditions`) at the next field |
| `entry/src/main/ets/pages/QuickPhrases.ets`, `common/QuickPhrases.ets` | 快速输入: Android's `data/quickphrase.d/*.mb` and use order, kept by the engine's `QuickPhrases`; the keyboard and the app both write them, each under the directory's `.lock`, and the keyboard reads them anew when quick input opens |
| `entry/src/main/ets/ime/ClipboardPanel.ets`, `pages/Clipboard.ets` | 剪贴板: the keyboard's panel and the settings page over the engine's `Clips` (`clips.json` in the data group, under its `.lock`). Without `READ_PASTEBOARD` granted the pasteboard is read only at a tap on the system's `PasteButton`, which nothing may cover; `common/ClipTake.ets` says what of it is text (a picture's or a file's address is none) and whether it is typed and kept |
| `ime/ClipWatch.ets`, `common/ClipRead.ets`, `common/PasteboardGrant.ets` | 剪贴板记录 with `READ_PASTEBOARD` (restricted: AGC's profile carries its ACL; a release declares it, a debug build only with `PASTEBOARD=1` to `tools/build-hap.sh`, as a HAP declaring it under a profile without it does not install, 9568289): the app asks for the user's grant (设置 → 剪贴板, its switch), the keyboard only checks it. While the panel is shown, and 记录剪贴板历史 is on, the keyboard reads a new copy (`getChangeCount`) as it shows and at each `on('update')`, keeps it in 最近 and hints at it on the bar for 30 s (the board crate's `IdleBar`, `clip_door.rs`); hidden, it reads nothing. One read in a password field is taken for a password: dots, not kept |
| `entry/src/main/ets/pages/CommonWords.ets`, `common/CommonWords.ets` | 常用词, as the phrases: `host/pinyin/commonwords.txt`, read, checked and written by the engine's `commonWords`/`checkCommonWord`/`formatCommonWords`; a word's pinyin from an engine of the app's own without learning (`common/AppEngine.ets`) |
| `entry/src/main/ets/pages/RareChars.ets`, `common/RareChars.ets` | 生僻字屏蔽: `host/pinyin/rarechars.txt`, beside the common words; the groups, cells, search, steps and undo are the engine's `RareChars` (`openRareChars`, off the main thread), saved as the page is left over the file as it is then; cells the fonts lack are found by laying them out (`undrawnOf`) |
| `entry/src/main/ets/pages/Layouts.ets`, `common/Layouts.ets` | 布局: the user's layouts, each `layouts/<id>.xml` in the data directory, checked by the engine (`LayoutPage.open`, off the main thread) and read by `readLayout`; which input method or panel uses one is in the app's settings under Android's keys, and `layouts_gen` has the keyboard read the files again (`ChosenLayouts`: one that does not read for now stays as last read, one gone or refused leaves the app's board). `ime/scene/LayoutPreview.ets` draws the previews. Which input method a layout fits, by 双拼's scheme too, the keyboard it is typed as and the one it goes back to come with it from the engine (`UserLayout.uses`). `SLOTS` are what a layout is chosen for, the 码表 sharing `table`; the page offers those alone (ffi-ohos's `boards::SLOTS`, held to it by a test). An input method's 键盘 (what it offers, the one set, what a choice stores), 每个键盘单独设置's list and which layouts split are asked of the engine too (`LayoutPage`, `common/KeyboardChoices.ets`) |
| `entry/src/main/ets/pages/Themes.ets`, `common/ThemeImports.ets`, `common/ThemeCodec.ets`, `common/ThemeCards.ets` | 主题: packs and other input methods' skins imported, exported, chosen and deleted by youmo-themes (shared with iOS) in a task, one change at a time with a restore's (`common/Turns.ets`); pictures, fonts and icons are checked with the system's codecs (`ThemeCodec`) before anything is stored. An imported theme is `themes/<id>/` in the data directory, Android's built-in packs `builtin-themes/<id>/`, a setting `user:<id>` or the built-in's id as the backup has it. The keyboard draws the theme `themeShown` picks and guards it with `ThemeGuard` (`common/DrawnTheme.ets`): two ends in a row while drawing a pack, upright or turned, stop it until the app has told the user |
| `entry/src/main/ets/common/DrawnTheme.ets` | the theme a setting means, for the keyboard and the previews, and the guard: the keyboard notes the imported theme it is about to draw (`theme-drawing`) and takes the note away after the first frame; one still there at its next start is a crash, the built-in theme is used and the app's home page says so (`theme-crashed`) |
| `entry/src/main/ets/ime/CandidateBar.ets`, `ime/ExpandedGrid.ets`, `ime/SymbolBoard.ets` | the bar's candidates with ⌄ and 联想's ×, the expanded page, the symbol panel. Which candidates show, where, how they and the keyboard's height look is youmo-board's and the theme's (`ffi-ohos/src/bar.rs`, replayed by the `bar` door); ArkTS measures the words and draws |
| `entry/src/main/ets/ime/PanelRoom.ets`, `ime/OverApp.ets`, `ime/CodeRow.ets` | the panel is taller than the keyboard (`adjustPanelRect` with an avoid line): the app shows through above it, where the code's strip and the one notice are, the only places there that take touches (`updateRegion`). The notice is always there, above the strip's code, never over the bar or the keys; a label alone on the strip (「拼」, the pack's status) makes way for it (`bar.rs`'s `notice_room`, `label_top`). The band is as tall whatever is shown, so the app's room never changes with it. Where the code's letters are (the letter a finger is on, a syllable's mark, what fits of a long line) is `CodeRow`'s alone, whether they are drawn as one text or in pieces of colour. Under the keys is the system's own row, over the keyboard's ground |
| `entry/src/main/ets/ime/EmojiPanel.ets`, `ime/EmojiData.ets` | the emoji and emoticon panels and the emoji search, over Android's layouts for them; groups, search, query and tones are youmo-board's (`ffi-ohos/src/picker.rs`) |
| `entry/src/main/ets/ime/Toolbar.ets`, `common/BarButtons.ets`, `pages/ToolbarButtons.ets` | the idle bar's buttons and ⋯, and the page that chooses and orders them; the slots are youmo-board's (`ffi-ohos/src/toolbar.rs`), given the buttons that work here (`BAR_WORKS`) |
| `entry/src/main/ets/pages/Backup.ets`, `common/Restores.ets`, `common/BackupSettings.ets`, `common/BackupTexts.ets`, `common/BackupTasks.ets` | 备份与恢复, over youmo-backup (`ffi-ohos/src/backups.rs`) in taskpool tasks: the settings come out of and go back into the preferences by the schema's names (`carriedSettings`); staged themes are checked with the system's codecs first. What was committed is gone on with at the app's next start; the base's dictionaries a backup brings (without `merged.ymd`) are compiled once in place, at the app's next start where it was ended before (not a third time where that ended it, `Dictionaries::owed`); the keyboard's process puts the files in place (`common/RestoreFiles.ets`) but leaves the settings, the app's to write |
| `entry/src/main/ets/common/StoreCalls.ets` | the app asking the keyboard to close its engine (a common event of this bundle's alone), so that it can copy the learning or hold its lock (`LearningHold`) while a restore's files are put in place; the keyboard, mid-word, waits to be asked again |
| `entry/src/main/ets/ime/Ink.ets` | handwriting on the keys: the pause's timer, the keys held for a reading and the ink's fading; the pad and the recognizer, on a thread of its own, are Rust's (`Handwriting`), and `ffi-ohos/src/touch.rs` says which touches are ink |
| `entry/src/main/ets/pages/WordList.ets`, `common/Words.ets` | 手动添加的词 / 自动学到的词 / 屏蔽的词: the learning is the keyboard's alone, so the page queues adds, blocks and deletes (`words_ops`) and asks for the lists (`words_asked`); the keyboard does them at the next field and writes back what it did and the lists (`words_done`, `words_results`, `words`) |
| `entry/src/main/ets/pages/LearnedItems.ets` | 不再联想的搭配 / 固定的词 / 往后排的词 / 码表里按码屏蔽的, through the same queue and lists. 清空学到的 and its 全部清空 (`common/ClearLearned.ets`; `clear_learned_asked`) are done before the queue; a request older than the keyboard's lost file is given up, not done again |
| `entry/src/main/ets/pages/WordFiles.ets`, `common/WordFiles.ets` | 导入词库 / 导出 / 导入的词: a picked file is read through by the app (`prepareImport`: size and line limits) and left in the data group's directory as `import-<id>`, which the keyboard imports once at its next field; an export is a learning backup (`.fxlb`, as Android's) the keyboard writes there as `export-<id>.fxlb`, before any clear asked for (one that fails has the clear given up, and the app says so), and the app saves. The app's page deletes the `import-*`/`export-*` files no request has |
| `entry/src/main/ets/common/Settings.ets`, `common/SettingsFiles.ets` | the settings and `SettingsStore`, and the files under it: the settings' preferences, in the app data group `group.1516753898738609155` (the extension's `dataGroupIds`): the only place the extension's sandbox shares with the app, so the keyboard sees them only when the signing profile has that group; two files, `settings` the app's to write and `settings-ime` the keyboard's (a flush writes a process's whole copy back). Preferences that fail to load read as empty: each file holds `written`, each process notes in its own sandbox the files it read it in (`settings-seen.json`), and one of those without it was not read, so it is not written; the settings page then offers to begin the app's anew. A build without the group keeps settings and learning in each process's own sandbox; neither build reads the other's. Before the first unlock a directory has none of its files and takes no new one, so "no such file" counts only where a file can be made (`Files.ets`), and "no data group" only then too; with no pack in the HAP either, the keyboard asks for the group again at each field, letters typing meanwhile |
| `entry/src/main/ets/common/Settle.ets` | what a field's start gives the engine (用我的输入习惯 first, off while the settings do not read) and does of the app's requests: export, clear, words, import. The last clear and word request done are also noted in `requests-done.json` beside the learning, so preferences lost or put back do not have them done again |
| `entry/src/main/ets/ime/Hardware.ets`, `ime/HardwarePage.ets` | a hardware keyboard (`KeyboardDelegate`'s `keyEvent`): each key to the engine as itself (`Engine.hardwareKey`, `ffi-ohos/src/hard_keys.rs` for the codes, Shift and Ctrl+Space for 中/英, Ctrl+Shift for the next input method); a key it leaves is answered false, so the app has it. While it types, the panel turns into a window at the cursor (`FLAG_CANDIDATE`, `HardwarePage`: the code, the page's candidates numbered, a keyboard icon that brings the touch keyboard back) |
| `entry/src/main/ets/ime/Pet.ets` | a theme's pet: its pictures decoded, its place, its frames and what a touch on it does, by youmo-board's rules |
| `entry/src/main/ets/ime/KeyResolvings.ets`, `ime/KeyRules.ets`, `ime/ScrollMenu.ets` | the keys' long presses, swipes and corners from the user's settings; the choices of board and key sends that need no canvas; a scroll column item's menu |
| `entry/src/main/ets/ime/KeyPressMotion.ets`, `ime/KeyPopups.ets`, `ime/PopupMotion.ets` | how a pressed key, its bubble and its lists move |
| `entry/src/main/ets/ime/StyleViews.ets`, `ime/TextEditPanel.ets`, `ime/VoiceBoard.ets` | the floating keyboard's strip and the one-handed keys' buttons; 文本编辑; 悬浮语音键盘 |
| `entry/src/main/ets/pages/SizeStyle.ets`, `pages/BoardStyles.ets`, `common/SizeStyle.ets` | 大小与样式 and 每个键盘单独设置, stored under Android's keys |
| `entry/src/main/ets/pages/SwipeBoards.ets`, `pages/SwipeCaps.ets`, `pages/SwipeMarkPlaces.ets`, `pages/KeySwipes.ets`, `pages/NineLetters.ets` | 按键字符和快捷键, its keys' drawing and 滑动图标位置; 按键字母 |
| `entry/src/main/ets/pages/EnglishWords.ets`, `pages/BaseDictionaries.ets`, `pages/KeptBackups.ets` | 英文词库 and 学习备份, asked of the keyboard as the word lists are; 基础词库, compiled in the app |
| `entry/src/main/ets/common/OpenedFiles.ets`, `common/RestoreTurn.ets`, `common/ThemeTrial.ets` | the page a file opened from another app goes to; the order of a restore's steps; a new theme drawn once in the app before it is taken, so that a crafted picture ends the app and not the keyboard |
| `entry/src/main/ets/ime/KeyFeedback.ets` | a key's vibration and click by the settings |
| `entry/src/main/cpp/types/libyoumo_ohos/` | the library's `.d.ts`, by hand (napi-ohos writes none without its CLI) |
| `entry/libs/arm64-v8a/libyoumo_ohos.so` | built by `tools/build-so.sh`, not committed |
| `ink/` | handwriting's runtime, `libyoumo_ink.so`: a C door (`ink.h`) to onnxruntime, which is linked in; a model is mapped from the text pack where it lies. `ink/licenses/` the licences page's entries for it, with their texts, `ink/check/` the program that holds it to Android's readings |
| `ort/` | how handwriting and voice open a model (`model.h`), and what onnxruntime is built from for both: the patch, and the operators of every model it runs (the handwriting models, the voice pack's and silero) |
| `entry/src/main/ets/ime/Voice.ets`, `ffi-ohos/src/voice*.rs` | voice input: the microphone (`AudioCapturer`), the layer over the keys and the notices in ArkTS; the talk (youmo-voice's `VoiceRun`) on its own thread in Rust, tapped or held (`Holding`), every voice thread at QoS `USER_INTERACTIVE` while it works and back to the default after (`VoiceBusy`; at the default the keyboard's voice ran on the small cores, many times slower than the App's), its models through `libyoumo_voice.so`'s door (`voice/door.h`); the pack's state, import, replace and delete (`voice::pack`), 语音写法's page (`voice::writing_page`) |
| `entry/src/main/ets/pages/VoiceSettings.ets`, `pages/VoiceWriting.ets`, `common/VoiceImports.ets` | 设置 → 语音输入, 语音写法, and the home page's voice pack import |
| `entry/src/main/ets/common/VoiceLast.ets`, `common/VoiceSpeed.ets`, `common/VoiceSpeedCalls.ets` | 上次识别 and 测速 of 关于 → 诊断, numbers to screenshot from a phone with a slow voice: the keyboard leaves its last talk's in the data group (`voice-last.txt`), and measures there too while the App's page asks it by a common event (`voice-speed.txt`; `SpeedDesk` the keyboard's decisions, `SpeedWait` the page's; `ffi-ohos` `voice_room` keeps a talk's models and 测速's from being in one process at once); the recording is `voice/speed.wav` |
| `entry/libs/arm64-v8a/libyoumo_voice.so`, `entry/src/main/resources/rawfile/voice/silero_vad.ort` | voice input's library (`lib/engine-rs/voice-ohos`: sherpa-onnx's C door, Fun-ASR's runtime on llama.cpp, onnxruntime) and silero v6.3 in ORT format, built by `tools/build-voice.sh` (its work in `.voice/`), not committed; `voice/licenses/` the licences page's entries for them |
| `entry/libs/arm64-v8a/libyoumo_ink.so` | built by `tools/build-ink.sh` with `tools/build-ort.sh`'s onnxruntime (in `.ort/`, or `YOUMO_ORT_DIR`), not committed |
| `tools/ohos-cc.sh` | cargo's linker for `aarch64-unknown-linux-ohos`: the SDK's clang and sysroot |

## Build (no Huawei login needed)

Needs DevEco Studio (its SDK, node, ohpm and hvigor; `DEVECO` if not in /Applications) and the Rust that
`lib/engine-rs/rust-toolchain.toml` pins (`tools/rust.sh` takes no other), with
`rustup target add --toolchain <that version> aarch64-unknown-linux-ohos`.

Once, and again when `ort/` or the script changes: `harmony/tools/build-ort.sh` builds the onnxruntime of handwriting and voice
(some 10 minutes, 2 GB while it runs, 100 MB after). Several worktrees share one by `YOUMO_ORT_DIR`.

```sh
harmony/tools/build-hap.sh   # the steps below; BUILD_MODE=release for a release build, which ends with tools/release-check.sh (no uat.py page in it)
harmony/tools/release.sh           # the AppGallery .app, unsigned, checked and kept with its symbols; sign <config> signs it
```

Step by step, what the script runs:

```sh
D=/Applications/DevEco-Studio.app/Contents
export DEVECO_SDK_HOME=$D/sdk PATH=$D/tools/node/bin:$D/tools/ohpm/bin:$PATH

# 0. handwriting's library, into entry/libs: fails if build-ort.sh has not been run
harmony/tools/build-ink.sh
#    voice's, and silero (which build-hap.sh copies into rawfile/voice); a few minutes the first time
harmony/tools/build-voice.sh

# 1. the Rust library (OHOS_NDK_HOME for napi-build-ohos, the linker script for cargo), stripped into entry/libs
harmony/tools/build-so.sh
#    = cd lib/engine-rs && OHOS_NDK_HOME=$D/sdk/default/openharmony \
#      CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER=$PWD/../../harmony/tools/ohos-cc.sh \
#      cargo build --locked -p youmo-engine-ohos --target aarch64-unknown-linux-ohos --release
#      $D/sdk/default/openharmony/native/llvm/bin/llvm-strip -o harmony/entry/libs/arm64-v8a/libyoumo_ohos.so \
#      target/aarch64-unknown-linux-ohos/release/libyoumo_ohos.so

# 2. packages (hypium for the ArkTS tests; the .so's types are a local file package)
cd harmony && ohpm install

# 3. the HAP (the first run installs pnpm for hvigor, from the network)
$D/tools/hvigor/bin/hvigorw assembleHap --mode module -p module=entry@default -p product=default \
  -p buildMode=debug --no-daemon
# → entry/build/default/outputs/default/entry-default-unsigned.hap
```

The engine's own tests run on this machine: `cd lib/engine-rs && cargo test -p youmo-engine-ohos`. The types ArkTS
compiles against (`entry/src/main/cpp/types/*/index.d.ts`) are written by hand; `tools/test_doors.py` (in CI) holds their
names, members and fields to what the Rust exports, not the arguments (`python3 harmony/tools/test_doors.py`). The typist on
a real pack: `cargo run --release -p youmo-engine-ohos --example type -- <text.youmopack> nihao zhongguo`.
youmo-replay's cases through the N-API binding (every layer's answers byte for byte as `cargo test`, and the
keyboard's own doors as Android's)
run on a device or emulator only: `harmony/tools/replay.sh` (the library with its `replay` feature, both HAPs, the files
pushed into the app's sandbox, `entry/src/ohosTest` run by `aa test`); not in CI, a gate before merging. With them the
520 inks below, written through `Handwriting` (the text pack: `HARMONY_TEXT_PACK`).
The handwriting models against Android's readings of 520 inks: `harmony/tools/ink-check.sh`, also on a device only, for
a change to `ink/`, the models or onnxruntime (`ink/check/record.sh` makes Android's again).

The ArkTS unit tests (`entry/src/test`, on this machine, no device): after `ohpm install`,
`$D/tools/hvigor/bin/hvigorw test -p module=entry@default -p product=default --no-daemon`; the counts are in
`entry/.test/default/intermediates/test/coverage_data/test_result.txt` (`Tests run: …`). It exits 0 even when tests fail:
read the count.

The keyboard's test harness (`entry/src/ohosTest/ets/harness`, on an emulator): hypium drives the keyboard's own code
(`Typing`, `KeyboardActs`, `Touches`) with no page on screen, a `FakeField` for the field, the real Rust engine and text
pack, and a virtual clock, so a case types, taps, slides and holds keys in milliseconds and reads the field's text.
Rust's own windows (the field's `Editing`: swipe selection's wait, owed words, pairs, field code) read the same clock:
`VirtualClock` gives each time it moves through `keyClockAt` (`ffi-ohos` `clock_door`, per thread, never going back),
the app gives none and they read the process's own. A case's settings go in as the UAT build's `set` writes them
(`KeyboardHarness.typing(field, settings)`), before the keyboard reads any, over uat.py's HarmonyOS baseline (its one
change: `english_auto_caps` off). KeyboardPage's `@Monitor`s on `Typing.shown` are V2's and run once the code that changed
a field has ended; the harness hears the same fields and runs what the page's would at the same point (in `settle()` and
between the virtual clock's timers), once each, and not for a field back as it was.
A case is `it('<case>', 0, async () => harnessCase('<Class>/<case>', …))`, its name used once over all classes, its class
called in `entry/src/ohosTest/ets/test/List.test.ets`.
`harmony/tools/harness.sh [unit|<Class>|<Class>/<case>]` builds both HAPs (`HARNESS_NO_BUILD=1` takes the last built;
`HDC_SERIAL` names the device), runs every harness case strictly (one that does not
reach its end fails; none run fails) and writes each one's outcome to `entry/build/harness-results.tsv`;
`uat/tools/uat.py harmony-unit` records the uat cases they assert by `// @Uat` (their `needs=harmonyunit`). A tap lands
on the key the scene drawn for the page has there (the harness builds that scene itself; `sceneIsThePages` holds it to
the page's boxes). What IME Kit tells the keyboard after each edit, field switch and input method switch is measured,
not guessed: `harmony/tools/measure-field.py` on an emulator with a debug UAT HAP, kept in `harness/ClientCases.ets`,
which `FakeField` and the harness follow. Before merging a branch that changes `harmony/` or `ffi-ohos`; not in CI.

## Signing

The emulator installs the unsigned HAP; a phone needs a signed one (error 9568320 otherwise). The signing material
names this machine's key files and holds their passwords, so it never goes into `build-profile.json5`:

1. DevEco Studio (logged in to a Huawei account) → File → Project Structure → Signing Configs → Automatically
   generate signature. It writes a `signingConfigs` entry into `build-profile.json5`.
2. Move that entry out: its `type` and `material` into `~/.ohos/config/youmo-signing.json` (mode 600), as
   `{ "type": "HarmonyOS", "material": { "certpath": …, "keyAlias": …, "keyPassword": …, "profile": …, "signAlg": …,
   "storeFile": …, "storePassword": … } }`; then put `build-profile.json5` back: `git update-index --no-skip-worktree harmony/build-profile.json5 && git checkout harmony/build-profile.json5 && git update-index --skip-worktree harmony/build-profile.json5` (with skip-worktree set, a bare `git checkout` of the file fails and the passwords stay in it).
   `hvigorfile.ts` reads the file (another path: `YOUMO_OHOS_SIGNING`) and signs with it; without it the build is unsigned.
   For uat.py's cases that need the data group (settings, the app's pages, importing packs),
   `YOUMO_OHOS_PROFILE=agc-debug UAT=1 tools/build-hap.sh` signs with that file but the AGC debug profile
   `~/.ohos/config/youmo-agc-debug.p7b`, which carries the group; the script writes the combination to a mode-600 temporary
   file in `~/.ohos/config` it deletes on exit. Such a HAP imports only release-signed text packs (`HARMONY_TEXT_PACK` = a release's).
   `tools/harness.sh` and `tools/replay.sh` refuse it (their test HAP is signed with the default profile). harness.sh run on a
   worktree with uncommitted changes records its results as `<HEAD>-dirty`, which `uat.py harmony-unit` refuses.
3. In case DevEco writes the entry again: `git update-index --skip-worktree harmony/build-profile.json5` in each
   worktree keeps `git add -A`/`commit -a` from taking it.

## Release

`AppScope/app.json5` holds the version, checked against `Versions.kt` by every build: `harmony/tools/version.sh write` after
`baseVersionName` is raised, `write <n>` (1 to 9) before the same version is uploaded again. Then commit, tag
`hm-v<version>-<code>` and `harmony/tools/release.sh sign <config>`; the config names the keystore, its password's file, the
certificate and the profile, all outside the repo (the script's header). It builds, packs the `.app` in release mode, runs
`release-check.sh` (version, release mode, the text pack in its module, nothing of the tests', stripped libraries, no path of this machine, a release
profile), signs, and keeps the `.app` with ArkTS's source maps and the unstripped libraries in `releases/`
(`tools/keep-release.sh`). It sends nothing: push the tag first, since the app names its source on GitHub.

A crash's address in one of our libraries, by the kept copy: `$D/sdk/default/openharmony/native/llvm/bin/llvm-symbolizer
--obj=releases/harmony-<version>-<code>/symbols/libyoumo_ohos.so <address>`.

## Install and try

`TEXT_PACK=<a text pack> harmony/tools/build-hap.sh` puts the pack in; the release's is `:app:packTextPack`'s, signed with the release
key (or `RELEASE_TEXT_PACK`), which `pack-check.py` reads through first. A debug build without it asks for an import, for which it needs the data group
`group.1516753898738609155` in the signing profile. A voice pack is imported likewise, or put in a debug HAP: `VOICE_PACK=<a voice
pack>`, which the keyboard unpacks at the first tap of 🎤 (and, with `UAT=1`, `VOICE_CLIP=<16 kHz mono WAV>`, which it
hears in place of the microphone).

1. Device Manager → a phone image of API 20 or later → download, start (or a phone in developer mode; its UDID must be
   in the debug profile: let DevEco sign again with the phone connected).
2. Build (`tools/build-hap.sh`; for `uat.py run --platform harmony` `UAT=1 tools/build-hap.sh`: hdc can clear that one's
   learning and settings, so it is not one to give anyone, and only it has uat.py's pages `pages/UatWeb` and
   `pages/UatFields` (`--ps uat fields`: KB-370's, TB-352's and VO-82's fields), listed by `entry/hvigorfile.ts`); it also takes `--ps uat look --ps dark on|off|system --ps font <scale>`, the app's colours and text size as if the system's were set (ST-382, ST-383), and shows the home page's echo and email, URL and number fields → `entry-default-unsigned.hap`, and `entry-default-signed.hap` when signing is set. `PASTEBOARD=1`
   with a profile allowing `READ_PASTEBOARD` (`YOUMO_OHOS_SIGNING` naming a copy of the signing file with that profile) for
   the keyboard's own reading of the clipboard (TB-340–TB-342); such a HAP replaces one signed otherwise only after an uninstall.
3. ```sh
   hdc=$D/sdk/default/openharmony/toolchains/hdc
   $hdc list targets
   $hdc install -r entry/build/default/outputs/default/entry-default-signed.hap
   # the text pack (built with TEXT_PACK), after the app: hdc given both sends them one at a time, the module first, which
   # fails over an app of another version. Without it the keyboard asks for an import
   $hdc install -r textpack/build/default/outputs/default/textpack-default-signed.hsp
   $hdc shell ime -e io.github.sraw.youmo -f     # enable in full mode: in basic mode (the default) the panel is refused
   $hdc shell ime -s io.github.sraw.youmo        # switch to it
   $hdc shell hilog | grep youmo                 # the keyboard's and the engine's messages (the engine's text is private;
                                                 # a talk's numbers, `voice talk:`, `voice timing:`, `voice threads:`, public)
   ```
   The app's page has a multi-line field and email, URL and number fields to try it in.
