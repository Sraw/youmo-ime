# 幽默输入法 for HarmonyOS (first test build)

An ArkTS project: the app (`EntryAbility`: the text pack's import, the settings, how to turn the keyboard on) and the input method
(`InputMethodExtensionAbility` `YoumoIme`, one fixed soft keyboard panel). Typing goes to the Rust engine through
`libyoumo_ohos.so` (`lib/engine-rs/ffi-ohos`, N-API by napi-ohos): one call a key, a reply with what to delete,
commit and show. The design and the test plan: `dev/design/port-ohos.md` in the main clone.

What it does: full pinyin, the candidate bar with its next page, learning (the data group's `engine`), ，。, space,
Backspace (repeats while held) and Enter (labelled with the field's action). Email, URL, number, phone, date and
one-time-code fields type keys as they are (`,` `.`), as password fields do. 🌐 goes round the input methods the app's 输入法 page lists: 拼音 (26 keys or 九键), 双拼, 五笔, 五笔拼音, 仓颉, 自然码, 二笔, 笔画 and English. No voice or handwriting yet.

## Layout

| Path | What |
|---|---|
| `AppScope/app.json5` | bundle `io.github.sraw.youmo`, version |
| `build-profile.json5` | one product, HarmonyOS, API 20 (6.0.0) and up, target API 24; no signing config (never put one here: see "Signing") |
| `hvigorfile.ts` | signs with `~/.ohos/config/youmo-signing.json` (or `YOUMO_OHOS_SIGNING`) if it is there, through hvigor's `overrides.signingConfig`; refuses any HAP whose `entry/libs` holds the replay test library (`tools/replay.sh`'s) unless `YOUMO_OHOS_FEATURES` names replay, a release always |
| `entry/src/main/module.json5` | the app's ability and the `inputMethod` extension with its subtype (`profile/input_method_config.json`) |
| `entry/src/main/ets/ime/YoumoIme.ets` | the extension: the panel, `inputStart`/`inputStop` |
| `entry/src/main/ets/ime/Typing.ets` | keys to the engine, its reply written into the field (`InputClient`) as youmo-board's editing session (`Editing`) says |
| `entry/src/main/ets/ime/KeyboardPage.ets` | the keyboard: the bar, and the Rust engine's scene on a canvas (taps hit-test its keys) |
| `entry/src/main/ets/ime/scene/` | the scene's bytes read (`SceneBytes`, as engine-binding's) and drawn (`ScenePainter`, as web/theme-maker's `CanvasPainter`) |
| `entry/src/main/resources/rawfile/scene/` | the built-in themes (all but monet), layout (qwerty) and app icons, copied by `tools/build-hap.sh`, not committed |
| `entry/src/main/ets/pages/Index.ets`, `common/PackImports.ets` | the app's home page: the text pack imported, replaced and deleted, and how to turn the input method on |
| `entry/src/main/ets/common/Packs.ets` | where the text pack is: `text.youmopack` in the data group, beside the learning (`engine/`); the keyboard compares the file at each field (`PackWatch`) and shows its gate where there is none, or one that fails its checks; a good one that does not open leaves the letters typing and is tried at the next field (`ime/PackSession.ets`, which also reads the settings again before an engine opens, and opens it again once a busy learning directory is free). Before the first unlock the group's directory does not read: letters type as they are, and the pack is looked for again at each field and key |
| `entry/src/main/ets/pages/Settings.ets`, `About.ets` | the settings a test build has, and 关于 (version, licences from `rawfile/licenses/`, copied by `tools/build-hap.sh`) |
| `entry/src/main/ets/pages/CustomPhrases.ets`, `common/Phrases.ets` | 自定义短语: the user's phrase file (read and written by the engine's `customPhrases`/`formatPhrases`) in the app's settings file under `custom_phrases`; the keyboard hands it to its engine (`setAdditions`) at the next field |
| `entry/src/main/ets/pages/CommonWords.ets`, `common/CommonWords.ets` | 常用词, as the phrases: `commonwords.txt`, read, checked and written by the engine's `commonWords`/`checkCommonWord`/`formatCommonWords`; a word's pinyin from an engine of the app's own without learning (`common/AppEngine.ets`) |
| `entry/src/main/ets/pages/RareChars.ets`, `common/RareChars.ets` | 生僻字屏蔽: `rarechars.txt`, beside the common words; the groups, cells, search, steps and undo are the engine's `RareChars` (`openRareChars`, off the main thread), saved as the page is left over the file as it is then; cells the fonts lack are found by laying them out (`undrawnOf`) |
| `entry/src/main/ets/pages/Layouts.ets`, `common/Layouts.ets`, `common/LayoutTexts.ets` | 布局: the user's layouts, each `layout-<id>.xml` in the data directory, checked by the engine (`checkLayout`, off the main thread) and read by `readLayout`; which input method or panel uses one is in the app's settings under Android's keys, and `layouts_gen` has the keyboard read the files again (`ChosenLayouts`: one that does not read for now stays as last read, one gone or refused leaves the app's board). `ime/scene/LayoutPreview.ets` draws the previews. No 14 or 18 keys here, so a `grouped` layout is kept but not used |
| `entry/src/main/ets/pages/WordList.ets`, `common/Words.ets` | 手动添加的词 / 自动学到的词 / 屏蔽的词: the learning is the keyboard's alone, so the page queues adds, blocks and deletes (`words_ops`) and asks for the lists (`words_asked`); the keyboard does them at the next field and writes back what it did and the lists (`words_done`, `words_results`, `words`) |
| `entry/src/main/ets/pages/LearnedItems.ets` | 不再联想的搭配 / 固定的词 / 往后排的词 / 码表里按码屏蔽的, through the same queue and lists. 清空学到的 and its 全部清空 (`clear_learned_asked`) are done before the queue; a request older than the keyboard's lost file is given up, not done again |
| `entry/src/main/ets/pages/WordFiles.ets`, `common/WordFiles.ets` | 导入词库 / 导出 / 导入的词: a picked file is read through by the app (`prepareImport`: size and line limits) and left in the data group's directory as `import-<id>`, which the keyboard imports once at its next field; an export is a learning backup (`.fxlb`, as Android's) the keyboard writes there as `export-<id>.fxlb`, before any clear asked for (one that fails has the clear given up, and the app says so), and the app saves. The app's page deletes the `import-*`/`export-*` files no request has |
| `entry/src/main/ets/common/Settings.ets` | the settings' preferences, in the app data group `group.youmo` (the extension's `dataGroupIds`): the only place the extension's sandbox shares with the app, so the keyboard sees them only when the signing profile has that group; two files, `settings` the app's to write and `settings-ime` the keyboard's (a flush writes a process's whole copy back). Preferences that fail to load read as empty: each file holds `written`, each process notes in its own sandbox the files it read it in (`settings-seen.json`), and one of those without it was not read, so it is not written; the settings page then offers to begin the app's anew. A build without the group keeps settings and learning in each process's own sandbox; neither build reads the other's. Before the first unlock a directory has none of its files and takes no new one, so "no such file" counts only where a file can be made (`Files.ets`), and "no data group" only then too; with no pack in the HAP either, the keyboard asks for the group again at each field, letters typing meanwhile |
| `entry/src/main/ets/common/Settle.ets` | what a field's start gives the engine (用我的输入习惯 first, off while the settings do not read) and does of the app's requests: export, clear, words, import. The last clear and word request done are also noted in `requests-done.json` beside the learning, so preferences lost or put back do not have them done again |
| `entry/src/main/ets/ime/KeyFeedback.ets` | a key's vibration and click by the settings |
| `entry/src/main/resources/rawfile/text.youmopack` | a debug build's alone (`TEXT_PACK`), not committed: used only where the build has no data group, whose keyboard would not see an import |
| `entry/src/main/cpp/types/libyoumo_ohos/` | the library's `.d.ts`, by hand (napi-ohos writes none without its CLI) |
| `entry/libs/arm64-v8a/libyoumo_ohos.so` | built by `tools/build-so.sh`, not committed |
| `ink/` | handwriting's runtime, `libyoumo_ink.so`: a C door (`ink.h`) to onnxruntime, which is linked in; a model is mapped from the text pack where it lies. `ink/ort/` is what its onnxruntime is built from (the patch, the two models' operators), `ink/licenses/` the about page's entries for it, `ink/check/` the program that holds it to Android's readings |
| `entry/libs/arm64-v8a/libyoumo_ink.so` | built by `tools/build-ink.sh` with `tools/build-ort.sh`'s onnxruntime (in `.ort/`, or `YOUMO_ORT_DIR`), not committed |
| `tools/ohos-cc.sh` | cargo's linker for `aarch64-unknown-linux-ohos`: the SDK's clang and sysroot |

## Build (no Huawei login needed)

Needs DevEco Studio (its SDK, node, ohpm and hvigor; `DEVECO` if not in /Applications) and rustup's stable with
`rustup target add aarch64-unknown-linux-ohos`.

Once, and again when `ink/ort/` or the script changes: `harmony/tools/build-ort.sh` builds handwriting's onnxruntime
(some 10 minutes, 2 GB while it runs, 100 MB after). Several worktrees share one by `YOUMO_ORT_DIR`.

```sh
harmony/tools/build-hap.sh   # the steps below; BUILD_MODE=release for a release build
```

Step by step, what the script runs:

```sh
D=/Applications/DevEco-Studio.app/Contents
export DEVECO_SDK_HOME=$D/sdk PATH=$D/tools/node/bin:$D/tools/ohpm/bin:$PATH

# 0. handwriting's library, into entry/libs: fails if build-ort.sh has not been run
harmony/tools/build-ink.sh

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

The engine's own tests run on this machine: `cd lib/engine-rs && cargo test -p youmo-engine-ohos`. The typist on
a real pack: `cargo run --release -p youmo-engine-ohos --example type -- <text.youmopack> nihao zhongguo`.
youmo-replay's cases through the N-API binding (the engine's, host's and scene's answers byte for byte as `cargo test`)
run on a device or emulator only: `harmony/tools/replay.sh` (the library with its `replay` feature, both HAPs, the files
pushed into the app's sandbox, `entry/src/ohosTest` run by `aa test`); not in CI, a gate before merging.
The handwriting models against Android's readings of 480 inks: `harmony/tools/ink-check.sh`, also on a device only, for
a change to `ink/`, the models or onnxruntime (`ink/check/record.sh` makes Android's again).

The ArkTS unit tests (`entry/src/test`, on this machine, no device): after `ohpm install`,
`$D/tools/hvigor/bin/hvigorw test -p module=entry@default -p product=default --no-daemon`; the counts are in
`entry/.test/default/intermediates/test/coverage_data/test_result.txt` (`Tests run: …`).

## Signing

The emulator installs the unsigned HAP; a phone needs a signed one (error 9568320 otherwise). The signing material
names this machine's key files and holds their passwords, so it never goes into `build-profile.json5`:

1. DevEco Studio (logged in to a Huawei account) → File → Project Structure → Signing Configs → Automatically
   generate signature. It writes a `signingConfigs` entry into `build-profile.json5`.
2. Move that entry out: its `type` and `material` into `~/.ohos/config/youmo-signing.json` (mode 600), as
   `{ "type": "HarmonyOS", "material": { "certpath": …, "keyAlias": …, "keyPassword": …, "profile": …, "signAlg": …,
   "storeFile": …, "storePassword": … } }`; then put `build-profile.json5` back: `git update-index --no-skip-worktree harmony/build-profile.json5 && git checkout harmony/build-profile.json5 && git update-index --skip-worktree harmony/build-profile.json5` (with skip-worktree set, a bare `git checkout` of the file fails and the passwords stay in it).
   `hvigorfile.ts` reads the file (another path: `YOUMO_OHOS_SIGNING`) and signs with it; without it the build is unsigned.
3. In case DevEco writes the entry again: `git update-index --skip-worktree harmony/build-profile.json5` in each
   worktree keeps `git add -A`/`commit -a` from taking it.

## Install and try

The app imports the text pack only with the data group `group.youmo` in the signing profile. Without it, a debug build
takes one in the HAP: `TEXT_PACK=<youmo-text-v1.youmopack> harmony/tools/build-hap.sh`.

1. Device Manager → a phone image of API 20 or later → download, start (or a phone in developer mode; its UDID must be
   in the debug profile: let DevEco sign again with the phone connected).
2. Build (`tools/build-hap.sh`; for `uat.py run --platform harmony` `UAT=1 tools/build-hap.sh`: hdc can clear that one's
   learning and settings, so it is not one to give anyone) → `entry-default-unsigned.hap`, and `entry-default-signed.hap` when signing is set.
3. ```sh
   hdc=$D/sdk/default/openharmony/toolchains/hdc
   $hdc list targets
   $hdc install -r entry/build/default/outputs/default/entry-default-signed.hap
   $hdc shell ime -e io.github.sraw.youmo -f     # enable in full mode: in basic mode (the default) the panel is refused
   $hdc shell ime -s io.github.sraw.youmo        # switch to it
   $hdc shell hilog | grep youmo                 # the keyboard's and the engine's messages (the engine's text is private)
   ```
   The app's page has a multi-line field and email, URL and number fields to try it in.
