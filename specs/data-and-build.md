# Data, build, release

## Building

| What | Command |
|---|---|
| The APK, debug (arm64-v8a alone by default, `Versions.defaultABIs`, as released) | `./gradlew :app:assembleDebug` |
| What CI checks, one list for CI and local runs (`verifyCore`: ime-core, ime-dict-tool, ime-eval and its uat tests compiled, the Rust engine's bindings, the build plugins' tests, every module's detekt; `verifyScene`: keyboard-scene and the engine's wasm for the theme maker; `verifyApp`: the app's JVM tests, CI's shards of them checked, lint, the device tests compiled; `verifyApp29`: the app's JVM tests at SDK 29; `verifyPlay`: the Play build's Kotlin compiled, which makes the text pack; not the APK nor `:lib:ime-eval:uatTest`) | `./gradlew verify` |
| The two resource packs (below) | `./gradlew :app:packs` → `app/build/packs/` |
| Another ABI | add `-PbuildABI=x86_64` (an x86_64 emulator, redroid; CI's emulator and app jobs), or `armeabi-v7a` / `x86` (still in `supportedABIs`, not released) |
| Release as shipped: the APK, the packs signed with the release key, the pack listing and the group bot's knowledge | `./gradlew :app:releaseBundles` (arm64-v8a by default; with `youmo.packKey` and `youmo.voiceFunModelDir` set; the first release with packs, 0.6.0, adds `-PfirstPackRelease`, below) |
| Google Play's AAB: the `play` build type (release's, the release key; ABI splits off when bundling), arm64-v8a alone, the text pack as the fast-follow asset pack `:textpack` (`textpack/src/main/assets/youmo-text.youmopack`, synced from `packTextPack`, untracked; release key's signature checked), which Play downloads after the install and src/play's `PlayTextPack` imports through `PackStore.import` (its first read asks again under the import lock, so a pack the user picked meanwhile stays), then removes (ime-core `BundledPack` and the state machine `BundledPackFlow`; the provider starts it after `Application.onCreate` and the first unlock; an installed pack older than `BuildConfig.PACK_TEXT_VERSION` (`text.version`, play only) is typed with but replaced: asked of Play once a process when an activity comes to the front, not after a no, a refused copy or one that did not fit, which the 资源包 page's row offers again; nothing is downloaded without room for Play's copy and the import's beside the pack in use (twice `BuildConfig.PACK_TEXT_BYTES`, the packed file's size, and a margin); short of it, what an earlier app version left with Play goes first, once a process (`getPackLocation` gives only this version code's, the library keeps the other for 28 days), unless Play is writing; a copy that did not fit goes at the next start if it still does not; leftovers are tidied before the start's import, and after an import whose host did not restart (a counted restart, so the keyboard's field is focused again; not over another import or a word being typed); a build after an upload of the same release takes the next code, `-Pyoumo.playVersionCodeBump=<n>`: 1 was 6153; the gate tells the download through `PlayHooks`, read behind `BuildConfig.PLAY`); the voice packs are imported, their page `docs/voice-packs.md` linked from 资源包; 使用说明 opens `docs/play.md`, About's data line the repository (no link to the releases' APKs). Its APKs: bundletool `build-apks --local-testing` | `./gradlew :app:bundlePlay` |
| A test build for profiling (simpleperf from the shell on an unrooted phone; never a release) | add `-PbuildProfileable=true` |
| Engine data alone | `./gradlew :app:compileEngineData` (and `:app:compileEnglishData`, `:app:copySentenceModels`) |
| Build-logic's own tests | `./gradlew -p build-logic test` |

Needs: SDK platform 36, build-tools 36.1.0, NDK 30.0.16248370, CMake 3.31.6 (or `cmake.dir` in
`local.properties`; for `lib/handwriting` and `lib/sherpa-onnx`), the Rust `lib/engine-rs/rust-toolchain.toml` names (rustup fetches it) with the Android targets
(`aarch64-linux-android`, `x86_64-linux-android` for an x86_64 build) and cargo-ndk 4.1.2 in `~/.cargo/bin` for the Rust
engine, which every build needs (`-Pcargo=<path>` where cargo is not on the PATH; [rust-engine.md](rust-engine.md#the-crate)), a JDK 21 to run Gradle (CI uses 21, as the local build, so the unit tests' screenshots are compared on the JDK they were recorded on;
the Android modules target Java 21, `lib/ime-core` stays at the JDK 11 API as a guard against JDK-only members; host tools take the JDK's own). Versions are in `build-logic/convention/src/main/kotlin/Versions.kt`. No submodules:
fcitx5 and chinese-addons are not in the tree. The few upstream files the app carries (punctuation
table, quick phrase tables, `charselectdata`) are in `app/src/main/host-assets/pkgdata`
(`host-assets.md`: source, SHA-256, licence); the generators of the host's golden files and key
tables fetch upstream fcitx5 442edbc9 and chinese-addons 0d3fd040 by `lib/ime-core/tools/upstream.sh`
(GitHub tarballs, SHA-256 pinned, cached).

`lib/keyboard-scene` is Kotlin Multiplatform with the JVM alone as its target; the repository's repositories are
set in `settings.gradle.kts` only (`FAIL_ON_PROJECT_REPOS`). `:lib:keyboard-scene:youmoEngine` puts the Rust
engine's wasm module (`cargoWebEngine`: `lib/engine-rs/ffi-web`, cargo's profile `web`, rustup's
`wasm32-unknown-unknown`, which setup-build's `wasm` adds) and the page's three scripts in the theme maker's engine file,
which is not committed: `web/theme-maker/tools/assemble.mjs --engine` puts it in the page where the
page is built (the Pages workflow; the node tests, in memory), so CI builds it before them
(specs/testing.md, the engine in the page).

Memory: the data is compiled by `youmo-dict`, a process of its own beside the Gradle daemon (`-Xmx2048m`).
It peaks at 1.9 GB, in under two minutes on the Mac mini, with the language model, dictionaries and `lexicon/`'s lists; the
Unihan and phrase tones and the new-word pack, not in that run, add to it. BUILDING.md's 4 GB is it and the daemon. On a small machine run without the daemon and do not build while an emulator runs.

## Convention plugins (`build-logic/convention`)

| Plugin / file | Does |
|---|---|
| `AndroidAppConventionPlugin` | app defaults (SDKs, version from tags, signing from env/properties, R8), and `PermissionCheckTask`: fails the build if the app's merged manifest asks for other permissions than its list (`PrivacyPolicyTest`: the ones `PRIVACY.md` names) |
| `AndroidLib…`, `AndroidBase…` | library and shared Android defaults |
| `EngineDataPlugin` | downloads (SHA-256 pinned) and compiles the engine's data into generated assets, stored uncompressed (see below) |
| `AssetPacksPlugin` | the resource packs (below): `packTextPack`, `packVoicePack` (`packs` both), `packVoiceFunPack`, `packTextIosPack` (iPhone's text pack), `releaseBundles`; the trusted public keys into `BuildConfig.PACK_KEYS` |
| `VoiceDataPlugin` | the voice pack's files: the recognizer's models, the polish tagger (from `youmo.voiceModelDir`, which the voice pack's build needs for now: the pinned release is the offline model; the APK and the text pack build without it; its files held to `gradle/voice-pack-v<voice.version>.sha256`, so a directory of another pack version fails the build rather than ship under this one), hotword list |
| `VoiceFunDataPlugin` | the enhanced voice pack's files: Fun-ASR's two models from `youmo.voiceFunModelDir`, held to `gradle/voice-fun-pack-v<voiceFun.version>.sha256`, and the tagger and VAD of the voice pack |
| `HandwritingDataPlugin` | `:lib:handwriting` (onnxruntime, `pickFirst` with sherpa-onnx's identical copy) and the handwriting models (the text pack's) |
| `BuildMetadataPlugin` | build time and git hash into `BuildConfig` (the data release names are `EngineDataPlugin`'s fields) |
| `DetektConventionPlugin` | detekt on every Kotlin module, one config, a baseline per module |
| `cargoDataTool` | builds `youmo-dict`, which the data tasks run: its binary is their input, so they run again only when its code changed, not on every edit of the engine |
| `DownloadTasks`, `Hashes` | downloads pinned by SHA-256, and the hashing they use |
| `Utils`, `Versions` | shared helpers; SDK and tool versions |
| `NativeAppConventionPlugin` | ABI splits (`-PbuildABI`, one APK per ABI) and a version code per ABI |
| `UnitTestResourcesPlugin` | gives Robolectric the app's linked resources (res + manifest) without its assets, so unit tests do not depend on merged assets and the engine data they drag in |
| `ProjectExtensions` | version name from `git describe --tags --long --match v[0-9]*`; ABI selection (`-PbuildABI`) for the native libraries, which `lib/handwriting` and `lib/sherpa-onnx` build with their own CMake through `lib-convention`; `engineSources`, the one list of what the engine's binding is built from, for the APK's cargo-ndk tasks and `:lib:engine-binding`'s: a file it lacks (a new crate, a new `include_str!`) would change with the library left old, so `ProjectExtensionsTest` holds it to the crates |

Any edit to build-logic changes the data task's implementation, so the next build compiles the
engine data again (a few minutes). Expected.

## The engine's data

Nothing big is made in an app build. Each part is made by a release-time job, published as a public
GitHub release of this repository, and pinned in `EngineDataPlugin` by tag and SHA-256:

| Part | Release | Made by | In the text pack (or voice pack, or APK) as |
|---|---|---|---|
| Pinyin language model (libime's, mixed with chat-like pages of FineWeb-2 and a CommonCrawl crawl) | `engine-data-*` (`LM_RELEASE`) | `lib/ime-dict-tool/engine-data.sh` on a rented 16-core machine, ~1 h, ~100 GB down | compiled with libime's dictionary into `engine/pinyin.data` |
| New words (curated `lexicon/add.tsv`, packed for that model) | `words-*` (`WORDS_RELEASE`) | `youmo-dict pack --lexicon lexicon/add.tsv` | the `new` layer of `pinyin.data` |
| English words and trigram model (FineWeb sample-10BT) | `english-data-*` (`ENGLISH_RELEASE`) | `ime-dict-tool english-lm`, then `prune --threshold 3e-8` (relative entropy; english-data-20261015: 46 MB compiled, slips fixed 73.8%; at english-data-20261012 the prune took 117 → 44 MB and 73.8 → 72.7%) | `engine/english.data` |
| Sentence models 4M and 25M (own training, Apache-2.0) | `sentence-models-*` (`MODELS_RELEASE`) | the training pipeline (not in this repo) | `engine/sentence-model*.safetensors`, read in place as int8 (no float copy: the app's numbers are these) |
| Voice recognizer (X-ASR zh-en, sherpa-onnx's int8 export, its decoder int8 by us, its encoder fine-tuned by us for accented Mandarin: LoRA on CosyVoice3-synthesized dialect speech and Common Voice, held to the original by AISHELL-1/LibriSpeech anchor batches, merged) in onnxruntime's ORT format | `voice-models-*` (`ORT_RELEASE` in `VoiceDataPlugin`) | onnxruntime 1.30's `convert_onnx_models_to_ort --optimization_style Fixed --target_platform arm` (its `manifest.txt`) | `voice/encoder.ort`, `decoder.ort`, `joiner.ort`, mapped in place (lib/sherpa-onnx README) |
| Handwriting recognizers (own training on synthetic ink), their characters and frequencies | `handwriting-models-*` (`RELEASE` in `HandwritingDataPlugin`; 20261214: 8,497 classes, the 通用规范汉字表's 8,105, the 292 other Han characters and 100 non-Han classes of 20261015b; ink from Make Me a Hanzi's medians, AnimCJK's (Arphic Public License, as Make Me a Hanzi's) for the characters it lacks, and open fonts traced, newly TW-Kai, LXGW ZhenKai Slab GB and Zhuque Fangsong (all OFL-1.1); CASIA's handwriting (non-commercial) to evaluate and to pick the path recognizer's checkpoint, never to train; see the release's `manifest.txt`) | the recognizers' training sources (not in this repo): `export.py` to ONNX; the dense and LSTM weights int8 by onnxruntime's `quantize_dynamic` (the release's `quantize.py`, from the float release's ORT files); onnxruntime 1.30's `convert_onnx_models_to_ort --optimization_style Fixed --target_platform arm` (its `manifest.txt`) | `handwriting/*.ort` mapped in place (`OrtModel`), `chars.txt`, `prior.data` |
| Tones (候选词注音, the zhuyin keyboards' tone keys): Unihan's kMandarin, kHanyuPinlu, kXHC1983, kTGHZ2013, kHanyuPinyin (Unicode-3.0) as mozillazg/pinyin-data (MIT, `UNIHAN_COMMIT`) lists them, in that order (a character's first reading is its usual tone); the words of mozillazg/phrase-pinyin-data's `pinyin.txt` (MIT, `PHRASES_COMMIT`), not its `large_pinyin.txt` (CC-CEDICT, share-alike, and 汉典's, no licence) | pinned files, SHA-256 checked | compiled with the dictionary, `lexicon/tones.tsv` and `misreadings.tsv`'s readings after them (`--char-tones`, `--phrase-tones`, `--tones`) | the tones sections of `engine/pinyin.data` (`ToneTable`); measured by `youmo-eval readings`. Version 4 adds each character's readings in order with each reading's commonest words, a dictionary's only (phrase-pinyin-data's, `tones.tsv`'s or `misreadings.tsv`'s, not the model's others: 荣和, 去呢) (`CharReadings`, sections 29–34, `CharReadingsBuilder`: which readings 通用规范 ∪ 现汉, else 频率词典's, else kMandarin's; for the candidates a neutral tone only where the syllable has no full tone or kMandarin reads it so, the card's the others too, flagged `CARD_ONLY` in the tone byte, last; the order 频率词典's, then the model's words) |
| Voice activity: silero VAD v6.3 (MIT), silero-vad's own `silero_vad.onnx` as it is (2,204,103 bytes, SHA-256 f6f4407b…9b31) | `src/silero_vad/data/silero_vad.onnx` at the v6.3 tag's commit (63d4a2a; the release has no assets), pinned by SHA-256 (`APK_VAD_URL` in `VoiceDataPlugin`; no release of ours) | none | `vad/silero_vad_v6.3.onnx` **in the APK** (some 2 MB compressed, which the asset manager inflates once at the load: stored, the APK would be larger), read through the asset manager (`Vad(assetManager, …)`, `VoiceEngine.vad`), for either voice pack's engine. The voice packs' own `voice/silero_vad.onnx` (v4, `VAD_URL`) stays in them as released and is not read |
| Code tables, dictionary | libime's sources, pinned archives | compiled in the build | `engine/table/*.data` |
| Strokes (笔画, 笔画查字, 笔画筛选, one order a character, the mainland's way; 27,863 characters: rime-stroke's of the BMP and the 通用规范汉字表's 8,105): `lexicon/stroke-order.tsv`'s shapes, then `lexicon/stroke-kinds.tsv`'s kinds for the rest, both checked in; stroke-kinds.tsv made once by `lexicon/tools/stroke_kinds.py` from rime-stroke (`STROKES_COMMIT`, LGPL-3.0: its mainland list's order, else the parts' as stroke-order.tsv writes them where rime-stroke has that order, else its first with 艹 辶 the mainland's), chaizi-jt.txt and Unihan, kept by hand since | checked in | `youmo-dict strokes -o <out> <stroke-order.tsv> <stroke-kinds.tsv>` (a character twice, or a stroke no kind, fails), in `compileEngineTables` | `engine/stroke.data` (text pack, v3 on; v2's was rime-stroke's every order) |
| 笔画's words by their characters' first strokes, ranked (`WordFile`, engine.md 笔画): the compiled `pinyin.data` and `stroke.data` | compiled in the build | `youmo-dict stroke-words --pinyin <pinyin.data> <stroke.data>`, in `compileEngineTables` after both | `engine/table/stroke-words.data` (3.1 MB, text pack v5 on; with an older pack the engine makes it on the phone and keeps it) |
| 五笔 98 (`wbx98.data`, and `wbpy98.data`: the same table with libime wbpy's `@` pinyin entries): 98wubi-tables' `98五笔含词表-【单义】.txt` (yanhuacuo/98wubi-tables, Unlicense, `WUBI98_COMMIT`) | pinned file, SHA-256 checked | `youmo-dict wubi98` (UTF-16 with its BOM to wbx's header and rules, the source's order kept; with wbpy.txt, its pinyin lines after and its `拼音长度=12`), then `table` as the others (`convertWubi98` → `compileEngineTables`) | `engine/table/wbx98.data`, `wbpy98.data`, from text pack v2 on |
| Emoji: the panel's list and groups (Unicode's `emoji-test.txt`, `EMOJI_TEST`), their Chinese keywords (CLDR's `annotations/zh.xml`, `CLDR_RELEASE`), both Unicode-3.0 | pinned files, SHA-256 checked | `youmo-dict emoji` with `lexicon/emoji.tsv` and the compiled `pinyin.data` (each word's pinyin for the panel's search, the commoner word first), in the build (`compileEmojiData`) | `engine/emoji.data`, read by the emoji panel and the engine (`EmojiData`) |
| Characters by their parts (拆字): the open 汉语拆字字典's `chaizi-jt.txt` (kfcd/chaizi, CC BY 3.0, `CHAIZI_COMMIT`) | pinned file, SHA-256 checked | `youmo-dict chaizi` with the compiled `pinyin.data` (each part's likeliest reading, a radical read as the character it stands for, 艹 as 草; the commoner character first), in the build (`compileChaiziData`) | `engine/chaizi.data`, read by full pinyin after `u` (`Chaizi`) |
| 自然码辅助码: 万象拼音's `ZRM-wanxiang.txt` (amzxyz/rime_wanxiang, CC BY 4.0) as HowcanoeWang/rime-lua-aux-code (MIT) keeps it (`AUX_CODE_COMMIT`; 49,402 lines `字=码`, 40,441 characters) | pinned file, SHA-256 checked | none: copied as it is (`compileAuxCode`), a format an imported table may have too (`stroke::aux_code`: also a tab or spaces for the `=`, several codes a line) | `engine/auxcode.data` in the APK (iOS `ENGINE_FILES`, HarmonyOS `APP_ASSETS`), read at the first input begun with 自然码 chosen (`EngineAssets::aux_code`); an imported table is the user directory's `auxcode.txt` |
| The text pack's 辅助码 tables: 魔然's `moran_chai.txt` (`MORAN_COMMIT`; the file's own header says CC BY-NC-SA 4.0, the repository's GPL v3 being for files that say nothing), 墨奇码's `moqima_gb18030.txt` (`MOQI_COMMIT`, MIT), the 野鹤 (鹤形) and 虎码首末 columns of 万象拼音's `custom/aux_code.csv` (`WANXIANG_COMMIT`; 万象 gives the file out under CC BY 4.0, the codes' own authors, 何海峰 and qqj-jj/yehe for 鹤形 and 虎码's, state no licence: credited so, removed if one asks, see "Taking out a 辅助码 table"), 五笔 86's and 98's full codes from `wbx.txt` and `wbx98.txt` | pinned files, SHA-256 checked | `youmo-dict auxcode`, a task each (`EngineDataPlugin.AUX_TABLES`; `AUX_TABLE_TASKS`: a pack goes without a table by leaving its task out of its sources): two-letter codes as `字=码`, whose it is and its terms in a `#` first line. 13 rare characters of 虎码首末 have a `;` or a longer code (`b;xubn`) and are left out | `engine/table/auxcode-<id>.data`, 2.5 MB together, read where chosen (`AuxScheme::file`); under `engine/table/` because apps before 0.8.1 refuse a pack with files anywhere new. A pack without one: the setting says so (`AuxScheme::lacking`), typing has no 形 |
| A character's radical, strokes and parts (its card): Unihan's kRSUnicode and kTotalStrokes in `Unihan.zip`, each radical's character in `CJKRadicals.txt` (both Unicode 17.0.0, Unicode-3.0), the parts of `chaizi-jt.txt` as above, rime-stroke's orders for a character Unihan counts no strokes of, `lexicon/stroke-order.tsv`, this project's (7,838 characters' and parts' stroke orders as the mainland's 《现代汉语通用字笔顺规范》 gives them, each stroke by its shape in Unicode's CJK Strokes names (HZG 横折钩), its kind 1–5 following; first taken from cnchar's `stroke-order-jian.json`, theajack/cnchar, MIT, its notice in the file's head; cnchar's slips corrected in place, 皙 德 膝 …, and the shapes it writes alike told apart by the part a stroke is in: 横撇 / 横钩, 竖折 / 竖弯 …) | pinned files, SHA-256 checked; the stroke orders checked in | `youmo-dict charinfo` (the radical as the mainland writes it where the parts show it, 氵 扌 艹: `VARIANTS` in `dict/src/chars.rs`; `--cover`: how many of the characters handwriting knows have each, and readings; under 92% with the mainland's order or 94% with parts fails, as do over 650 without the order or 470 without parts, about 92.4% and 94.5% have them (8,397 characters, 640 and 461 without); the 通用规范汉字表 must have its 8,105; a character of the 通用规范汉字表 (Unihan's kTGH) handwriting lacks fails; an order whose strokes are not as many as Unihan's kTotalStrokes, or whose kinds are none of rime-stroke's orders of the character, fails unless its line says why: 范 骨 and the 艹 of 茔 荥 荦 荧 莹 萦, which Unihan counts as Taiwan's; a note with nothing to say why of fails too; a character with the order counts its strokes as it does), in the build (`compileCharInfo`) | `engine/charinfo.data` (`CharInfo::KIND`, version 3, each stroke a `StrokeShape`), read for a character's card (`CharInfo`): its stroke order the mainland's, for a character it lacks the stroke table's (`engine/stroke.data`) one order; its strokes counted as the order shown is; none, the card has no radical |
| 生僻字屏蔽's levels (`CharLevels`): Unihan's kTGH (《通用规范汉字表》's rank, 8,105 characters: 1–3500 一级, 3501–6500 二级, the rest 三级) in the same `Unihan.zip`, and the traditional characters of OpenCC's `TSCharacters.txt` (below); the rest by block: 其它表外字 the basic block and Extension A, 扩展区 Extension B and later | pinned files, as above: no new data | `compileCharLevels` (`youmo-dict charlevels`; a kTGH not the table's 8,105 ranked once each fails the build) | `engine/charlevels.data` (`DataFile` kind 6, ~27 KB) **in the APK, not the text pack**: the groups go with the app's version, and the user's choice (`pinyin/rarechars.txt`, groups and exceptions, not the table) follows a table changed. A change to the table is said in CHANGELOG |
| Traditional-to-simplified character tables: OpenCC's `TSCharacters.txt`, `STCharacters.txt` (Apache-2.0), verbatim from tag [ver.1.2.0](https://github.com/BYVoid/OpenCC/tree/ver.1.2.0/data/dictionary) (SHA-256 `ad870b4f…`, `9cedfb8b…`), the version fcitx's chttrans has | checked in | copied | `app/src/main/assets/learn/`, read by `Simplifier` for the learning record (the text before the cursor read simplified) |

Downloads go to `.gradle/engine-downloads` at the root (survives `clean`). The build also applies
`lexicon/remove.tsv`, `reject.tsv`, `apart.tsv`, `together.tsv`, `readings.tsv`, `misreadings.tsv`, `char-readings.tsv`, `tones.tsv`, `latin.words` and
`emoji.tsv` when compiling. The first four clean the model as released: n-grams (unigrams too) of a word in remove.tsv,
or in reject.tsv and in no dictionary, go, and so do those `apart.tsv` parts, but for what `together.tsv` keeps (a word or line of the two that does nothing fails the compile; `engine-data.sh` passes `--idle`, so a new model's are written to `out/idle.tsv` instead, to be taken out of the two lists once the app pins it); the backoff of each context that lost one
is weighed anew, so what may follow it still adds up to one. The code tables take their words from that pinyin.data, and
`remove.tsv`'s go from their own entries too (`table --remove`).

To ship new data: run the job, check its `report.txt` against the last release's numbers, publish the
files as a new release (public: the build downloads anonymously), update the tag and SHA-256 in
`EngineDataPlugin`, rebuild, run the evaluation (see [testing.md](testing.md)), and update the
numbers in README if they moved. Data releases still in use are never deleted.

A change to how `english-lm` counts (`EnglishVocabulary`'s words and slips, `EnglishCounts`,
`EnglishText`'s sentences) reaches the app only with the next `english-data` release. Before
publishing one, run `english-lm` on the same shards with the dict tool as at the last release and as
now; compare the two `pass one` lines (words, slips, and how many are under a tenth of their group's
commonest, held to another spelling) and the two models' words (their 1-grams); and run ime-eval's
`english` set on both compiled models. `EnglishVocabulary.CONTRACTION_SHARE` (1%), the least share of
its group's commonest that a spelling held to another must have (we'll beside well, wed beside we'd:
only where a contraction has a real word's letters, `EnglishDecoder.LIKE_CONTRACTIONS`), is not tuned
on FineWeb: it should drop slips such as we'l'l and keep words such as we'll. A possessive (user's) is
held to its group's commonest, as any other spelling.

### Models: int8, mapped in place, one onnxruntime

Decided by the owner (2026-10-15), for every model the app ships, the ones to come too:

- **int8 weights, dynamic, convolutions float.** A model ships with its weights in int8, quantized
  dynamically: onnxruntime's `quantize_dynamic`, per channel, `op_types_to_quantize` the matrix
  multiplications (Gemm written as MatMul), LSTM/GRU and embeddings (Gather), the activations
  quantized as each layer runs. The voice recognizer is sherpa-onnx's int8 export, made so (its
  encoder's 344 MatMulInteger, its 82 Conv float), with its decoder quantized the same way by us;
  the handwriting recognizers by the release's `quantize.py`; the sentence models are int8
  safetensors (a scale per output row, `MatrixKernel`), and their activations are quantized too (a
  scale per row, `quantize`) before each int8 product: the same bits on the JVM, in ime-eval and on
  every phone (`SentenceModel.load` without `unpack`; `unpack` is the tools' float copy, not the app's numbers).
  - **Convolutions are never quantized.** Measured: the handwriting image model with its
    convolutions int8 too ran 15.6 → 44.3 ms a character (onnxruntime's ConvInteger is a slow
    generic kernel that converts the activations to int8 and back at every layer, where the float
    convolution is its tuned one), to save 12 MB; the voice decoder's one Conv1d int8 made each
    step 0.111 → 0.129 ms where float convolution and int8 elsewhere made it 0.077 ms. Conv
    weights are a small part of a model; the matrices are its size and their time.
  - **Not static** (activation ranges calibrated beforehand, QLinearConv/QLinearMatMul): it needs
    calibration data that is like the real input, risks accuracy where it is not, and what it buys
    is speed on convolutions, measured nowhere yet. Worth trying only for a convolutional model, on
    a phone with int8 dot-product instructions, judged by that phone's numbers.
  - Before a release the int8 model is measured against its float one on its evaluation set, and
    the release's `manifest.txt` gives both: int8 cost nothing measurable so far (handwriting on
    CASIA: 91.44% → 91.43%, the models 121 → 43 MB). Another layer than a convolution stays float
    only where int8 of it was measured to cost accuracy or time, and the manifest says so.
- **Mapped from the file, never loaded.** A model or data file is stored uncompressed (in its
  pack, which is copied as files into the app's storage; in the APK `noCompress`) and memory-mapped
  where it lies, so its weights are clean file pages the system can
  drop and read again, not the app's heap. ORT models: the file mapped (`AppData.map`), the
  session made from those bytes with `session.use_ort_model_bytes_directly` and
  `session.use_ort_model_bytes_for_initializers`, and `session.disable_prepacking`, as prepacking
  copies weights to the heap (`OrtModel`, lib/sherpa-onnx's README); `.data` and `.safetensors`
  through `EngineBridge.asset`. Never read a model into a byte array. Checked with `dumpsys meminfo`:
  the model's size shows as a mapped file (`.apk mmap` for one in the APK, `Other mmap` for a pack's file under the app's files), not in the private columns.
- **One onnxruntime version** for the runtime the app links (`ortVersion` in
  `lib/handwriting/build.gradle.kts` and `lib/sherpa-onnx/src/main/cpp/cmake/onnxruntime-android-*.cmake`,
  which that build script checks pin the same archive: onnxruntime-libs' prebuilt), the converter
  that makes the ORT files
  (`convert_onnx_models_to_ort --optimization_style Fixed --target_platform arm`) and the quantizer.
  An ORT file loads only in a runtime at least as new as the one that wrote it. To move to another
  version: change the runtime's pins, convert every ORT model again with it, publish them as new
  releases, and measure each against the last on its set.

### Licences of what ships

Everything in the APK must be licensed for distribution. Before adding a corpus, a dictionary or a
pretrained model, read both its licence and its README/data card for use restrictions
("research only", non-commercial), and the training data of any model. LCCC is research-only: it is
an evaluation set in `lib/ime-eval`. It measures, and it helps choose parameters that ship: the
language model's mix weight (`engine-data.sh`'s score counts its chat and dialog sets) and
`Predictor.USER_WEIGHT`. No model or dictionary is trained on it. New third-party data gets an
entry in `app/licenses/libraries/` and in `CREDITS.md`.

The one exception is the voice packs' polish tagger: fine-tuned
from HFL's chinese-electra-180g-small-ex (Apache-2.0) on MagicData-RAMC's transcripts (CC BY-NC-ND 4.0),
RealTalk-CN (CC BY-NC-SA 4.0), CS2W (CC BY-SA 4.0, its sentences RAMC's) and text made from FineWeb-2
(voice pack v2, 0.6.0's; v3, retrained on licence-clean data, was withdrawn in 0.6.1's betas as worse).
Voice pack v4 and the enhanced pack (0.7.0) take F2-1000, trained from v2's tagger and distilled from
it, on AliMeeting's Train transcripts polished by Claude (CC BY-SA 4.0) and FineWeb-2 text, to read
Fun-ASR's punctuation.
So the voice pack is licensed apart from the app, for non-commercial use only (CC BY-NC-SA 4.0); the
APK and the text pack follow the rule above. It is disclosed on the licences page
(`VoiceFeature.credits`, `voice_tagger_credit`) and in `CREDITS.md`. KeSpeech
(non-commercial) and RAMC's test speakers only measure, and help choose checkpoints.

### `lexicon/`

The curated decisions: `add.tsv` (new words with readings), `reject.tsv` (never again),
`remove.tsv` (words of libime or of a code table that should not be there), `apart.tsv` (words the model is not to join), `together.tsv` (what of those was read and kept), `readings.tsv` (libime words read wrongly, and the right forms of removed ones it lacks),
`misreadings.tsv`, `char-readings.tsv` (a character's readings removed, added or weighed, one at a time), `tones.tsv` (words whose tones the downloaded lists get wrong), `latin.words` with `latin-case.tsv` (which of its words are names). See `lexicon/README.md` for how a candidate is judged and how a
batch is curated. A word in either list is never put before a curator again.

The others are read as the engine's data is compiled, so a change is in the next `:app:packTextPack`. `add.tsv` reaches it only
packed, as a `words-*` release. To try new words before one: pack them as `curated` in `engine-data.sh` does (over a
release's `candidates.tsv`; a word not in it goes in too), put the file in `.gradle/engine-downloads/` under the path
`WORDS` names, its SHA-256 in `WORDS`, and build; commit neither.
A test-signed pack is taken by Android's debug builds and the iOS simulator; HarmonyOS's library, a debug build's too, takes
one only when built with `YOUMO_OHOS_FEATURES=youmo-pack/test-key`, never given to users.

## Resource packs

Decided by the owner for 0.6.0: the APK carries no dictionary or
model. They are two packs the user imports on the 资源包 page (`PacksFragment`), from files picked
with the system's picker (several at once); the app keeps no network permission.
That page and the guide's (`PackPageFragment`) open the two download pages in the browser, one button each: GitHub's
releases and the 123pan share (`PackDownloads`, addresses in `Const`; HarmonyOS's home page: `PACK_PAGES` in
`common/Packs.ets`), so a user whom one does not reach has the other. Google Play's build offers neither: Play brings
its text pack. Change an address on both platforms (`PackDownloadScreenshotTest`, `Packs.test.ets` hold it).

| Pack | Holds (asset paths, `PackKind`) | Without it |
|---|---|---|
| `text` (文字包) | `engine/pinyin.data`, `english.data`, `sentence-model*`, `stroke.data`, `table/`, `handwriting/` | the keyboard is `PackGateView`: 需要导入文字包, a tap opens the page, its 切换输入法 button the system's keyboard picker |
| `voice` (语音包) | `voice/` (recognizer, hotwords from a words release of its own (`VoiceDataPlugin`, raised with `voice.version`), polish tagger; a silero v4 the app no longer reads, the APK's v6.3 in its place) | the microphone says 语音输入需要导入语音包 and a tap opens the page; the space's hold does nothing (it is not voice without the pack) |

The `voice` slot takes either of two packs, told apart by the manifest's `engine`: the basic one (format 1, no
`engine`, read as `xasr`) and the enhanced one (listing id `voice-fun`, `"pack": "voice"`, format 2, `"engine": "fun"`:
Fun-ASR-Nano's encoder `funasr-encoder-q8_0.gguf` and LLM `qwen3-0.6b-q4_k_m-trim20k.gguf`, with the same polish tagger
and a silero v4 the app does not read (the APK's v6.3 in its place); no hotwords; about 590 MB). `app/packs.properties` has `voice-fun.version`, `.format`, `.minVersion`;
its files come from `youmo.voiceFunModelDir` (as `youmo.voiceModelDir`, in ~/.gradle/gradle.properties), made by
`:app:packVoiceFunPack` into `app/build/packs/youmo-voice-enhanced-v<N>.youmopack` (the basic one: `youmo-voice-basic-v<N>`; the file names are not the ids, `AssetPacksPlugin.filePrefix`; builds up to 0.7.0 named them by the id, and uat.py and `releaseBundles` still find those). An APK before format 2 refuses it before
anything is replaced; across engines the import asks to replace, within one the versions are compared as before.
`VoiceEngine.load` reads the installed pack's engine and loads `Models.Xasr` (sherpa-onnx) or `Models.Fun` (`FunAsr`).

What stays in the APK (assets 6.7 MB of a 21 MB release APK in 0.6.0, some 2 MB more since 0.7.0's VAD; 0.6.0's text pack is 311 MB, the voice pack 185 MB: the release assets, 311,318,870 and 184,647,313 bytes, in decimal MB as `docs/faq.md` says them): what the
app reads with no pack or is small and belongs to no input method's data: `engine/emoji.data` (the emoji panel), `chaizi.data`, `auxcode.data` (自然码辅助码, 414 KB),
`charinfo.data` (a character's card), `opencc-s2tw.data` (traditional output), `learn/` (OpenCC's tables), the host's
`pkgdata` (punctuation, quick phrases, `charselectdata` for Unicode input), and since 0.7.0 silero VAD v6.3 (both voice packs'
engines: one copy, not one per pack). Moving them would gain under 9 MB and make the
emoji panel, symbols and Unicode input need the text pack too. The native libraries (onnxruntime 25 MB of them) are code, so
they stay: a pack carries no code.

- **Format.** A `.youmopack` is a zip, every entry STORED: `manifest.json` first (`PackManifest`: pack,
  version, format, signing key's name, each file's path, size, SHA-256), `manifest.sig` (64 bytes,
  Ed25519 over the manifest's bytes) second, then the files. The build writes the same bytes from the
  same inputs (entry order and times fixed) and a `.json` listing beside each pack. A release's text and basic voice packs have the
  same entries DEFLATED (`AssetPacksPlugin.smaller`, a quarter smaller): every app's import since 0.6.0 takes them, and writes them out STORED. A pack that an
  app carries (HarmonyOS, iPhone, Google Play) stays STORED.
- **Versions apart from the app** (`app/packs.properties`): a pack's `version` is raised when its content
  changes (`releaseBundles` fails a changed pack under the same version), `format` when the code can no
  longer read the older data, and the app's `minVersion` when it needs data only a newer pack has. The
  app refuses another format and says which pack and version it needs; a pack below `minVersion` stays
  installed but unused (需要更新到 vN), one above what the app knows says 需要更新应用.
  `format` is also raised when the older code would misread the newer data; the app then keeps reading the older
  format down to `text.minFormat`, so users need not fetch the pack anew (text format 2, 0.7.3: one order a character and
  characters past the BMP in `stroke.data`, which apps up to 0.7.2 would index by half a character).
  Data an older pack lacks and the app can do without is found by the pack's file list, not its version
  (text v2 added 五笔 98's two tables, minVersion stayed 1: `PackStore.hasWubi98`, `InputMethodCatalog.hasWubi98`; v4, 0.8.0, brought the new words of
  `words-202612`, the audited dictionary and one form an English word, in v3's format, so an older pack is read as before, without them; v5, 0.8.1, the 辅助码 tables: `PackStore.auxCodesLacking`, `table/stroke-words.data`, the single characters' reviewed readings and `words-202612-2`).
- **Signing.** Ed25519, `youmo-pack`'s own (`lib/engine-rs/pack`, RFC 8032 vectors); the build signs with the
  JDK's. The APK trusts the keys in `BuildConfig.PACK_KEYS`: `app/pack-keys/release.pub`'s, and the
  committed test key (`test-ed25519.pem`, `test.pub`) too only in the build types listed in
  `AssetPacksPlugin.TEST_KEY_BUILDS` (debug, which the tests run, and benchmark, debug-signed and never
  shipped); any other build type, release and any added later, trusts release.pub's only and fails to
  build without one (`AssetPacksPluginTest` holds release's to release.pub). Several keys may be listed, for a key change: old and new packs
  both load. The release key's private half is never in the repo: its path is `youmo.packKey` in
  local.properties (or `YOUMO_PACK_KEY`); without it `:app:packs` signs with the test key, which release
  builds refuse.
- **Android's licences page** (`LicensesFragment`): its data's rows are its own list, held to `credits.json`'s rows with no `only` by
  `test_licenses.py`; the libraries' are AboutLibraries'; the Rust crates' come with their texts, as MIT and BSD ask, from
  `licenses.py android`, which `:app:rustLicenses` writes to `raw/rust_licenses.json` (python3 and cargo in every app build). A desktop's
  package has the same as a file: `licenses.py <windows|windows-voice|macos|linux> <file>.txt [<target>]` (each desktop a row of `APPS`: its crates, and the
  folder of what else is linked in, as `win/licenses`); macOS's is in the settings app, `Contents/Resources/licenses.txt`. A crate without a licence text stops it, till its repository's is in
  `app/licenses/texts/`.
- **Taking out a 辅助码 table** (鹤形 or 虎码首末, should an author ask): `AuxScheme` (`stroke/aux_code.rs`), `AUX_SCHEMES`
  (`settings/src/table.rs`, then its export), `EngineDataPlugin.AUX_TABLES`, `EngineSettings` and `InputMethodSettings`
  with its strings, `InputMethods.ets`, `SettingsHome.swift`; the credits: `CREDITS.md`, `credits.json` with its test,
  `LicensesFragment` with its strings; the texts: docs/pinyin.md, docs/settings.md, docs/kb/settings.tsv, BUILDING.md
  (both languages), CHANGELOG, the setting's summary on each platform, uat PY-431 and ST-370. The text pack's version goes up, as a pack already installed keeps the table. A
  stored choice of a table taken out reads as 关, as any value unknown does (`AuxScheme::of`).
- **The iPhone app carries its text pack** (`:app:packTextIosPack`: the text pack's version and signature, without
  `handwriting/`, which iOS has none of, and without 魔然's codes, whose CC BY-NC-SA forbids the App Store's encryption;
  never released. A stored 魔然 reads as 关 there and stays stored, `settings_door::here`). It is in the app once, in the keyboard's bundle
  (`YoumoKeyboard.appex/pack/text.youmopack`), which the app reads too; `Shared.pack` is an imported one only where that is
  newer (`packNewer`) and opens (one whose head reads but nothing opens on is passed over for the process, said once; the app looks as it starts,
  `PackImport.look`, and an engine that failed on the user's words is tried on the pack alone before the pack is blamed), and one
  the app's own caught up with, or this app no longer reads, is deleted as the app starts, the app's own opened first. `ios/tools/build.sh` puts in what
  `TEXT_PACK` names; with none (the tests' build) the keyboard asks for an import.
- **The HarmonyOS app carries its text pack** (0.8.0; the very file Android's release has, `handwriting/` too): the HSP module
  `harmony/textpack`, installed with the app (`deliveryWithInstall`), its `rawfile/text.youmopack` stored, so that both processes map it
  in place at its offset in the .hsp and it is on the phone once (`SystemPacks.openOwn`; a `resfile` would be unpacked beside it).
  The data group's `text.youmopack` is an imported one, used only where that is newer than the app's (`Packs.ets` `lookForPack`,
  the versions compared by ffi-ohos's `standing`). An import not newer is refused. One no newer, damaged or too old for the app is deleted by the keyboard off its main
  thread, once its engine is open on the app's own and idle, and an import killed half way (`.part`) with it (`PackSession`, ffi-ohos's `sweep`: judged again with
  that file locked (`flock`; HarmonyOS lets an app lock no directory), which an import holds as it writes and renames; one it holds is left for the next field);
  one the engine still maps keeps its bytes until closed. A newer one the keyboard's engine does not open on is passed over, and the app's pages are told (`.unopened`, the keyboard's alone to write, and cleared once its engine is on that pack); one the app's own engine does not open on is passed over in that process (`packToUse`). One for a newer app stays, unused, as does one that cannot be read for now. Nothing of the learning is in
  either. Unlike iOS the app itself never deletes one as it starts: the user may type before opening it. The own pack
  being there does not stand in for the data group: told there is none, the keyboard asks again at each field, and a release opens no engine without it. `TEXT_PACK` names the pack for
  `harmony/tools/build-hap.sh`; a debug build may have none (its keyboard asks for an import), a release without one, or with one
  `pack-check.py` refuses (packs.properties' version, whole, the release key), fails, and `release-check.sh` wants the module in the .app.
- **The Windows installer** is `win/tools/package.sh` (NSIS, `win/setup/installer/youmo.nsi`): `stage-release.sh` builds the programs by `cargo xwin` and looks
  through them (no test key, no log in a release, no path of the machine, the one product and version: `named.py`), and the installer is packed from that folder, or from
  `STAGED`, one whose programs were signed since. `VOICE=real`, which a release and a beta want, links what `build-voice.sh` made: on the Mac with an onnxruntime kept in
  `dev/archive` and a converted silero, both taken by checksum; `ORT=new SILERO=new` makes them first, from pinned sources. For users it is built and signed on GitHub,
  `windows_signing.yml`, started by hand (`test-signing` from any branch, `release-signing` from main or a `v*` tag), on Linux with the same scripts: the
  recognizers, the programs, SignPath's signature on those (`win/signing/programs.xml`), the installer packed by NSIS built from its source (`nsis.sh`: Ubuntu's is older),
  and the signature on that (`installer.xml`); `win/signing/check.sh` holds both to the certificate kept beside it for the policy (`release-signing.pem`, the root of SignPath Foundation's, to be changed if SignPath changes its CA; `test-signing.pem`, our test certificate). The two .xml are copies of what SignPath has: a program added to the package is added to
  `programs.xml`, to the workflow's `PROGRAMS` and at SignPath. SignPath takes only what GitHub's runners made of the commit, so nothing built is cached or fetched there, and no package with the
  text pack is signed. Needed on a Mac: `cargo-xwin`, the NDK (`llvm-rc`), CMake, and `brew install makensis`.
- **The macOS installer** is `mac/tools/package.sh` (`--test <n>` for a test's, `--beta <n>` for a beta's, which is made as a release is; `mac/tools/version.sh` has the numbers, a beta's above the tests' and below the release's): a product
  archive with one package, which lays the two apps in `/Library/Application Support/Youmo/new`, never where they go, as
  Installer.app writes file by file and macOS drops an input method whose app is gone for a moment. `mac/Installer/postinstall` puts them in their
  places by `place` (all of it flushed to the disk first, then `renamex_np`'s swap), the settings program first, back again where the second fails, and then has
  the settings program tell macOS (`youmo-settings register`, as the user at the screen). macOS starts no input method that was not there as the login began, though it can be turned on and
  chosen, and all that is typed with it is lost: postinstall writes on the app which logins there are as it first comes (`io.github.sraw.youmo.first`, an attribute an update keeps; the logins are
  utmpx's, by user and time, asked of `youmo-settings logins`), and the settings program's first page says to log out while its own login is one of them. Logins are
  compared, not clocks, which may be set right in between; where it cannot be told, the page says what to do if nothing is typed and bars nothing. `TISEnableInputSource` only has macOS ask the user, over System Settings, and
  tells nothing of the answer; after a no it asks again only once System Settings was closed, so the way by hand stays on the page. Neither app is relocatable: Installer.app would
  else update whichever copy macOS knows by that bundle id. It goes to `/Library` alone; in the user's folder macOS ends an input method while a program is
  at a password field. `check-package.py` unpacks each one made, with no installing (files, owners, modes, arm64 alone, least macOS, hardened runtime,
  signatures, no test key, no path of the machine, no name of the account's or a certificate's), and `test_package.py` holds each check to a bad sample.
  `package.sh` wants `--try <text pack>` or `--untried`; with the first, `try-package.py` has to pass before the package has its own name, which an untried one never has (`-untried`): in a clone of a clean virtual Mac (tart's; `YOUMO_VM` has its key and
  password) it installs as docs/macos.md says, logs out and in, imports the pack in the settings window, turns the input method on, allows it and types nihao in
  TextEdit and Notes, by the screen, the mouse and the keys (Vision reads the screen), finds no error of ours in the system's log, then deletes the clone: four minutes. The self-tests type on
  fields of their own and passed a package that typed no Chinese in a real one.
  Ad hoc by default; `--sign` signs each program from the inside out with the Developer ID identities, keeping its entitlements, and `check-package.py` wants every Mach-O with that
  signature, the hardened runtime and a timestamp, and the microphone's entitlement on what listens alone. `--notarise <package>` is a step of its own, for the very file that was
  tried: to Apple, its ticket stapled, asked of Gatekeeper; refused, it says Apple's reasons and leaves the file alone. Identities, notarytool's profile and its keychain come from arguments or
  the environment, and no name is printed. The payload is the same bytes for the same tree; the archive around it has the time it was made.
- **The App Store's build** is `ios/tools/release.sh`: pack, data and engine made, an archive in Release without the tests'
  hooks, then `release-check.py` on it (arm64 for iOS alone, the iPhone alone as device (`TARGETED_DEVICE_FAMILY` 1 on the app and
  keyboard targets: xcodegen's preset sets "1,2" per target, over the project's), version, icon, both privacy manifests against the symbols used and
  with Apple's reasons, one pack, whole, of packs.properties' version and signed with the release key, no test code, no network
  symbol, no path of the machine, sizes); on the exported .ipa too, with its signature, certificate, team, profiles
  and entitlements. `sign` and `upload` take the team and
  the API key from a file the user names, both private to their owner; `sign` wants HEAD tagged
  `ios-v<x.y.z>-<build>`, signs with the Apple Distribution certificate beside that file, in a keychain of the run, and the
  profiles kept on this Mac (`profiles` makes them), asking nothing of Apple; `validate` has Apple check that .ipa, `upload` sends only
  the one `sign` made at this commit for this tag, the tag on origin. An export given the account's key leaves an upload awaiting its file in App Store Connect. The version is Versions.kt's, which a tag has to agree with
  (`ios/tools/version.sh`), the build number its version code and `BUILD`. `ios/tools/test_release.py` holds each check to a bad sample.
  The app's Info.plist carries `YoumoICPNumber` (关于's 「ICP备案号：…」, linking beian.miit.gov.cn, shown once set) and
  `YoumoPrivacyPolicyURL` (关于's 隐私政策 when an https address, else PRIVACY.md), both empty in the repository; `YoumoSourceTag`, that tag,
  is where 关于's 源代码 leads (the LGPL's source of this very build). `ios/EULA.txt` is the App Store's custom licence agreement
  (App Store Connect takes plain text): Apple's minimum terms, and the LGPL parts under the LGPL alone; its 【…】 are filled in there, not here.
  ClearURLs' rules (LGPL-3.0) are not in the package: `clipboard_clear_urls` on iOS goes by a short table of our own (`kept/src/trackers.json`,
  read by `youmo_kept::trackers`), not made from theirs; `release-check.py` refuses a package with theirs in it.
- **Import** (`youmo-pack`'s `Shelf` in Rust, the app's through engine-binding's `RustPackShelf`; a zip that ends early, compressed or not, is a damaged file (BadFile, 「请重新下载」 on every platform), a directory entry holding bytes is refused (BadFile), a file the manifest does not list is refused unnamed (`?`, shown as `pack_unlisted_file`), and a pack mapped in place (iOS, HarmonyOS) whose local headers disagree with its central directory, whose entries overlap or repeat a name, or whose data runs into the directory does not open; where the engine library does not load, `PackStore` holds `UnloadedShelf` (`PackStore.unloaded`): every pack, voice too, reads as missing and an import is refused as `engine_unavailable_here`, and the keyboard shows the engine's failure, not the import gate; `PackStore`/`PackImports` in the app; iOS's import reads a pack through with `checkPack` before renaming it into place, refusing one not a text pack, no newer than the app's own, too big for the free space or older than the installed one before anything is written, and its keyboard checks the installed pack's signature again at every open; only the iOS simulator's library, built with the `test-key` feature, trusts the committed test key, so a pack signed with it (`:app:packs` without the release key) is refused on an iPhone, debug builds included; unlike Android, which asks, iOS refuses a pack older than the installed one, having no dialog for it yet): the manifest's signature is
  checked first, then each file is copied into a new generation directory while its size and SHA-256 are
  checked, after a free-space check against the manifest's sizes; only when all are right is the
  `current` pointer swapped atomically (rename; the pack's directory fsynced after each rename, so a power cut keeps them). A pack already there at that version (the same
  manifest) is not copied again if its files in use, read through then (the import's progress
  telling the read), still are it; else (one changed, gone, or not readable now) it is copied anew. An older version over a newer one is asked first (060-pending-decisions): `PackStore.import` reads the manifest's head and calls
  `replace` before copying; yes imports it (a pack gone wrong taken back), the result saying
  已用 vX 替换了更新的 vN; no (or Back) imports nothing, `ImportResult.KeptNewer`, saying 保留了更新的 vN，没有导入 vX; the question
  stays pending while the page is closed or turned. One this app cannot use (`Shelf.usable`: another format, or below
  `minVersion`) is not asked about: refused as `Refusal.Incompatible` at once, as the import would after a yes (UAT 0.6.1).
  The debug `PackImportProvider` does not ask: it replaces. The generation replaced is deleted only once the host is up
  on the new one (`HostDaemon.restartIfRunning` waits for it, and for a host still starting before
  restarting it: that one may have read the old files), then `Shelf.sweep`; a host still starting
  after 10 s (before or after the restart) is not known to have left them: not deleted then, left
  for the next start's load. A killed import leaves the old pack in use; the next start deletes what is not `current`.
  On HarmonyOS the App imports and the keyboard sweeps, two processes: an import marks its staging till `current` names
  it, and a sweep deletes nothing while a mark younger than 30 minutes is there. `current` unreadable for any reason but
  not being there is an error, not "no pack". With none, a sweep clears all (a first import killed). An import finding the same pack already installed but its files not
  readable through logs why it copies anew (`pack import: … not used: …`).
  What fails after the copy (the restart, the state told) is logged: the import stands, counted.
  The user's file is never deleted; the results say they may delete it.
  HarmonyOS asks the same question, in its own dialog (`packReplacing`, ffi-ohos `packs::replacing`), and refuses only
  what is no newer than the pack the app carries. It maps the one file in place, so there is no generation to copy anew:
  `verifyPacks` reads both packs through when `shelf::verify_due` says (Android's rule: once after an import, then every 30
  days while charging) and marks one gone wrong beside it, by its stamp, which `packState` and `SystemPacks.check` read in both
  processes. The picker takes two; `packKind` sends each to its own import by its signed manifest, not by the button.
- **Which phone may have the enhanced pack** is `youmo-pack`'s `engine_refusal` (the CPU's missing instructions, then 5 GiB
  of memory), asked before a byte is copied: Android's `DeviceEngineSupport`, HarmonyOS's `this_phone`. Unreadable memory
  refuses nobody. Tested in the pack crate and ffi-ohos's `voice`.
- **How old the data is** (`settings/src/data_age.rs`): over half a year by the day in the release tags, by the commit's
  time where no tag has one; the home page then says so. Android has the tags from BuildConfig; HarmonyOS's
  `entry/hvigorfile.ts` reads them, with the commit, out of `EngineDataPlugin.kt` into BuildProfile, so a pin renamed
  there fails its build.
- **Storage.** Device-protected (`createDeviceProtectedStorageContext().filesDir/packs`), so Direct Boot
  reads it before the first unlock, and an upgrade keeps it. Excluded from cloud and key/value backup
  (over 25 MB); a device transfer carries it. Loading checks the signature and each file's size, not
  every hash (that would read hundreds of MB at each start); a size not the manifest's is
  `PackStatus.Damaged`. Each generation is read through (`Shelf.verify`) when due
  (`Shelf.due`): at the first start after its import (the import's own check was of the bytes as
  they were written), then once its last read is 30 days old (or in the future by more than a day: the
  clock set back). A read found intact writes `verified` (the time) into the generation. Thirty
  seconds after the start a thread of the lowest priority does what is due
  (`PackStore.verifyInBackground`); the 30-day one waits for the phone to be charging
  (`BatteryManager.isCharging`, looked at every 15 minutes while the process lives; no JobScheduler:
  the process is there whenever the keyboard is). One changed or gone is `PackStatus.Damaged`: a
  `damaged` file written into its generation, so every later start reads it so at once, not used
  till imported again (the gate: 文字包已损坏，请重新导入; the page's row: vN 已损坏，请重新导入;
  voice input's tip the same). A file that cannot be read for another reason (an I/O error; one
  there that cannot be opened now, no descriptor left or not readable, though Java says
  FileNotFoundException for it too) is logged, nothing marked: read again at the next due. When the host fails on the text pack (an engine
  that cannot load its data, `EngineBridge.unloadable`; the host's start throwing, `KotlinHost`), the
  text pack is read through there and then (`PackStore.verifyAfterFailure`, once a generation a
  process, and not for one read through in the last 10 minutes or since the process started: a
  crash loop does not read hundreds of MB at each start): damaged, the keyboard says so, the host is restarted (from a thread of its own: not the host's,
  which restartIfRunning would wait for) so the engines loaded off the damaged files go, and the next start's gate is up instead of the same
  failure, or the same crash, at each start. Voice input's failures are not hooked so (its own tip).
  JVM tests do not start the background pass (`youmo.packs.verify=off`); PacksUatTest runs its pass.
- **Reading** (`AppData`): every asset path the engine, handwriting and voice open goes through it, to
  the pack's file if a pack owns the path, else to the APK's asset; `.data`, `.safetensors` and `.ort`
  are memory-mapped from the file. When a pack changes, `PackStore.state` bumps a generation and the
  service makes the keyboard and engine anew.
- **Tests.** JVM tests use `TestShelves` (a shelf of tiny test-key packs on the app's Rust shelf, `PackStore.useShelf`;
  `KeyboardHarness` installs both; the text pack has the build's pinyin and tables linked in, which the Rust engine
  `EngineBridge` makes maps), and engine-data tests read the build's generated directories as before. Devices: the debug build's `PackImportProvider` (shell or root only) takes `content write` +
  `content call import`, as `uat/tools/uat.py packs` and CI's emulator job do; a release UAT imports
  through the picker.

## What an import takes

Every import is held to limits, so a crafted or mistaken file cannot fill the disk, the memory, or make
each later use slow. Where each number is and why:

| Import | Bytes | Entries | Where | Why that number |
|---|---|---|---|---|
| Theme 4.0 pack (`.theme`) | 32 MB a file, 64 MB in all, `theme.xml` 1 MB, 256 attributes an element (`xml::MAX_ATTRIBUTES`), 20,000 selectors (`reader::MAX_SELECTORS`; the most of a real theme is 149), scene sets a board is asked in × state sets × key selectors 1,000,000 (`blank_keys::MAX_WORK`; of a real one 176), icons 64 KB, PNG/WebP icons 128 KB and 256 px a side, stickers 256 KB and 512 px, effects 128 KB, previews 512 KB, key images 2 MB, a pet's sheet 512 KB and 2048 px a side, its frames 256 px | 300 entries, 16 layouts, 100 packs, 120 stickers, a pet's 24 frames a state and 96 in all | `ThemeAssetLimits`; the PNG/WebP icons' and stickers' from `RasterIcon`, the pet's from `PetLimits` (keyboard-scene) and the engine's `pet/limits.rs` | the app's own format: generous for real themes, small enough to unpack on a phone |
| Theme 3.0 zip | as the pack's | overrides `Keys.MAX_OVERRIDES` | `ThemeAssetLimits` | the same unpacking path (`ThemeFilesManager.openTheme`) |
| Another input method's skin | archive 64 MB, 32 MB a file, 128 MB in all, ratio 200; the pictures its keys and backgrounds are drawn with two of the largest, 25 million pixels (`MAX_HELD_PIXELS`; the most of a real skin is 2 million); a YAML alias where it goes 64 levels (`yaml::MAX_DEPTH`), Rime references put together 1,024 (`RimeCompose.MAX_LEVELS`; a real theme 9); a Baidu key name 128 characters; 64 themes of a FlorisBoard extension | 5000 entries | `skin::limits` (the scene crate); 60 s to convert (`SkinImport.maxMillis`, the app; a minute in `youmo-themes`, the others) | others' formats carry many small images; the converted pack then passes the pack's limits: `SkinTheme` allots the pack's 300 entries and 64 MB to the theme, preview, pictures, faces, font and sounds first, then icons (256 px, 128 KB each, `RasterIcon`), pressed icons, last stickers (256 px, 120 at most); what does not fit is noted. A Sogou sealed container is decrypted and inflated within the same 128 MB (`sogou_container::open`), past it refused as too big; a skin crafted to spin is stopped by the time |
| Custom layout (`.layout`, 外观 → 布局) | 128 KB, as picked and again in UTF-8, read in no further; a charset of `text::picked`'s | 100 layouts, a restore included (the phone's kept first); a restore's each held to the same, its file name its id, the non-strict check (reads, `min-app`), a family the list shows, no app id or key-name prefix | `CustomLayoutFiles` (ime-core `input/layout/`) | one XML file, read whole into `LayoutCheck` (no DOCTYPE); the name on the phone comes only from the id (`[a-z0-9-]`), never the picker's, so no path from the file. The theme pack's per-layout and pack count limits |
| Resource pack | each file the signed manifest's size; free space checked first | the manifest's files | `Shelf` (`youmo-pack`) | signed: the manifest is the limit |
| Whole backup zip (0.7.1 and before) | not past the free space, the zip's own copy counted | 100,000 entries (files and folders), by the central directory before anything is unpacked, and again entry by entry as they are | `UserDataManager.extractWithinRoom`, `MAX_BACKUP_ENTRIES` | the user's own file; a phone's backup is a few thousand files, and a zip of millions of empty folders fills no disk but takes minutes and inodes. The stream is copied first (a picker's stream cannot seek), only if its first four bytes are a zip's (`PK\3\4`, or an empty zip's `PK\5\6`), at most 2 GB (`MAX_BACKUP_BYTES`) and half the free space (what it unpacks to takes as much again); the count is read off the end record (`ZipEnd`, zip64's past 65,535 entries, never the central directory itself, which `ZipFile` loaded whole: a malicious one ran out of memory), and a file with no end record that holds together is no backup; the entry-by-entry count stays, as an end record may say fewer than the zip has. A copy left by a restore killed midway (`*.restore.zip`, an hour old) goes at the next |
| Backup (`.youmobackup`) | the file 2 GB, unpacked 2 GB, an entry 1 GB and 200 times its packed size (counted as unpacked, stopped within 64 MB past it; the writer stores a file that packs tighter); each volume's share and 64 MB within its free space. The manifest, settings, input methods and favourites 4 MB each, the learning 64 MB (past it left out of the backup and said, the rest backed up), a text file 16 MB (quick phrases 64 MB in all), a page of options (`punctuation.conf`, `chttrans.conf`) 64 KB, a theme as the pack's, a layout 128 KB | 50,000 files and folders, their names 4 MB in all, the local headers and the central directory one and the same list | `youmo-backup`'s `limits` and `checks` | 0.7.1's own 2 GB, so what it could back up still goes; streamed, so an iPhone's memory holds. A zip past a limit is refused whole, an item past its own skipped alone and told |
| Learning backup (`.fxlb`) | 64 MB | — | `LearningRestore.MAX_BACKUP` | |
| Dictionary to the base lexicon | `.scel` 32 MB, `.dict` 64 MB, text 512 MB, refused as it is copied into the cache; a `.scel` read as text 128 MB (`scel::MAX_LINES_BYTES`), a reading of 64 syllables; one kept, as a restore may bring it, 1 GB unpacked (`MAX_KEPT_TEXT`), a line past 12,288 bytes (`MAX_KEPT_LINE`) skipped | 4 million words, 4096 a line; a `.scel` 1 million | `PinyinDictManager.maxImported`, `DictionaryCompiler.MAX_WORDS` | the size of the largest real word lists; a `.scel` and a `.dict` are mapped, not read in (only a compressed `.dict` is unpacked into memory, at most 128 MB, `zstd::MAX_OUTPUT`), text is streamed and capped for the cache alone; the compile's own memory is bounded (engine.md) |
| Dictionary to the user's words | `.txt` 8 MB, `.scel` 32 MB | 100,000 words | `import_files::kt`, `PinyinDictionaryFragment` | |
| Quick phrases (`.mb`) | 8 MB | an import fills the list to 5000 (`QuickPhraseManager.MAX_ENTRIES`; adding by hand is not limited); a line 5000 characters, a key 30 | `readImported`, `QuickPhraseBook` | each use and each change rewrites the whole list |
| Custom phrases | 8 MB | an import fills the list to 5000 (`phrase::MAX_PHRASES`; adding by hand is not limited) | `readImported` | the list is written whole at each save, read at each start |
| Common words | 8 MB | 2000 | `CommonWords.MAX_WORDS` | |
| 双拼 scheme (`.youmosp`) | 64 KB | 2,000 lines; 20 schemes | `scheme_file`, `own_schemes` (core) | a scheme is a page of text |
| 辅助码 table | 8 MB | 200,000 lines | `aux_code` (core) | a table of every character in Unicode is under both |
| 语音写法 | 8 MB (`readImported`) | 500 rules | `MAX_RULES` (voice `writing.rs`) | |
| A theme's key sounds | 100 KB and one second each, 8 MB decoded in all | 16 sounds, 64 files | `sound_file` (scene) | kept decoded while the theme is used |
| A theme's animated picture | 4 MB, 720 px a side | 300 frames, none under 50 ms | `animated_webp` (scene) | decoded frame by frame while it shows |

HarmonyOS and iPhone import through the Rust crates (`youmo-themes`, `youmo-backup`, `youmo-pack`, `core`), whose limits are the same
numbers: a limit changed in one place is changed in the other.

What an import leaves out past a count limit is said in its toast (`import_over_limit`).

## Native code

The fcitx host ([host.md](host.md)) and the input engine are Rust's (`lib/engine-rs`, [rust-engine.md](rust-engine.md#the-crate)):
cargo-ndk builds `libyoumo_engine_ffi.so` (the core and its `kernel`) for each built ABI, which JNA's
`libjnidispatch.so` loads; the kernel's int8 products go by SDOT where AT_HWCAP has dotprod or the profile's self-test passed, else
NEON's MLAL or the scalar loop, all giving the same bits (its x86-64 loops are the desktop's: the app's
profile says `PORTABLE` there). The two add 3.58 MB to the arm64 release APK
(27.6 → 31.2 MB at P5). `check<Variant>EngineLibs`, before each assemble, fails an APK that lacks either for an ABI, with no
engine to fall back to, or any of whose libraries has a `PT_LOAD` aligned below 16 KB (read from the ELF headers).
`lib/handwriting` builds `libyoumo-handwriting` (linked to onnxruntime, loaded only when
handwriting is used) and `libyoumo-cpu` (`cpu.cpp`, and `sdot.cpp` alone with `+dotprod`: the cores decoding is pinned
to, and whether SDOT runs here; no onnxruntime). `lib/sherpa-onnx` builds the recognizer (its models are the voice pack's).
The APK's `.so` files are those, the Rust engine's two, onnxruntime's and `libc++_shared`. Host tests for native helpers:
`lib/sherpa-onnx/host-test.sh` (CI runs it). `lib/funasr` builds the enhanced voice pack's runtime, arm64 only:
`libfunasr-jni`, `libllama`, `libggml`, `libggml-base` at plain armv8-a (so a phone without dotprod loads them and
`FunAsr.cpuMissing()` says so, no SIGILL) and two ggml CPU backends chosen at open from the app's native library directory
(`armv8.2_2`: dotprod and fp16; `armv8.6_1`: i8mm too), both with Arm's KleidiAI kernels for the encoder's Q8_0
(the build fails if either has an SVE or SME instruction); each open logs `fun cpu:` (`FunAsr.cpuInfo`, fa.h's
`fa_cpu_info`: the hwcaps the variants and kernels tell apart (`none` on a core with none of them), the variant library loaded, its ggml features, the
encoder's repack buffer `CPU_KLEIDIAI` or `CPU_REPACK`), which the exported log's header repeats; llama.cpp and KleidiAI are downloaded at pinned versions, SHA-256 checked (lib/funasr README). Its host tests: `lib/funasr/host-test.sh` (CI), `host-golden.sh` (with the model, local).

When adding a method to `HostApi`, read the Kotlin incremental compilation
trap in [pitfalls.md](pitfalls.md#kotlin-ic-and-interface-delegation) before building an APK.

## Versions and releases

- What reads a crash report is made with the package and never again, as another build's addresses are others:
  `tools/keep-release.sh` puts both, with the commit and SHA-256s, in `releases/<platform>-<version>-<build>/` (git-ignored;
  `YOUMO_RELEASES` elsewhere; an unsigned package's name ends in `-unsigned`, and another signed package of the same build
  leaves the first beside it as `.1`) at the end of `assembleRelease`, `releaseBundles`, `bundlePlay` and both `release.sh`, and
  fails naming what is missing. Android's is the APK without packs, the one the release uploads; its
  SHA256SUMS is not the release's SHA256SUMS.txt. The Rust release profile carries line tables for it (`debug = "line-tables-only"`); every
  package's libraries are stripped of them.
- No package names a directory of the machine it was built on: rustc and clang are told other names (`no_paths` of
  `tools/rust.sh`, `builtPathNames` in build-logic) and each release's check looks in every file for the home directory, on
  Android for the directories built from as well (on CI for those alone: the prebuilt onnxruntime names GitHub's home).

- The version name comes only from `v*` tags, lightweight or annotated (`git describe --tags`; a
  release is tagged with `git tag -a`): `0.1.0` at `v0.1.0`, `0.1.0-5-gabc1234` five commits later,
  `Versions.baseVersionName` marked `-untagged` (`0.1.0-untagged`) with no tag, as a source archive
  or a fork without the tags builds: never the name of a release.
- `versionCode = baseVersionCode × 10 + ABI id`, and `baseVersionCode` follows from
  `Versions.baseVersionName` (`versionCodeOf`: 12 at 0.1.0, 1 more a patch, 100 a minor, 10,000 a
  major; minor and patch below 100). Raise `baseVersionName` for each release, then
  `harmony/tools/version.sh write`: HarmonyOS's `app.json5` holds its own copy, `baseVersionCode × 10 +` the upload
  (0 to 9; `write <n>` before the same version goes up again), and `VersionsTest` and `build-hap.sh` fail where it says
  another version. The iPhone's is computed (`ios/tools/version.sh`).
- A release: bump versions (and a pack's `version` in `app/packs.properties` if its content
  changed) → commit → `git tag -a vX.Y.Z` → `./gradlew :app:releaseBundles` (arm64-v8a, the default)
  with the APK signed with the release key (kept outside the repo; `signKeyFile`/`signKeyAlias`/`signKeyPwd` in
  `~/.gradle/gradle.properties` or `SIGN_KEY_*` env; unsigned if absent) and the packs with the pack
  key (`youmo.packKey`, below) → install over the last
  release and type on it, on Android 10 too (the AVD `youmo29`, testing.md: a misreading's hint, the 快速输入 page with an entry) → import the voice pack on a device and run the two voice device tests, `VoiceEngineTest` and `VoicePolisherTest` (`input.voice`, androidTest; also after the voice models change: CI runs `VoiceEngineTest` on the last released voice pack only, never on one not yet released) → GitHub release with the APK, every pack, changed or not (since 0.8.1 no zip has the APK and packs together, so a new user finds the packs only there; `release-packs.json` says
  which changed), HarmonyOS's package unsigned in a zip (`youmo-harmony-<version>-<code>-unsigned.zip`; the store's is the signed one), `youmo-kb-v<x.y.z>.json` and its `.sha256` (the QQ group bot's knowledge, which `releaseBundles` makes with `docs/kb/tools/build_kb.py` at a release's tag only, never a pre-release's: docs/kb/README.md) and `SHA256SUMS.txt`, notes in Chinese
  and English saying which packs are new → copy `app/build/release-bundles/release-packs.json` to
  `app/packs-released.json` and commit it: the next release compares with it. `releaseBundles`
  fails with no such listing (`app/packs-released.json`, or `-PpreviousPacks=<file>`), unless
  given `-PfirstPackRelease` (the first release with packs, 0.6.0), which fails if there is one.
  It also writes nothing for an APK that is unsigned (`*-unsigned.apk`: no release key), profileable
  (`-PbuildProfileable`), or not built at a release's or pre-release's tag (`0.6.0-5-gabc1234`, `-untagged`),
  nor for a pack whose version goes back from the listing's (`AssetPacksPlugin.writeBundles`).
  A pack's content is its format and its files (`contentSha256`, the app's `PackManifest` and the
  plugin alike): either changed under the same `version` fails the task.
- Test builds between releases go up as **draft** releases (the repository is public) and are
  deleted once a release supersedes them. Data releases are public and stay.
- Package `io.github.sraw.youmo` (debug: `.debug` suffix), installable beside upstream Fcitx5.

## CI (`.github/workflows`)

| Workflow | When | Runs |
|---|---|---|
| `unit_test.yml` | push, PR | eight jobs side by side, none waiting for another (setup in `.github/actions/setup-build`): `core` (`verifyCore`: `:lib:ime-core:check`, dict-tool tests, eval's UAT tests compiled, build-logic tests, detekt, the Rust engine's bindings' tests, `:lib:engine-binding:check`; Kover reports; sherpa-onnx's and Fun-ASR's host tests; rustfmt, clippy, HarmonyOS's binding linted; the Python tools' tests), `rust` (`cargo test` over `lib/engine-rs`, the longest of what `core` was), `web` (`verifyScene`: `:lib:keyboard-scene:check`, the makers' engine; then the web makers' node and browser tests) and `app`, a matrix of SDK 35 in two shards (`:app:testDebugUnitTest -PtestShard=1/2` and `2/2`, the second with lint and the Play build compiled, `verifyPlay`; one Gradle and Robolectric cache, which the second saves; no app coverage, which is `:app:koverLogDebug`'s locally) and SDK 29 (each `-PskipExhaustive`, two test JVMs at once), test failures annotated (the setup's `rust: host` gives every job that builds the binding for the runner `rust-toolchain.toml`'s Rust and a cargo cache of its own, `rust: android` adds the Android targets and cargo-ndk for the jobs that make an APK); and `uat` (`:lib:ime-eval:uatTest`: the UAT cases on the engine with the app's data, its results uploaded as `unit-test-report-uat`); and `rust-arm64` (ubuntu-24.04-arm: clippy over the workspace as aarch64 compiles it, the kernel's and the binding's tests, failing on a runner without SDOT rather than leaving it untested) |
| `key_marks.yml` | push, PR changing the keys' marks or drawing (its `paths`, the Rust scene's sources, its binding and lib/keyboard-scene's commonMain among them: yield rules, scene layout); Tue 03:37; on demand | `KeyMarksEverywhereUatTest` alone at SDK 35 and 29, which the app jobs above leave out (half their time) |
| `pull_request.yml` | PR | `assembleRelease` and `packTextPack` on Ubuntu (the APK unsigned, the packs with the test key; the Rust engine's .so built by cargo-ndk), and the Play build's Kotlin compiled (`verifyPlay`) |
| `dependency_audit.yml` | Wed 05:23; on demand | `cargo audit` on both Cargo.lock files: a crate with a published vulnerability fails it; Gradle's libraries, onnxruntime and llama.cpp are not covered |
| `engine_downloads.yml` | push to main changing `EngineDataPlugin.kt`, `VoiceDataPlugin.kt` (the APK's VAD, in `downloadEngineData` and the engine cache), `HandwritingDataPlugin.kt`, `lib/handwriting/build.gradle.kts` or the workflow; Mon/Thu 04:41; on demand | the engine data's download tasks alone (the handwriting models and onnxruntime too, a cache of their own), saving the `engine-downloads-*` cache a new pull request's build reads |
| `emulator_test.yml` | weekly, and PRs labelled `emulator` | instrumented tests (`HostTest`, `SoftKeyboardTest` …) on API 35 and API 29 (minSdk) emulators, the text pack (`:app:packTextPack`) imported first through `PackImportProvider`; then `VoiceEngineTest` on a fresh emulator with the last release's basic voice pack alone (`app/packs-released.json`, cached by its SHA-256). `VoicePolisherTest` stays local for now (it could join that run), and a voice pack not yet released, which CI cannot build (`youmo.voiceModelDir`), is tested locally only |
| `swift_replay.yml` | PR changing the Swift binding or the replay; push to main changing anything the replay reads | youmo-replay's cases through the Swift binding on macOS (`ios/tools/replay.sh`); neither the app nor its keyboard is compiled |
| `pages.yml` | push to main changing the web makers, the engine they use or the format pages | the web makers to GitHub Pages, once their own test passes |
| `download_badge.yml` | every six hours; a release published | the app releases' APK downloads counted, for the README's badge |
