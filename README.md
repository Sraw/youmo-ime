<p align="center"><img src="docs/images/logo.png" width="128" height="128" alt="幽默输入法"></p>

<h1 align="center">幽默输入法 · Youmo IME</h1>

<p align="center"><a href="#幽默输入法">中文</a> · <a href="#youmo-ime">English</a> · <a href="docs/README.md">使用说明</a> · <a href="CHANGELOG.md">版本日志</a> · <a href="https://github.com/Sraw/youmo-ime/releases/latest">下载</a></p>

<p align="center">
<a href="https://play.google.com/store/apps/details?id=io.github.sraw.youmo"><img src="https://img.shields.io/badge/Android-3DDC84?style=for-the-badge&logo=android&logoColor=white" alt="安卓 / Android"></a>
<a href="https://appgallery.huawei.com/app/detail?id=io.github.sraw.youmo"><img src="https://img.shields.io/badge/HarmonyOS-CF0A2C?style=for-the-badge&logo=huawei&logoColor=white" alt="鸿蒙 / HarmonyOS"></a>
<a href="https://apps.apple.com/app/id6850463436"><img src="https://img.shields.io/badge/iPhone-000000?style=for-the-badge&logo=apple&logoColor=white" alt="iPhone"></a>
<a href="https://github.com/Sraw/youmo-ime/releases/tag/v0.8.1"><img src="https://img.shields.io/badge/Windows-beta-0078D4?style=for-the-badge" alt="Windows（测试版 / beta）"></a>
<a href="https://github.com/Sraw/youmo-ime/releases/tag/v0.8.1"><img src="https://img.shields.io/badge/macOS-beta-000000?style=for-the-badge&logo=apple&logoColor=white" alt="macOS（测试版 / beta）"></a>
<a href="https://github.com/Sraw/youmo-ime/releases/tag/v0.8.1"><img src="https://img.shields.io/badge/Linux-beta-E0A800?style=for-the-badge&logo=linux&logoColor=white" alt="Linux（测试版 / beta）"></a></p>

<p align="center">
<a href="https://github.com/Sraw/youmo-ime/releases/latest"><img src="https://img.shields.io/github/v/release/Sraw/youmo-ime?label=release" alt="最新版本 / latest release"></a>
<a href="https://github.com/Sraw/youmo-ime/releases"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FSraw%2Fyoumo-ime%2Fbadges%2Fdownloads.json" alt="累计下载数（所有版本的 APK）/ downloads of every release's APKs"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-LGPL--2.1--or--later-blue" alt="LGPL-2.1-or-later"></a>
<a href="https://t.me/+ntPcjrpS1441NWEx"><img src="https://img.shields.io/badge/Telegram-%E4%BA%A4%E6%B5%81%E7%BE%A4-26A5E4?logo=telegram&logoColor=white" alt="Telegram 交流群"></a>
<a href="https://qm.qq.com/q/4ZGwvCI8OA"><img src="https://img.shields.io/badge/QQ%E4%BA%A4%E6%B5%81%E7%BE%A4-1072603549-12B7F5?logo=qq&logoColor=white" alt="QQ 交流群 1072603549"></a></p></p>

<p align="center">
<img src="docs/images/screenshot-pinyin.png" width="19%" alt="整句拼音 / pinyin sentences">
<img src="docs/images/screenshot-t9.png" width="19%" alt="九键 / nine keys">
<img src="docs/images/screenshot-hw.png" width="19%" alt="在键盘上手写 / handwriting on the keyboard">
<img src="docs/images/screenshot-floating.png" width="19%" alt="悬浮键盘 / floating keyboard">
<img src="docs/images/screenshot-dark.png" width="19%" alt="深色主题 / dark theme">
</p>

---

## 幽默输入法

**完全离线**的中文输入法，支持安卓、鸿蒙、iPhone 和电脑。打的字、说的话都不会离开你的设备。免费、开源、没有广告。

### 特色

- **完全离线**：应用自己不联网，没有云输入，也没有统计。整句、纠错、语音都在本机算。
- **整句打得准**：语言模型是自己训练的，会看前文排候选；按偏了键能自动纠正。实测数字见[准确率](docs/accuracy.md)。
- **想怎么打都行**：全拼、双拼、九键、五笔、仓颉、笔画、手写、英文。
- **离线语音**：边说边出字，中英混说，自动加标点、去口头禅（iPhone 和 Linux 版还没有）。
- **画一笔找字**：打完拼音在键盘上画出第一笔，只留这样起笔的字，不用翻页（默认关）。
- **键盘随你改**：在网页上做自己的[主题](docs/theme-maker.md)和[布局](docs/layout-maker.md)，也能导入百度、搜狗、讯飞等输入法的皮肤。

各平台的功能不完全一样，全部功能见[使用说明](docs/README.md)。

### 下载

| 平台 | 怎么装 |
|---|---|
| 安卓 10 以上（arm64） | [Google Play](https://play.google.com/store/apps/details?id=io.github.sraw.youmo)，或从 [GitHub](https://github.com/Sraw/youmo-ime/releases/latest) 下载安装包和文字包，[怎么装](docs/getting-started.md) |
| 鸿蒙 6.0 以上 | [华为应用市场](https://appgallery.huawei.com/app/detail?id=io.github.sraw.youmo)（中国大陆） |
| iPhone，iOS 15 以上 | [App Store](https://apps.apple.com/app/id6850463436)（中国大陆以外；中国大陆待审核） |
| 电脑（公开测试版） | [GitHub](https://github.com/Sraw/youmo-ime/releases/tag/v0.8.1)，怎么装：[Windows 11](docs/platforms.md#windows-测试版)、[macOS](docs/macos.md#安装)、[Linux](docs/linux.md#安装) |

从 GitHub 装的安卓版，要导入文字包才能打字。语音包另外下载，见[语音包](docs/voice-packs.md)。

### 更多

[版本日志](CHANGELOG.md) · [隐私政策](PRIVACY.md) · [自己构建](BUILDING.md) · [反馈问题](https://github.com/Sraw/youmo-ime/issues) · [代码签名 / Code signing policy](docs/code-signing.md)

### 许可与致谢

代码按 [LGPL-2.1-or-later](LICENSE) 开源，从 [fcitx5-android](https://github.com/fcitx5-android/fcitx5-android) 分出，与 Fcitx5 官方无关。语音包和魔然辅助码的码表只能非商业使用。
用到的数据、模型和开源项目，来源和许可都写在[许可与致谢](CREDITS.md)里，谢谢它们的作者。

---

## Youmo IME

*幽默 (yōumò) means humor.*

A Chinese input method that runs **entirely offline**, for Android, HarmonyOS, iPhone and computers. What you type and say never leaves your device. Free, open source, no ads.

### Features

- **Entirely offline**: the app never goes online; no cloud input, no analytics. Sentences, corrections and voice are all worked out on the device.
- **Accurate sentences**: language models of its own rank the candidates by the text before, and a slipped key is put right. Measured figures: [accuracy](docs/accuracy.md#accuracy-english).
- **Type it your way**: pinyin, shuangpin, nine keys, Wubi, Cangjie, strokes, handwriting, English.
- **Offline voice**: text as you speak, Mandarin and English mixed, punctuation added and fillers dropped (not on the iPhone or Linux yet).
- **Draw a stroke to find a character**: after the pinyin, draw the first stroke on the keyboard and only the characters that start with it stay (off by default).
- **A keyboard of your own**: make [themes](docs/theme-maker.md) and [layouts](docs/layout-maker.md) on a web page, or import skins from Baidu, Sogou, iFlytek and others.

Not every platform has every feature; the [user's manual](docs/README.md) (in Chinese) has them all.

### Download

| Platform | How to install |
|---|---|
| Android 10 and later (arm64) | [Google Play](https://play.google.com/store/apps/details?id=io.github.sraw.youmo), or the APK and the text pack from [GitHub](https://github.com/Sraw/youmo-ime/releases/latest) ([how](docs/getting-started.md)) |
| HarmonyOS 6.0 and later | [AppGallery](https://appgallery.huawei.com/app/detail?id=io.github.sraw.youmo) (mainland China) |
| iPhone, iOS 15 and later | [App Store](https://apps.apple.com/app/id6850463436) (outside mainland China; mainland China pending review) |
| Computers (public beta) | [GitHub](https://github.com/Sraw/youmo-ime/releases/tag/v0.8.1); how to install: [Windows 11](docs/platforms.md#windows-测试版), [macOS](docs/macos.md#安装), [Linux](docs/linux.md#安装) |

The Android version from GitHub types only once the text pack is imported. Voice packs are a separate download: [voice packs](docs/voice-packs.md).

### More

[Changelog](CHANGELOG.md) · [Privacy policy](PRIVACY.md) · [Building](BUILDING.md) · [Issues](https://github.com/Sraw/youmo-ime/issues) · [Code signing policy](docs/code-signing.md#code-signing-policy)

### Licences and credits

The code is [LGPL-2.1-or-later](LICENSE), forked from [fcitx5-android](https://github.com/fcitx5-android/fcitx5-android) and not affiliated with Fcitx5. The voice packs and the 魔然 aux code table are for non-commercial use only.
The data, models and projects it builds on, with their sources and licences, are in [licences and credits](CREDITS.md#licences-and-credits), with thanks to their authors.
