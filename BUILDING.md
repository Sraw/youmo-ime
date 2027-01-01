# 构建与开发 · Building and development

[中文](#构建与开发) · [English](#building-and-development) · [返回 README](README.md)

---

## 构建与开发

### 需要

- Android SDK Platform 36 与 Build-Tools 36.1.0；
- Android NDK 30.0.16248370 与 CMake 3.31.6（编手写识别和语音识别的原生库：onnxruntime 的 JNI、读处理器信息和自检 SDOT 的 youmo-cpu、sherpa-onnx）；
- Rust：装 [rustup](https://rustup.rs)，版本由 [rust-toolchain.toml](lib/engine-rs/rust-toolchain.toml) 钉住，再 `rustup target add aarch64-linux-android`（在 `lib/engine-rs` 里跑）和 `cargo install cargo-ndk`（只跑单元测试不用这两样）；
- python3（列出 Rust 库的许可，每次编应用和跑应用的单元测试都要）。

第一次构建要联网：除了 Gradle 的依赖和下面的数据，cargo 还会取整个 Rust 工作区的库，包括安卓用不到的；取过之后不用。

仓库没有子模块。

版本以 [Versions.kt](build-logic/convention/src/main/kotlin/Versions.kt) 为准。

### 构建

```shell
git clone https://github.com/Sraw/youmo-ime.git
cd youmo-ime
./gradlew :app:assembleDebug :app:packs
```

`:app:packs` 也做语音包，要在 `~/.gradle/gradle.properties` 里写 `youmo.voiceModelDir`（本机放语音模型的目录，绝对路径或 `~/` 开头）；没有它就只做文字包：`./gradlew :app:packTextPack`（导入时用 `uat.py packs --no-voice`）。
增强语音包（Fun-ASR-Nano，`youmo-voice-enhanced-v<N>.youmopack`，约 590 MB，导入后替换语音包）另用 `./gradlew :app:packVoiceFunPack`，要 `youmo.voiceFunModelDir`（同样写在 `~/.gradle/gradle.properties` 或用 `-P` 给）；`:app:packs` 不做它，`:app:releaseBundles` 要它。增强语音的运行库只编进 arm64 的安装包。

只有一个安装包，不申请网络权限，录音权限在第一次用语音输入时才问。词典和模型不在安装包里（只有两种语音共用的 silero VAD 随安装包），而在两个**资源包**里：
`app/build/packs/` 下的 `youmo-text-v<N>.youmopack`（文字包：拼音、英文、形码、笔画、句子模型、手写）和
`youmo-voice-basic-v<N>.youmopack`（语音包，可选：语音识别模型；0.7.0 和更早的构建叫 `youmo-voice-v<N>`，增强包叫 `youmo-voice-fun-v<N>`，照样能导入），装好应用后在 **设置 → 资源包** 里导入（只在模拟器上也可以用
`uat/tools/uat.py packs --port <端口>` 从电脑导入，它会先装上 debug 包；真机在设置里导入）。资源包用 Ed25519 签名：local.properties 里写了 `youmo.packKey`（正式私钥的路径）
就用它签，否则用仓库里的测试密钥签；正式版只认正式公钥（`app/pack-keys/release.pub`），debug 和 benchmark 包两种都认；所以自己打正式版时，要把自己的公钥放进 `app/pack-keys/release.pub` 并设好 `youmo.packKey`，否则它不认自己做出的资源包。
`./gradlew :app:assembleRelease` 打正式版。默认只编 arm64-v8a（发布的安装包就是它），其他 ABI 用 `-PbuildABI` 指定（逗号分隔可以编几种）：
Apple 芯片上的 arm64 模拟器用默认的就行，x86_64 的模拟器或 redroid 加 `-PbuildABI=x86_64`。

从 0.3.x 的检出更新时（原生 fcitx5 和 chinese-addons 已删掉，fcitx5 子模块也去掉了），pull/merge 前先执行一次，否则子模块留下的文件会挡住 git：

```
git submodule deinit -f --all
rm -rf lib/fcitx5 lib/fcitx5-chinese-addons
```

之后要构建 0.3.x 的旧提交，用 `git checkout <旧提交> && git submodule update --init --recursive`，并装上 extra-cmake-modules 和 GNU gettext ≥ 0.20；回来时再执行一次上面两行。

### 鸿蒙和 iPhone

两个平台都用 `lib/engine-rs` 的 Rust 引擎，版本由 [rust-toolchain.toml](lib/engine-rs/rust-toolchain.toml) 钉住：装 rustup，再 `rustup toolchain install <那个版本>`，脚本只用它，没有就停下来说。
它们还要安卓构建做出的几份数据：先跑一次 `./gradlew :app:assembleDebug`。都只能在 macOS 上构建。

| | 鸿蒙 | iPhone |
|---|---|---|
| 工具（现在用的版本） | DevEco Studio 26.0.0（自带 SDK 26.0.0.105，目标 6.1.1(24)，最低 6.0.0(20)） | Xcode 27.3、xcodegen 2.49.0（`brew install xcodegen`），最低 iOS 15 |
| Rust 目标 | `aarch64-unknown-linux-ohos` | `aarch64-apple-ios`、`aarch64-apple-ios-sim` |
| 构建 | 第一次先 `harmony/tools/build-ort.sh`（约 10 分钟），然后 `harmony/tools/build-hap.sh` | `ios/tools/build.sh`（模拟器用） |
| 测试 | `harmony/tools/harness.sh`（模拟器） | `ios/tools/sim-test.sh <文字包> unit` |
| 正式版 | `harmony/tools/release.sh` | `ios/tools/release.sh` |
| 细节 | [harmony/README.md](harmony/README.md) | 脚本开头的说明，[specs/testing.md](specs/testing.md)，[specs/data-and-build.md](specs/data-and-build.md) |

Windows 的安装包用 `win/tools/package.sh` 打，macOS 和 Linux 上都能交叉编译，要 `cargo-xwin` 和 NSIS；带语音的先跑 `ORT=new SILERO=new win/tools/build-voice.sh`，再加 `VOICE=real`。签名的版本在 GitHub 上编（[windows_signing.yml](.github/workflows/windows_signing.yml)，[代码签名](docs/code-signing.md)），细节见 [specs/data-and-build.md](specs/data-and-build.md)。
签名前，仓库设置里要先建好 `test-signing` 和 `release-signing` 两个 environment，各放一个 `SIGNPATH_API_TOKEN`（不要再放仓库级的）；`release-signing` 只允许 `main` 和 `v*` 标签；还要给这个仓库装上 [SignPath 的 GitHub App](https://github.com/apps/signpath)。发布签名的安装包时，发布页要写上「Code signing policy」，链接到[代码签名](docs/code-signing.md#code-signing-policy)，这是 SignPath 的要求。

改了共用的部分，提交前用 `tools/check-platforms.sh` 看三个平台是不是都还能编译；这台机器编不了的会写明跳过。
三个平台的正式版都把安装包和对应的符号（读崩溃记录用）放进 `releases/<平台>-<版本>-<构建号>/`，这个目录不入库，请自己存好。安卓留的就是发布的那个 APK，不带资源包；里面的 SHA256SUMS 和发布页的 SHA256SUMS.txt 不是同一个。

### 数据

构建会自动下载数据，并按 SHA-256 校验：

- libime 发布的词典和码表文本源，rime-stroke 的笔画表（只用来核对字卡的笔顺），98五笔小组 98wubi-tables 的 98 五笔含词表（按提交钉住，构建时转成 fcitx 码表文本：`youmo-dict wubi98`）；
- Unicode 的 `emoji-test.txt`、CLDR 的 `annotations/zh.xml`（表情），kfcd/chaizi 的 `chaizi-jt.txt`（拆字），rime-lua-aux-code 转存的万象 `ZRM-wanxiang.txt`（自然码辅助码，原样放进 APK），魔然的 `moran_chai.txt`、墨奇码的 `moqima_gb18030.txt`、万象的 `aux_code.csv`（文字包里的其他辅助码码表）；笔画（笔画输入、笔画筛选和字卡）不下载，是仓库里的 `lexicon/stroke-order.tsv` 和 `lexicon/stroke-kinds.tsv`；
- 语音包的识别模型、词表和语音整理模型（`polish-tagger.ort`、`polish-tagger.json`）不下载，取自 `youmo.voiceModelDir` 指的本机目录，这个目录里的文件要和语音包当前版本的清单 `gradle/voice-pack-v<N>.sha256`（N 是 `app/packs.properties` 的 `voice.version`）一致，不一致时构建失败并说是哪个文件。语音整理模型训练用了只许非商业使用的数据（MagicData-RAMC、RealTalk-CN，见 [CREDITS.md](CREDITS.md)），所以语音包单独授权、仅供非商业使用（CC BY-NC-SA 4.0）；
- 增强语音包的两个模型（`funasr-encoder-q8_0.gguf`、`qwen3-0.6b-q4_k_m-trim20k.gguf`）同样不下载，取自 `youmo.voiceFunModelDir`，要和 `gradle/voice-fun-pack-v<N>.sha256` 一致；语音整理模型与语音包用同一份；llama.cpp 的源码包按 `lib/funasr/src/main/cpp/cmake/llama-cpp.cmake` 的 SHA-256 下载；
- 安装包里的 silero VAD v6.3（MIT，两种语音包共用）：silero-vad 仓库 v6.3 标签下的 `src/silero_vad/data/silero_vad.onnx`（这个版本没有发布附件），按 `VoiceDataPlugin` 里的 SHA-256 下载；两个语音包里仍各带一份 silero v4（`silero_vad.onnx`，同样按 SHA-256 下载），App 不再读它；
- 本仓库 release 里的数据，每类一个，版本写在 `build-logic` 里：

| release | 内容 | 放进资源包的 |
|---|---|---|
| `engine-data-*` | 混好的拼音语言模型 | `engine/pinyin.data` |
| `words-*` | 新词包 | 拼音词典的新词层 |
| `sentence-models-*` | 两个句子模型（4M 和 25M 参数） | `engine/sentence-model*.safetensors` |
| `english-data-*` | 英文词表和语言模型 | `engine/english.data` |
| `handwriting-models-*` | 手写识别模型（ORT 格式）、字表和字频 | `handwriting/*` |

第一次构建，文字包约下载 500 MB，语音包只下载几个小文件，模型取自本机目录（拼音语言模型解开后占 1 GB 磁盘）。编译拼音数据大约要 2 分钟、4 GB 内存（连同 Gradle）。

每个数据 release 里都有 `manifest.txt`，写明它从哪些数据、用什么命令生成。重新生成的方法见
[specs/data-and-build.md](specs/data-and-build.md)：拼音语言模型用 `lib/ime-dict-tool/engine-data.sh`，英文用
`ime-dict-tool english-lm` 再 `prune`。

### 签名

正式版需要签名。把以下三项写进 `~/.gradle/gradle.properties`（也可以用环境变量 `SIGN_KEY_FILE`、`SIGN_KEY_ALIAS`、`SIGN_KEY_PWD`；
密钥文件也可以用 base64 写在 `signKeyBase64` / `SIGN_KEY_BASE64` 里），然后运行 `./gradlew :app:assembleRelease`。
没有配置密钥，或者密钥文件路径不存在时，构建不会报错，而是生成未签名的安装包。

```properties
signKeyFile=/path/to/release.p12
signKeyAlias=...
signKeyPwd=...
```

### 开发

改代码之前先读 [specs/](specs/README.md)：架构、引擎、应用、数据与构建、测试、约定和踩过的坑（英文）。
改了用户能看到的行为或设置，同时更新[使用说明](docs/README.md)。

| 位置 | 内容 |
|---|---|
| `lib/engine-rs` | Rust 写的核心，安卓、鸿蒙、iPhone 和网页制作页共用：`core`（拼音、码表引擎，解码器，句子模型推理）、`host`（输入法框架，按 Fcitx5 的代码重写）、`board`（各种决策逻辑）、`scene`（键盘怎么画）、`voice`、`themes`、`backup` 等；`ffi`、`ffi-ohos`、`ffi-ios` 是三个平台调用它的接口 |
| `lib/engine-binding` | 安卓一侧的 Kotlin 绑定，把 `lib/engine-rs` 编成 App 里的 so |
| `lib/ime-core` | 纯 JVM 模块：和 Rust 之间传递的值，以及只有安卓才需要的判断 |
| `app` | Android 部分：界面、`InputMethodService`、设置，以及在一个线程上运行框架的 `KotlinHost` |
| `lib/sherpa-onnx` | 语音识别运行库（sherpa-onnx 的源码，有本项目的改动） |
| `lib/funasr` | 增强语音包的识别运行库（Fun-ASR，llama.cpp） |
| `harmony/` | 鸿蒙 App，构建方法见 [harmony/README.md](harmony/README.md) |
| `ios/` | iPhone App 和键盘，用 `ios/tools/build.sh` 构建 |
| `lib/keyboard-scene` | 画键盘用的数据（Kotlin 多平台）：内置布局和主题文件，安卓 App 从 `lib/engine-rs/scene` 拿到的布局、主题和画面的值；读写、检查和绘制都在 `lib/engine-rs/scene`，网页用它编成的 wasm |
| `web/theme-maker` | 网页主题制作页；推到 `main` 且改了 `web/`、`lib/keyboard-scene/` 等时，`.github/workflows/pages.yml` 把它发布到 GitHub Pages（仓库 Pages 来源要设为 GitHub Actions） |
| `lib/handwriting` | 手写识别的运行库（onnxruntime 和一个小 JNI）和处理器的核心、指令探测（`libyoumo-cpu`） |
| `lib/ime-eval` | 评测：用测试集模拟打字，算首选正确率等指标 |
| `lib/ime-dict-tool` | 做语料和英文模型（数据发布时用，不进安装包）；引擎数据由 `lib/engine-rs` 的 `youmo-dict` 构建 |
| `lexicon/` | 新词的来源和校对记录；笔画表（`stroke-order.tsv`、`stroke-kinds.tsv`） |

| 做什么 | 命令 |
|---|---|
| Rust 核心的测试 | 在 `lib/engine-rs` 里 `cargo test` |
| 核心能不能给三个平台编译 | `tools/check-platforms.sh` |
| `lib/ime-core` 的测试、API 级别检查、覆盖率门槛 | `./gradlew :lib:ime-core:check` |
| 应用的 JVM 测试 | `./gradlew :app:testDebugUnitTest` |
| 静态检查 | `./gradlew detekt` |
| 拼音准确率（docs/accuracy.md 里的表） | `lib/ime-eval/release-report.sh` |
| 英文打字评测 | `youmo-eval english <english.data> lib/ime-eval/data/english.txt` |

---

## Building and development

### Requirements

- Android SDK Platform 36 and Build-Tools 36.1.0;
- Android NDK 30.0.16248370 and CMake 3.31.6 (for the handwriting and speech native libraries: onnxruntime's JNI, youmo-cpu for the CPU's facts and SDOT self-test, sherpa-onnx);
- Rust: [rustup](https://rustup.rs), the version pinned by [rust-toolchain.toml](lib/engine-rs/rust-toolchain.toml), then `rustup target add aarch64-linux-android` (run in `lib/engine-rs`) and `cargo install cargo-ndk` (unit tests alone need neither of the two);
- python3 (lists the Rust libraries' licences, in every build of the app and its unit tests).

The first build needs the network: besides Gradle's dependencies and the data below, cargo fetches the crates of the whole Rust workspace, those Android does not use too; once fetched, it does not.

The repository has no submodules.

[Versions.kt](build-logic/convention/src/main/kotlin/Versions.kt) has the current versions.

### Building

```shell
git clone https://github.com/Sraw/youmo-ime.git
cd youmo-ime
./gradlew :app:assembleDebug :app:packs
```

`:app:packs` also makes the voice pack and needs `youmo.voiceModelDir` (the local directory of the voice models, absolute or starting `~/`) in `~/.gradle/gradle.properties`; without it, make the text pack alone: `./gradlew :app:packTextPack` (and import with `uat.py packs --no-voice`).
The enhanced voice pack (Fun-ASR-Nano, `youmo-voice-enhanced-v<N>.youmopack`, about 590 MB, replacing the voice pack when imported) is `./gradlew :app:packVoiceFunPack` and needs `youmo.voiceFunModelDir` (in `~/.gradle/gradle.properties` too, or as `-P`); `:app:packs` leaves it out, `:app:releaseBundles` needs it. Its runtime is built into arm64 APKs only.

There is one APK, with no network permission; the microphone is asked for on first voice use. The dictionaries and models, but for the silero VAD both voices use, are not in
it but in two **resource packs** under `app/build/packs/`: `youmo-text-v<N>.youmopack` (pinyin, English, shape codes, strokes, sentence
models, handwriting) and the optional `youmo-voice-basic-v<N>.youmopack` (the speech recognizer; builds up to 0.7.0 named it `youmo-voice-v<N>`, the enhanced one `youmo-voice-fun-v<N>`, imported all the same), imported under **Settings → Resource packs**
(on an emulator only, also from the computer: `uat/tools/uat.py packs --port <port>`, which installs the debug APK first; on a phone, in Settings). Packs are Ed25519-signed: with the release
key's path as `youmo.packKey` in local.properties, by it, else by the repository's test key; a release build trusts the release
key alone (`app/pack-keys/release.pub`), a debug or benchmark build both; so a release build of your own needs your public key in `app/pack-keys/release.pub` and `youmo.packKey` set, else it refuses the packs it builds. `./gradlew :app:assembleRelease` makes the release APK. Only arm64-v8a is built by default (phones, as the released APKs are built, and an arm64 emulator on Apple silicon); another ABI is
chosen with `-PbuildABI=`: `-PbuildABI=x86_64` for an x86_64 emulator or redroid.

Updating a checkout of 0.3.x (native fcitx5 and chinese-addons are deleted, and with them the fcitx5 submodule): run this once
before pulling or merging, or the files the submodule left behind get in git's way:

```
git submodule deinit -f --all
rm -rf lib/fcitx5 lib/fcitx5-chinese-addons
```

To build an old 0.3.x commit, `git checkout <old> && git submodule update --init --recursive`, with extra-cmake-modules and GNU
gettext ≥ 0.20 installed; coming back needs the two lines again.

### HarmonyOS and iPhone

Both run the Rust engine of `lib/engine-rs`, whose version [rust-toolchain.toml](lib/engine-rs/rust-toolchain.toml) pins: install rustup, then `rustup toolchain install <that version>`; the scripts use it alone and stop, saying so, without it.
They also take some data Android's build makes: run `./gradlew :app:assembleDebug` once first. Both build on macOS only.

| | HarmonyOS | iPhone |
|---|---|---|
| Tools (the versions in use) | DevEco Studio 26.0.0 (its own SDK 26.0.0.105; target 6.1.1(24), minimum 6.0.0(20)) | Xcode 27.3, xcodegen 2.49.0 (`brew install xcodegen`); minimum iOS 15 |
| Rust targets | `aarch64-unknown-linux-ohos` | `aarch64-apple-ios`, `aarch64-apple-ios-sim` |
| Build | `harmony/tools/build-ort.sh` once (some 10 minutes), then `harmony/tools/build-hap.sh` | `ios/tools/build.sh` (for the simulator) |
| Test | `harmony/tools/harness.sh` (an emulator) | `ios/tools/sim-test.sh <text pack> unit` |
| Release | `harmony/tools/release.sh` | `ios/tools/release.sh` |
| More | [harmony/README.md](harmony/README.md) | the scripts' own headers, [specs/testing.md](specs/testing.md), [specs/data-and-build.md](specs/data-and-build.md) |

The Windows installer is made by `win/tools/package.sh`, cross-built on macOS or Linux with `cargo-xwin` and NSIS; for one with voice, run `ORT=new SILERO=new win/tools/build-voice.sh` first, then add `VOICE=real`. The signed one is built on GitHub ([windows_signing.yml](.github/workflows/windows_signing.yml), [code signing policy](docs/code-signing.md#code-signing-policy)); more in [specs/data-and-build.md](specs/data-and-build.md).
It needs two environments in the repository's settings, `test-signing` and `release-signing`, each with a `SIGNPATH_API_TOKEN` (and none for the whole repository); `release-signing` allows only `main` and `v*` tags. [SignPath's GitHub App](https://github.com/apps/signpath) has to be installed on the repository too. The release page of a signed installer has to say "Code signing policy" and link to [it](docs/code-signing.md#code-signing-policy): SignPath asks for it.

After a change to what they share, `tools/check-platforms.sh` says whether all three still compile, and names what this machine cannot build.
A release of any of the three puts the package and its symbols (what reads a crash report) in `releases/<platform>-<version>-<build>/`, which git ignores: keep it somewhere safe. Android's is the APK the release uploads, without packs; the SHA256SUMS in it is not the release page's SHA256SUMS.txt.

### Data

The build downloads its data and checks the SHA-256 of each file:

- the dictionary and code table text sources published by libime, rime-stroke's stroke table (only to check the cards' stroke orders), and the 98 Wubi group's 98 五笔含词表 from 98wubi-tables (pinned by commit, made fcitx table text at build time: `youmo-dict wubi98`);
- Unicode's `emoji-test.txt` and CLDR's `annotations/zh.xml` (emoji), kfcd/chaizi's `chaizi-jt.txt` (拆字), 万象's `ZRM-wanxiang.txt` as rime-lua-aux-code keeps it (自然码辅助码, into the APK as it is), 魔然's `moran_chai.txt`, 墨奇码's `moqima_gb18030.txt` and 万象's `aux_code.csv` (the text pack's other 辅助码 tables); the strokes (stroke input, the stroke filter, the cards) are not downloaded but `lexicon/stroke-order.tsv` and `lexicon/stroke-kinds.tsv` in the repository;
- for the voice pack, silero VAD v4 (the packs still carry it; the app no longer reads it) and this repository's new-word data for the hotwords; the voice pack's recognizer model, its tokens and the polish tagger (`polish-tagger.ort`, `polish-tagger.json`) are not downloaded but taken from the local directory `youmo.voiceModelDir` names, whose files must be the ones the voice pack's version lists in `gradle/voice-pack-v<N>.sha256` (N: `voice.version` of `app/packs.properties`; the build fails naming the file that differs). The polish tagger is trained on data allowed for non-commercial use only (MagicData-RAMC, RealTalk-CN; see [CREDITS.md](CREDITS.md#licences-and-credits)), so the voice pack is licensed apart from the app, for non-commercial use only (CC BY-NC-SA 4.0);
- the enhanced voice pack's two models (`funasr-encoder-q8_0.gguf`, `qwen3-0.6b-q4_k_m-trim20k.gguf`) are not downloaded either but taken from `youmo.voiceFunModelDir`, matching `gradle/voice-fun-pack-v<N>.sha256`; its polish tagger and silero VAD v4 are the voice pack's; llama.cpp's source archive is downloaded, SHA-256 checked by `lib/funasr/src/main/cpp/cmake/llama-cpp.cmake`;
- the APK's silero VAD v6.3 (MIT, either voice pack's engine): `src/silero_vad/data/silero_vad.onnx` at silero-vad's v6.3 tag (the release has no assets), held to the SHA-256 in `VoiceDataPlugin`;
- this repository's data releases, one of each kind, their versions pinned in `build-logic`:

| Release | What | In the packs as |
|---|---|---|
| `engine-data-*` | The mixed pinyin language model | `engine/pinyin.data` |
| `words-*` | The new-word pack | the pinyin dictionary's layer of new words |
| `sentence-models-*` | The two sentence models (4M and 25M parameters) | `engine/sentence-model*.safetensors` |
| `english-data-*` | English words and language model | `engine/english.data` |
| `handwriting-models-*` | The handwriting recognizers in ORT format, their characters and frequencies | `handwriting/*` |

The first build downloads about 500 MB for the text pack; the voice pack only a few small files, its models coming from a local directory (the pinyin model takes 1 GB of disk unpacked). Compiling the pinyin data takes about 2 minutes and 4 GB of memory, Gradle's included.

Each data release has a `manifest.txt` saying what it was made from and by which command. How to make them again is in
[specs/data-and-build.md](specs/data-and-build.md): the pinyin model by `lib/ime-dict-tool/engine-data.sh`, English by
`ime-dict-tool english-lm` and then `prune`.

### Signing

A release build needs a signing key. Put these three in `~/.gradle/gradle.properties` (or the environment variables `SIGN_KEY_FILE`, `SIGN_KEY_ALIAS` and `SIGN_KEY_PWD`;
the key file can also be given base64-encoded as `signKeyBase64` / `SIGN_KEY_BASE64`), then run `./gradlew :app:assembleRelease`.
Without a key, or with a key file path that does not exist, the build does not fail: it makes an unsigned APK.

```properties
signKeyFile=/path/to/release.p12
signKeyAlias=...
signKeyPwd=...
```

### Development

Before changing the code, read [specs/](specs/README.md): architecture, the engine, the app, data and build, testing, conventions, pitfalls.
A change to what users see or to a setting updates the [user's manual](docs/README.md) too.

| Where | What |
|---|---|
| `lib/engine-rs` | The core in Rust, shared by Android, HarmonyOS, iPhone and the web makers: `core` (the pinyin and table engines, the decoder, sentence-model inference), `host` (the input method framework, ported from Fcitx5's code), `board` (the decision logic), `scene` (how a keyboard is drawn), `voice`, `themes`, `backup` and more; `ffi`, `ffi-ohos` and `ffi-ios` are the platforms' doors to it |
| `lib/engine-binding` | Android's Kotlin binding, which builds `lib/engine-rs` into the app's library |
| `lib/ime-core` | Plain JVM: the values that pass to and from the Rust, and what only Android decides |
| `app` | The Android part: views, the `InputMethodService`, preferences, and `KotlinHost`, which runs the framework on one thread |
| `lib/sherpa-onnx` | The speech recognition runtime (sherpa-onnx's source, with this project's changes) |
| `lib/funasr` | The enhanced voice pack's recognizer runtime (Fun-ASR on llama.cpp) |
| `harmony/` | The HarmonyOS app; [harmony/README.md](harmony/README.md) says how it is built |
| `ios/` | The iPhone app and keyboard, built by `ios/tools/build.sh` |
| `lib/keyboard-scene` | The keyboard's drawing data (Kotlin Multiplatform): the built-in layout and theme files, and the values the Android app gets from `lib/engine-rs/scene`, which reads, checks, writes and draws them all; the web pages use it as wasm |
| `web/theme-maker` | The web theme maker; a push to `main` touching `web/`, `lib/keyboard-scene/` and the like publishes it to GitHub Pages through `.github/workflows/pages.yml` (the repository's Pages source set to GitHub Actions) |
| `lib/handwriting` | The handwriting recognizers' runtime (onnxruntime and a small JNI) and the CPU's cores and instructions probed (`libyoumo-cpu`) |
| `lib/ime-eval` | Evaluation: types the test sets and measures top-1 accuracy and more |
| `lib/ime-dict-tool` | Corpora and the English model (for data releases, not in the APK); the engine data is built by `youmo-dict` of `lib/engine-rs` |
| `lexicon/` | Where the new words come from, and their curation; the stroke tables (`stroke-order.tsv`, `stroke-kinds.tsv`) |

| To | Run |
|---|---|
| Test the Rust core | `cargo test` in `lib/engine-rs` |
| Check that the core compiles for the three platforms | `tools/check-platforms.sh` |
| Test `lib/ime-core`, check the API level and coverage floors | `./gradlew :lib:ime-core:check` |
| Run the app's JVM tests | `./gradlew :app:testDebugUnitTest` |
| Run static analysis | `./gradlew detekt` |
| Measure pinyin accuracy (the table in docs/accuracy.md) | `lib/ime-eval/release-report.sh` |
| Measure English typing | `youmo-eval english <english.data> lib/ime-eval/data/english.txt` |
