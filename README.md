<p align="center"><img src="docs/images/logo.png" width="128" height="128" alt="幽默输入法"></p>

<h1 align="center">幽默输入法 · Youmo IME</h1>

<p align="center"><a href="#幽默输入法">中文</a> · <a href="#youmo-ime">English</a> · <a href="docs/README.md">使用说明</a> · <a href="CHANGELOG.md">版本日志</a> · <a href="https://github.com/Sraw/youmo-ime/releases/latest">下载</a></p>

<p align="center">
<a href="https://github.com/Sraw/youmo-ime/releases/latest"><img src="https://img.shields.io/github/v/release/Sraw/youmo-ime?label=release" alt="最新版本 / latest release"></a>
<a href="https://github.com/Sraw/youmo-ime/releases"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FSraw%2Fyoumo-ime%2Fbadges%2Fdownloads.json" alt="累计下载数（所有版本的 APK）/ downloads of every release's APKs"></a>
<a href="https://github.com/Sraw/youmo-ime/actions/workflows/unit_test.yml"><img src="https://github.com/Sraw/youmo-ime/actions/workflows/unit_test.yml/badge.svg?branch=main" alt="Unit Tests"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-LGPL--2.1--or--later-blue" alt="LGPL-2.1-or-later"></a>
<img src="https://img.shields.io/badge/Android-10%2B%20arm64-3DDC84?logo=android&logoColor=white" alt="Android 10+ arm64">
<a href="https://play.google.com/store/apps/details?id=io.github.sraw.youmo"><img src="https://img.shields.io/badge/Android-Google%20Play-01875F?logo=googleplay&logoColor=white" alt="安卓版：Google Play / Android version on Google Play"></a>
<a href="https://appgallery.huawei.com/app/detail?id=io.github.sraw.youmo"><img src="https://img.shields.io/badge/HarmonyOS-%E5%8D%8E%E4%B8%BA%E5%BA%94%E7%94%A8%E5%B8%82%E5%9C%BA-CF0A2C?logo=huawei&logoColor=white" alt="鸿蒙版：华为应用市场 / HarmonyOS version on AppGallery"></a>
<a href="https://apps.apple.com/app/id6850463436"><img src="https://img.shields.io/badge/iPhone-App%20Store-0D96F6?logo=appstore&logoColor=white" alt="iPhone 版：App Store（中国大陆以外）/ iPhone version on the App Store, outside mainland China"></a>
<a href="https://t.me/+ntPcjrpS1441NWEx"><img src="https://img.shields.io/badge/Telegram-%E4%BA%A4%E6%B5%81%E7%BE%A4-26A5E4?logo=telegram&logoColor=white" alt="Telegram 交流群"></a>
<a href="https://qm.qq.com/q/4ZGwvCI8OA"><img src="https://img.shields.io/badge/QQ%E4%BA%A4%E6%B5%81%E7%BE%A4-1072603549-12B7F5?logo=qq&logoColor=white" alt="QQ 交流群 1072603549"></a></p>

<p align="center">
<img src="docs/images/screenshot-pinyin.png" width="19%" alt="整句拼音 / pinyin sentences">
<img src="docs/images/screenshot-t9.png" width="19%" alt="九键 / nine keys">
<img src="docs/images/screenshot-hw.png" width="19%" alt="在键盘上手写 / handwriting on the keyboard">
<img src="docs/images/screenshot-floating.png" width="19%" alt="悬浮键盘 / floating keyboard">
<img src="docs/images/screenshot-dark.png" width="19%" alt="深色主题 / dark theme">
</p>

---

## 幽默输入法

**完全离线**的中文输入法，安卓为主，另有鸿蒙版和 iPhone 版：拼音、九键、双拼、五笔等码表、笔画、手写、英文，导入语音包后还能离线语音输入（另有认得更准的增强语音包）。
不申请网络权限，打的字、说的话都不会离开手机。

> 从 [fcitx5-android](https://github.com/fcitx5-android/fcitx5-android) 分出；[Fcitx5](https://github.com/fcitx/fcitx5) 框架已重写进本项目（0.7.2 起和输入引擎一起用 Rust 写，三个平台共用一份），
> 设置仍沿用 Fcitx5 的配置文件。拼音引擎、语言模型和句子模型是自己做的。与 Fcitx5 官方无关，不会合并回上游，问题请在[本仓库](https://github.com/Sraw/youmo-ime/issues)反馈。

### 特色

- **整句拼音**：全拼和双拼（小鹤、微软、自然码、首道、乱序17，乱序17 用自己的 17 键键盘；也能导入自己的方案），键盘可选全键盘、18 键、两个字母一个键的 14 键或九键（按 `64426` 就是"你好"），也能用注音九键、大千注音全键盘打；简拼、半截输入；中英混输（全拼和双拼都有，九键、14 键、18 键按英文字母所在的键也打得出）；点偏到相邻键时看点在键上的哪儿，自动纠正，连按、漏按、按反的键也能纠（默认关）；打完拼音还能加辅助码（自然码、魔然、墨奇码、鹤形、虎码首末、五笔前两码，或自己导入的码表）挑第一个字；前面选错的词点一下就能回去重选，点一个音节能换成这几个键的别的读音。
- **笔画/声调筛选**：打了拼音或五笔、仓颉等的编码后在键盘上画一笔（横、竖、撇、点、折），只留第一个字这样起笔的候选，再画就按笔顺接着筛，不用翻页找字；也能换成画声调（ˉ ˊ ˇ ˋ），两根手指在键上左右一滑就切换（默认关，和滑行输入二选一）。展开候选后下面一排还能按声调、笔画、只看单字筛，不用开它。
- **自己训练的模型**：拼音和英文的 n-gram 模型从网页统计而来；两个小型句子模型参考前文，给整句重新排序，按手机处理器自动选用多少计算，候选在按键当时排好、不会停顿后跳动。
- **新词**：近几年的新词（显眼包、破防、红温……）逐个校对后收进词库，每次发版更新。
- **手写**：点工具栏的「手写」，直接在拼音、码表、注音键盘的字母上写字，再点一下关掉；一次写一个字，按整句理解，后写的字能改正前面认错的；《通用规范汉字表》的 8,105 个字都能写。
- **字卡和词卡**：长按任何中文候选，菜单第一行是读音，点开看字卡（读音和例词、部首、笔顺）或词卡（整个词的拼音和注音、每个字的读音）。候选上可以标出拼音或注音（默认关）。
- **码表**：五笔（86 版、98 版任选）、仓颉、二笔、自然码、五笔拼音，全键盘、18 键、14 键、九键都能打；五笔能整句连打，不用按空格（默认关）；重码按前文排，上屏后有联想；按偏的键接不上时看落点改读；逐字打出的词自动学会。
- **笔画输入**：不会拼音也能打字，在专门的笔画键盘上按笔顺点横、竖、撇、点、折出字（每个字一种大陆笔顺），能分词打词，常选的字排到前面（默认不加，在 **输入法** 里添加）。
- **英文键盘**：自动纠错（按偏的键看落点）、补全、预测下一个词。
- **生僻字屏蔽**：按《通用规范汉字表》分组，把不想看到的生僻字从所有中文候选、联想和语音结果里挡掉，可以整组挡，也可以一个个挑（默认关）。
- **滑行输入**：英文、拼音、九键、码表都能一笔划出一个词（默认关）。
- **剪贴板、工具栏、输入框**：剪贴板条目能切成一块块，点选或横着滑选后拼起来上屏，历史可以不限条数，常用的收藏起来一直留着、能自己分类，能按拼音搜，按号码、链接、地址筛，锁住面板能连着贴几条；工具栏的按钮和顺序自己定，长按就能固定在左右两侧；数字、电话框直接出数字键盘，数字键盘和九键左边那列符号能自己改，网址、邮箱框给常用后缀和打过的邮箱。
- **主题、长按和滑动、编辑菜单**：在网页主题制作页做主题（渐变、动态背景、按键音、自己的图标），也能导入百度、搜狗、讯飞、同文、FlorisBoard 的皮肤（网页制作页也能打开它们接着改，[皮肤转换页](https://sraw.github.io/youmo-ime/theme-maker/convert/) 直接转成主题文件），主题还能带一只跟着打字动的小宠物（可以站在键盘上面、拖到别处，点它、双击、划它能做你设的事），带 12 个新内置主题；每个键的长按和上、下、左、右滑在一页里改，所有键盘通用；空格上滑出全选、复制、粘贴、撤销，退格上滑清除、下滑恢复，滑选能跨行选字。
- **表情和小工具**：候选里给出对应的表情，表情面板按拼音搜索；快速输入存自己的常用语，什么都没打时点一下上屏；u 开头按部件拆字，打算式栏上直接出结果，rq/sj/xq 出日期时间。
- **自己的键盘布局**：在网页布局编辑器里拖键、改宽、合并键，做成 17 键、AZERTY 之类的布局，导入后给拼音、双拼、英文、码表打字用，数字键盘、符号面板也能换。
- **分体、单手、悬浮键盘，实体键盘**：竖屏、横屏各选普通、分体、悬浮或单手，每个键盘还能单独选普通或分体；悬浮键盘能拖动、调大小；折叠屏展开、平板竖拿按横屏排，九键这类窄键盘旁边能放数字侧区或两侧符号栏，折叠、展开、转屏时打到一半的拼音还在；接实体键盘时候选显示在光标旁。
- **常用的两个输入法来回切**：隔一会儿再按地球键，回到上一个用的输入法，像电脑的 Alt+Tab；学五笔、双拼时和拼音来回切不用绕过英文。
- **边打边学**：记住你选的词和顺序，常用的排到前面；上屏过几次的整段话，打出开头就接着给出剩下的；词库里的长句打了前 3 个音节就整句给出；能导入搜狗等输入法的词库；常用词能自己排到最前；长按候选可以删除、固定、屏蔽，或往后排到第一页后面，做错了马上撤销；学到的东西自动备份，换手机能恢复。
- **三个平台一个引擎**：安卓、鸿蒙、iPhone 用同一份 Rust 写的输入引擎，同样打几个键出同样的候选、同样地学词，备份（`.youmobackup`）能互相恢复；鸿蒙版和 iPhone 版少了几样（iPhone 没有语音输入和手写：键盘扩展用不了麦克风），见[鸿蒙版和 iPhone 版](docs/platforms.md)。
- **离线语音**（要导入语音包，安卓版和鸿蒙版）：按住空格说话，或点麦克风说话，边说边出字，也有浮在应用上面的小语音键盘；可以中英混说；自动去掉口头禅、加标点，数字按习惯写，单位能写成符号，也能自己定「说法 → 写法」；带口音的普通话也能识别。说完马上松手也不丢最后一个字，小声说也听得出（灵敏度可以调高）；只有噪音、没听出人声时不打字，开车时低沉的轰鸣里也听得出；说话时暂停别的应用在放的音乐；你的同音词看整句换上，语音写错的词改对以后问一句要不要记住。近几年的手机可以换用认得更准的增强语音包（Fun-ASR-Nano，新词和长句尤其准）。目前只支持普通话和英语，还不支持方言。

每项功能和设置的详细说明见[使用说明](docs/README.md)。

### 效果

拼音首选正确率（%），2026-12-28 测，开着相邻键纠错（App 默认如此）：

| | 主集 | 近期网页 | 聊天 | 对话 | 新词 |
|---|---|---|---|---|---|
| 只用 n-gram | 88.7 | 72.7 | 69.0 | 67.5 | 79.8 |
| 加句子模型（中档） | 90.7 | 76.5 | 71.6 | 71.0 | 79.0 |
| 加句子模型（高档） | 91.6 | 77.5 | 73.5 | 71.5 | 79.5 |

九键打主集 87.9%。英文每 25 个键按错一个时，73.8% 的错词能自动改对。

新键盘在聊天集上（只算每个键序只有一种拼法的句子，所以和上表不能直接比）：14 键 61.5%，按左右半边点时 66.2%（点得偏一点）到 67.7%（点得准，这两个数是 0.7 时测的）；小鹤双拼 18 键 63.6%、14 键 52.0%、九键 31.7%；九键全拼 54.0%。各键盘留下的句子不完全相同。

### 下载

能用 Google Play 的安卓手机，可以直接从 [Google Play](https://play.google.com/store/apps/details?id=io.github.sraw.youmo) 安装，文字包会自动下载，见 [Google Play 版](docs/play.md)。

也可以从 GitHub 下载：到 [Releases](https://github.com/Sraw/youmo-ime/releases/latest) 的最新版，在页面下面的附件里下载。第一次安装要两个文件：

1. **安装包** `youmo-<版本>.apk`（约 36.7 MB）：先装它。
2. **文字包** `youmo-text-v<N>.youmopack`（约 243 MB，词库和模型）：装好后打开应用，在 **设置 → 资源包** 导入，导入了才能打字。

要语音输入，再下一个语音包，同样导入：`youmo-voice-basic-v<N>.youmopack`（约 131 MB），或更准的增强语音包 `youmo-voice-enhanced-v<N>.youmopack`（约 561 MB），二选一。
需要 Android 10 以上的 arm64 手机，详细步骤见[安装与上手](docs/getting-started.md)。资源包没有新版本时，升级只要下安装包。持续更新中，词库每月更新一次。

**鸿蒙版**：已在华为应用市场上架（中国大陆，HarmonyOS 6.0 以上的手机）。在应用市场搜「幽默输入法」，或打开[应用市场的页面](https://appgallery.huawei.com/app/detail?id=io.github.sraw.youmo)安装；0.8.0 起文字包随应用一起装好，装完就能打字。Releases 里的 `youmo-harmony-…-unsigned.zip` 是没有签名的鸿蒙安装包，不能直接装到手机上，给会自己签名的人用。**iPhone 版**：iOS 15 以上，已在中国大陆以外的 App Store 上架，免费，用这些地区的 Apple ID 打开 [App Store 的页面](https://apps.apple.com/app/id6850463436)安装；中国大陆还没上架。两者怎么装、和安卓版的不同见[鸿蒙版和 iPhone 版](docs/platforms.md)。

**电脑版**（公开测试版）：Windows 11（x64）、macOS（Apple 芯片）和 Linux，都在 [v0.8.1 的发布页](https://github.com/Sraw/youmo-ime/releases/tag/v0.8.1)下载，怎么装见[电脑版](docs/platforms.md)。

### 下一步计划

- **电脑版**：Linux 上的语音输入。
- **上架**：iPhone 版上中国大陆的 App Store。

### 许可与数据

- 代码：LGPL-2.1-or-later。构建方法见 [BUILDING.md](BUILDING.md)；[隐私政策](PRIVACY.md)。
- 词典、码表和拼音模型的基础来自 [libime](https://github.com/fcitx/libime)（LGPL-2.1-or-later），本项目去掉了其中的错字词和残缺的词，改正了一些读音（`lexicon/`）。
- 五笔 98 版的码表来自 98五笔小组的 [98wubi-tables](https://github.com/yanhuacuo/98wubi-tables)（Unlicense，公有领域），按本项目的方法加入 libime 词典里能按组词规则编码的词，去掉错字词和残缺的词；98 版五笔拼音的拼音部分取自 libime 的 `wbpy`。
- 候选词注音的声调：字来自 Unicode 的 [Unihan](https://www.unicode.org/charts/unihan.html)（Unicode-3.0），经 [mozillazg/pinyin-data](https://github.com/mozillazg/pinyin-data)（MIT）整理；词来自 [mozillazg/phrase-pinyin-data](https://github.com/mozillazg/phrase-pinyin-data)（MIT），本项目校订（`lexicon/tones.tsv`）。
- 表情列表来自 Unicode 的 [emoji-test.txt](https://www.unicode.org/Public/17.0.0/emoji/emoji-test.txt)，表情的中文关键词来自 [CLDR](https://github.com/unicode-org/cldr)（均为 Unicode-3.0）。
- 繁简转换的数据来自 [OpenCC](https://github.com/BYVoid/OpenCC)（Apache-2.0，1.2.0 版，未改动）：`STPhrases`、`STCharacters`、`TWVariants` 用于把输出转成繁体（与 OpenCC 的 s2tw 结果相同），`TSCharacters.txt`、`STCharacters.txt` 供学习把输入框里的繁体文字按简体读。
- 标点表、快速输入的表情和 LaTeX 表、Unicode 字符名数据来自 [Fcitx5](https://github.com/fcitx/fcitx5) 和 [fcitx5-chinese-addons](https://github.com/fcitx/fcitx5-chinese-addons)（LGPL-2.1-or-later，未改动）；输入法框架、标点、全角、简繁、快速输入、Unicode 输入和搜狗词库转换按它们的代码重写（先是 Kotlin，0.7.2 起是 Rust）。
- 生僻字屏蔽的分组：一、二、三级字取自 Unihan 的 kTGH（《通用规范汉字表》，Unicode-3.0），繁体字按上面 OpenCC 的 `TSCharacters.txt`。
- 拆字数据来自开放词典《汉语拆字字典》[kfcd/chaizi](https://github.com/kfcd/chaizi)（[CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)），按本项目的拼音数据给部件注音，未改动拆分；笔画表里一部分字的笔顺也是按它的拆分由部件拼出来的（改作，见下一条）。
- 自然码辅助码的码表是万象拼音（[amzxyz/rime_wanxiang](https://github.com/amzxyz/rime_wanxiang)，[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)）的 `ZRM-wanxiang.txt`，取自 [HowcanoeWang/rime-lua-aux-code](https://github.com/HowcanoeWang/rime-lua-aux-code)（MIT）转存的那份，未改动。
- 文字包（v5 起）里的其他辅助码码表，都转成了 `字=码` 的格式（转换程序 `lib/engine-rs/dict/src/aux_codes.rs`，来源和校验和在 `EngineDataPlugin.kt`）：
  - 魔然：[rimeinn/rime-moran](https://github.com/rimeinn/rime-moran) 的 `moran_chai.txt`，Copyright (C) 2024-2026 Project Moran，[CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/)。转后的 `auxcode-moran.data` 也按这份许可单独授权，只能非商业使用。iPhone 版的文字包里没有它。
  - 墨奇码：[gaboolic/moqima-tables](https://github.com/gaboolic/moqima-tables)（MIT，Copyright (c) 2024 gaboolic）。
  - 鹤形、虎码首末：取自万象拼音（[amzxyz/rime-wanxiang](https://github.com/amzxyz/rime-wanxiang)）`custom/aux_code.csv` 的「野鹤」「虎码首末」两列，万象拼音按 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 分发这个文件。鹤形是[小鹤音形](https://flypy.cc)（何海峰的方案）的双形，由 [qqj-jj/yehe](https://github.com/qqj-jj/yehe) 拆字；虎码的方案见 [tiger-code.com](https://www.tiger-code.com)。这两种码的原作者都没有另外说明许可；作者要求移除，就移除。
  - 五笔 86、98 前两码：由上面的五笔码表算出。
- 笔画（笔画输入、笔画查字、笔画筛选、字卡的笔顺）：每个字一种大陆笔顺，共 27,863 字，出自本项目维护的两份表。`lexicon/stroke-order.tsv`（7,838 个字和部件，每笔按具体笔形）最初取自 [cnchar](https://github.com/theajack/cnchar)（MIT，Copyright (c) 2017 - present theajack），之后由本项目按规范校正、补齐《通用规范汉字表》；`lexicon/stroke-kinds.tsv`（其余 20,025 字，只分横竖撇点折五类）由 [rime-stroke](https://github.com/rime/rime-stroke)（LGPL-3.0-only）的笔画推出，取大陆那一种，另用上面 chaizi 的拆分按部件拼、Unicode Unihan 的笔画数（Unicode-3.0）挑选。合起来的笔画表按 LGPL-3.0 发布；并进来的 CC BY 3.0 部分只是每笔属于哪一类，近乎事实，照 CC BY 3.0 署名并注明改作。
- 内置主题液态玻璃、霓虹赛博、国风·天青、机械键帽、奶油、护眼·纸色、多巴胺的素材都是本项目做的：图片由程序绘制，图标是手写的 SVG，按键音由脚本合成，以 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 授权。
- 自己统计和训练的部分：n-gram 和新词来自 [FineWeb](https://huggingface.co/datasets/HuggingFaceFW/fineweb)、[FineWeb-2](https://huggingface.co/datasets/HuggingFaceFW/fineweb-2)（ODC-By 1.0）和 [Common Crawl](https://commoncrawl.org) 的网页；
  句子模型（Apache-2.0）用 Qwen3.5-9B-Base（Apache-2.0）蒸馏，文件格式与结构沿用 [metasequoiaime/chinese-ime-lm](https://github.com/metasequoiaime/chinese-ime-lm)；手写模型只用合成笔迹训练（开源手写字体，另有全字库正楷体（数位发展部 CNS11643 全字库）、[霞鹜臻楷 Slab GB](https://github.com/lxgw/LxgwZhenKai)、[朱雀仿宋](https://github.com/TrionesType/zhuque) 三款印刷字体，OFL-1.1；以及 [Make Me a Hanzi](https://github.com/skishore/makemeahanzi) 和 [AnimCJK](https://github.com/parsimonhi/animCJK) 的笔画，Arphic Public License），
  由 [onnxruntime](https://github.com/microsoft/onnxruntime)（MIT）运行。
- 语音识别：[X-ASR](https://github.com/Gilgamesh-J/X-ASR)（Apache-2.0），编码器由本项目为带口音的普通话微调：训练语音用 [CosyVoice3](https://github.com/FunAudioLLM/CosyVoice)（Apache-2.0）合成并加上 [Common Voice](https://commonvoice.mozilla.org)（CC0），以 [AISHELL-1](https://www.openslr.org/33/)（Apache-2.0）和 [LibriSpeech](https://www.openslr.org/12/)（CC BY 4.0）防止原有能力退化；由 [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx)（Apache-2.0）运行。判断哪里在说话用安装包里的 [silero VAD](https://github.com/snakers4/silero-vad) v6.3（MIT，silero-vad v6.3 自带的 `silero_vad.onnx`，未改动），基础语音和增强语音共用。
- 增强语音包的识别模型：[Fun-ASR-Nano-2512](https://huggingface.co/FunAudioLLM/Fun-ASR-Nano-2512)（通义实验室 FunAudioLLM，Apache-2.0），它的语言模型基于 [Qwen3-0.6B](https://huggingface.co/Qwen/Qwen3-0.6B)（Apache-2.0）；本项目把音频编码器和适配器转成 GGUF 并量化为 q8_0，把语言模型转成 GGUF、词表裁到 58033 个、量化为 Q4_K_M（`qwen3-0.6b-q4_k_m-trim20k.gguf`）。由 [Fun-ASR](https://github.com/FunAudioLLM/Fun-ASR) 的运行时（`runtime/llama.cpp`，Apache-2.0，本项目改成库）在 [llama.cpp](https://github.com/ggml-org/llama.cpp)/ggml（MIT）上运行，矩阵乘法用 Arm 的 [KleidiAI](https://github.com/ARM-software/kleidiai) v1.24.0（Apache-2.0）；这些运行库随 arm64 安装包发布。增强语音包里带的是同一个语音整理模型，许可见下一条。
- 语音整理（去口头禅、加标点、写数字）的模型是本项目训练的：由 [Chinese ELECTRA](https://github.com/ymcui/Chinese-ELECTRA)（Apache-2.0）的 small 模型训练，数据是 [MagicData-RAMC](https://www.openslr.org/123/)（CC BY-NC-ND 4.0）的转写和它的整理稿（Qwen3.5 整理，其中一部分 Claude 校对）、[RealTalk-CN](https://huggingface.co/datasets/BAAI/RealTalk-CN)（CC BY-NC-SA 4.0）、[CS2W](https://github.com/guozishan/CS2W)（CC BY-SA 4.0，句子取自 RAMC）、[AliMeeting](https://www.openslr.org/119/)（CC BY-SA 4.0）训练集转写的整理稿（Claude 整理，0.7.0 起），以及 [FineWeb-2](https://huggingface.co/datasets/HuggingFaceFW/fineweb-2)（ODC-By 1.0）的句子按规则加上口头禅、改口和数字读法。因为用了只许非商业使用的数据，**两种语音包（基础和增强）都单独授权，仅供非商业使用（[CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/)）**；训练数据各有自己的条款，以各自的许可为准；应用的代码仍按 LGPL-2.1-or-later，文字包不受影响。
- 安装包和文字包里的模型和词库都没有用仅限科研或非商用的数据训练（语音包的整理模型见上一条）；[LCCC](https://github.com/thu-coai/CDial-GPT)只用来评测，CASIA 只用来评测和挑选手写模型的检查点、不用来训练，[KeSpeech](https://github.com/KeSpeech/KeSpeech) 只用来评测语音模型，不用来训练；语音识别编码器的口音微调版是在含 KeSpeech 的评测集上比较后选定的。
- 致谢：上面这些项目，以及 [Qwen](https://github.com/QwenLM)。

---

## Youmo IME

*幽默 (yōumò) means humor.*

A Chinese input method that runs **entirely offline**, on Android first, with a HarmonyOS version and an iPhone version: pinyin, nine keys, shuangpin, Wubi and other code tables, strokes, handwriting,
English, and offline voice input once the voice pack is imported (or the enhanced voice pack, which hears more accurately). It asks for no network permission; what you type and say never leaves the phone.

> Branched off [fcitx5-android](https://github.com/fcitx5-android/fcitx5-android); the [Fcitx5](https://github.com/fcitx/fcitx5) framework is ported here (from 0.7.2 in Rust, with the engine, one body of code for all three platforms),
> with its config files kept for the settings; the pinyin engine, language models and sentence models are its own. Not affiliated with Fcitx5, never merged upstream; report issues [here](https://github.com/Sraw/youmo-ime/issues).

### Features

- **Whole-sentence pinyin**: full pinyin and shuangpin (小鹤, 微软, 自然码, 首道, and 乱序17 on its own 17-key keyboard, or a scheme you import) on the full keyboard, 18 keys, 14 keys of two letters each or nine keys (`64426` is 你好), or with zhuyin on nine keys or the full Dachen keyboard; abbreviations, half-typed syllables; Chinese and English mixed (on the nine, 14 and 18 keys too, by the keys of the English letters); a key tapped off-centre is corrected by where the tap fell, and a key pressed twice, left out or swapped with the next can be too (off by default); aux codes (自然码, 魔然, 墨奇码, 鹤形, 虎码首末, the first two letters of 五笔, or a table you import) pick the first character after the pinyin; tap a word picked wrongly to pick it again, or a syllable for the other readings of its keys.
- **Stroke/tone filter**: after the pinyin or a code (Wubi, Cangjie and the rest), draw a stroke on the keyboard (horizontal, vertical, left-falling, dot, turning) to keep only the candidates whose first character starts with it; more strokes narrow it down further, so no paging for a character; the stroke can be a tone instead (ˉ ˊ ˇ ˋ), two fingers swiped sideways on the keys switching between the two (off by default; one or the other with glide typing). Under the expanded candidates a bar filters by tone, by stroke or to single characters, with this turned off too.
- **Models of its own**: pinyin and English n-gram models counted from web pages; two small sentence models reorder sentences by the text before, as much computing as the phone's processor suits picked on its own, the candidates ranked as a key is pressed and never jumping after a pause.
- **New words**: the last few years' words, curated one by one, updated with every release.
- **Handwriting**: tap the toolbar's handwriting button and write straight on the letters of the pinyin, table or zhuyin keyboard, tap it again to stop; one character at a time, read as a sentence, so a later character puts an earlier misread right; all 8,105 characters of the Table of General Standard Chinese Characters can be written.
- **Character and word cards**: long-press any Chinese candidate and its menu opens with the reading; tap it for the character's card (readings and words, radical, stroke order) or the word's (the word in pinyin and zhuyin, each character's reading). Candidates can show their pinyin or zhuyin (off by default).
- **Code tables**: Wubi (86 or 98), Cangjie, Erbi, Ziranma, Wubi-Pinyin, on the full keyboard, 18, 14 or nine keys; Wubi in whole sentences with no space between (off by default); candidates ordered by the text before, next-word suggestions; a slipped key that leads nowhere read by where the tap fell; a word typed a character at a time learned by itself.
- **Stroke input**: characters without pinyin, by tapping their strokes (horizontal, vertical, left-falling, dot, turning) in writing order on a keyboard of their own (one mainland stroke order a character); words by a few strokes of each character, the ones you pick moved up (not added by default: add it under the input methods).
- **English keyboard**: autocorrection (a slipped key read by where the tap fell), completions, next-word predictions.
- **Rare characters held back**: in the groups of the Table of General Standard Chinese Characters, the rare characters you never want kept out of every Chinese candidate, prediction and voice result, a whole group or one by one (off by default).
- **Glide typing**: one stroke for a word in English, pinyin, nine keys and the code tables (off by default).
- **Clipboard, toolbar, fields**: a clipboard entry cut into pieces, picked by taps or a sideways swipe and typed joined, with history of any length, favourites kept for good in folders of your own, searched by pinyin and filtered by numbers, links and addresses, and the panel locked open to paste several in a row; the toolbar's buttons and their order your own, a long press pinning one to either side; number and phone fields open a number pad, the symbol column of the number pad and the nine keys your own, URL and email fields offer suffixes and the addresses you typed.
- **Themes, long press and swipes, an edit menu**: themes made on the web theme maker (gradients, animated backgrounds, key sounds, your own icons), skins imported from Baidu, Sogou, iFlytek, Trime and FlorisBoard (the web theme maker opens them too), a little pet in a theme that moves as you type (it can stand on the keyboard, be dragged elsewhere, and do what you set for a tap, a double tap or a swipe), 12 new built-in themes; each key's long press and its up, down, left and right swipes edited on one page for every keyboard; swipe up on the space bar for select all, copy, paste and undo, up on backspace to clear, down to bring it back; 滑选 selects across lines.
- **Emoji and small tools**: emoji among the candidates, the emoji panel searched by pinyin; quick input keeps your own phrases, a tap types one when nothing is typed; characters typed by their parts (u…), sums worked out as you type them, the date and time from rq/sj/xq.
- **Your own keyboard layouts**: drag keys, change widths and merge keys in the web layout maker, for a 17-key or AZERTY board and the like, and import it to type pinyin, shuangpin, English or the tables on; the number pad and the symbols can be replaced too.
- **Split, one-handed and floating keyboards, physical keyboards**: portrait and landscape each pick normal, split, floating or one-handed, and each keyboard can be normal or split by itself; the floating keyboard is dragged and resized; an unfolded foldable or a tablet upright is laid out as landscape, with a number side area or two symbol columns beside the nine keys and other narrow keyboards, and half-typed pinyin kept through a fold, an unfold or a turn; with a physical keyboard, candidates show by the cursor.
- **Back and forth between the two input methods in use**: the globe key pressed after a pause goes back to the one used before, like Alt+Tab on a computer; learning Wubi or shuangpin, back to pinyin without passing English.
- **Three platforms, one engine**: Android, HarmonyOS and the iPhone run the same input engine written in Rust, so the same keys give the same candidates and the same learning, and a backup (`.youmobackup`) restores on any of them; the HarmonyOS and iPhone versions lack a few things (no voice input nor handwriting on the iPhone: its keyboards cannot use the microphone), see [鸿蒙版和 iPhone 版](docs/platforms.md).
- **Offline voice** (with the voice pack, on Android and HarmonyOS): hold the space bar or tap the microphone to talk, text appearing as you speak, or use the small voice keyboard that floats over the app; Mandarin and English mixed; fillers dropped, punctuation added, numbers written as usual, units as symbols if you like, and your own 「说法 → 写法」 rules; accented Mandarin understood too; letting go right after the last word keeps it, and quiet speech is heard (the sensitivity can be raised); noise with no human voice types nothing, and a car's low rumble does not drown you out; other apps' music paused while you talk; a word of yours written for its homophone where the sentence reads right; correct a word voice got wrong and it asks whether to remember it. A recent phone can take the enhanced voice pack instead (Fun-ASR-Nano), more accurate with new words and long sentences above all. No dialects yet.
- **Learns as you type**: your words and the order you pick them in, the common ones first; a passage typed whole a few times is offered on as you type its start; a long sentence in your dictionary is offered whole after its first 3 syllables; imported dictionaries (Sogou and others); 常用词 put first by you; long-press a candidate to delete, pin or block it, or move it past the first page, with an undo; what it learned is backed up on its own and can be restored on a new phone.

The [user's manual](docs/README.md) (in Chinese) covers every feature and setting.

### Accuracy

Pinyin top-1 (%), measured 2026-12-28 with neighbouring-key correction on (the app's default):

| | Main | Recent web | Chat | Dialog | New words |
|---|---|---|---|---|---|
| n-gram alone | 88.7 | 72.7 | 69.0 | 67.5 | 79.8 |
| with the small sentence model (the medium tier) | 90.7 | 76.5 | 71.6 | 71.0 | 79.0 |
| with the sentence models (the high tier) | 91.6 | 77.5 | 73.5 | 71.5 | 79.5 |

Nine keys, main set: 87.9%. English with one key in 25 slipping: 73.8% of slipped words corrected.

The new keyboards on the chat set (only sentences whose keys spell one reading, so not comparable with the table): 14 keys 61.5%, and 66.2% (taps a little off) to 67.7% (taps on target; these two measured at 0.7) when the tapped half of a key counts; 小鹤 shuangpin on 18 keys 63.6%, on 14 keys 52.0%, on nine keys 31.7%; nine-key pinyin 54.0%. Each keyboard keeps a slightly different set of sentences.

### Download

On an Android phone with Google Play, install it from [Google Play](https://play.google.com/store/apps/details?id=io.github.sraw.youmo): the text pack is downloaded by itself.

Or from GitHub: from the files at the bottom of the latest [release](https://github.com/Sraw/youmo-ime/releases/latest). A first install takes two:

1. **The APK**, `youmo-<version>.apk` (about 36.7 MB): install it first.
2. **The text pack**, `youmo-text-v<N>.youmopack` (about 243 MB, the dictionary and models): open the app and import it under **Settings → Resource packs**; the keyboard types only once it is there.

For voice input, download a voice pack too and import it the same way: `youmo-voice-basic-v<N>.youmopack` (about 131 MB), or the more accurate enhanced one, `youmo-voice-enhanced-v<N>.youmopack` (about 561 MB), one or the other.
Needs an arm64 phone on Android 10 or later. When no pack has a new version, an upgrade is the APK alone. Actively updated; the dictionary gets new words every month.

**HarmonyOS**: on Huawei's AppGallery in mainland China, for phones on HarmonyOS 6.0 and later. Search AppGallery for 「幽默输入法」, or open [its page](https://appgallery.huawei.com/app/detail?id=io.github.sraw.youmo). From 0.8.0 the text pack is installed with the app, so you can type right away. The `youmo-harmony-…-unsigned.zip` in Releases is the HarmonyOS package without a signature: a phone does not install it as it is, it is for those who sign it themselves. **iPhone**: iOS 15 and later, free on [the App Store](https://apps.apple.com/app/id6850463436) outside mainland China, not yet in it. How to install them and how they differ from Android: [鸿蒙版和 iPhone 版](docs/platforms.md).

**Desktop** (public beta): Windows 11 (x64), macOS (Apple silicon) and Linux, in the [v0.8.1 release](https://github.com/Sraw/youmo-ime/releases/tag/v0.8.1); [how to install them](docs/platforms.md).

### Next

- **Desktop**: voice input on Linux.
- **Store**: the iPhone version on the App Store in mainland China.

### Licences and data

- Code: LGPL-2.1-or-later. Building: [BUILDING.md](BUILDING.md); [privacy policy](PRIVACY.md).
- Dictionary, code tables and the base of the pinyin model: [libime](https://github.com/fcitx/libime) (LGPL-2.1-or-later), with typos and broken pieces taken out and some readings put right by this project (`lexicon/`).
- Wubi 98's table: the 98 Wubi group's [98wubi-tables](https://github.com/yanhuacuo/98wubi-tables) (Unlicense, public domain), with the words of libime's dictionary its 组词规则 can code added and typos and broken pieces left out, as for the other tables; Wubi-Pinyin 98's pinyin entries are libime's `wbpy`'s.
- Tones shown on the candidates: characters' from Unicode's [Unihan](https://www.unicode.org/charts/unihan.html) (Unicode-3.0) as [mozillazg/pinyin-data](https://github.com/mozillazg/pinyin-data) (MIT) lists them; words' from [mozillazg/phrase-pinyin-data](https://github.com/mozillazg/phrase-pinyin-data) (MIT), put right by this project (`lexicon/tones.tsv`).
- Emoji list: Unicode's [emoji-test.txt](https://www.unicode.org/Public/17.0.0/emoji/emoji-test.txt); their Chinese keywords: [CLDR](https://github.com/unicode-org/cldr) (both Unicode-3.0).
- Simplified/traditional conversion data: [OpenCC](https://github.com/BYVoid/OpenCC) (Apache-2.0, 1.2.0, unchanged): `STPhrases`, `STCharacters` and `TWVariants` to write traditional output (the same as OpenCC's s2tw), `TSCharacters.txt` and `STCharacters.txt` for learning to read traditional text in the field as simplified.
- Punctuation table, quick input's emoji and LaTeX tables, Unicode character names: [Fcitx5](https://github.com/fcitx/fcitx5) and [fcitx5-chinese-addons](https://github.com/fcitx/fcitx5-chinese-addons) (LGPL-2.1-or-later, unchanged); the input method framework, punctuation, full width, simplified/traditional, quick input, Unicode input and the Sogou dictionary converter are ported from their code (to Kotlin first, to Rust from 0.7.2).
- Rare character groups: levels 1 to 3 from Unihan's kTGH (the Table of General Standard Chinese Characters, Unicode-3.0), traditional characters by OpenCC's `TSCharacters.txt` above.
- Characters by their parts (拆字): the open 汉语拆字字典 [kfcd/chaizi](https://github.com/kfcd/chaizi) ([CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)), its parts read by this project's pinyin data, the splits unchanged; its splits also build some characters' stroke orders in the stroke table from their parts (an adaptation, see the next line).
- 自然码辅助码's table: 万象拼音's `ZRM-wanxiang.txt` ([amzxyz/rime_wanxiang](https://github.com/amzxyz/rime_wanxiang), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)) as [HowcanoeWang/rime-lua-aux-code](https://github.com/HowcanoeWang/rime-lua-aux-code) (MIT) keeps it, unchanged.
- The text pack's other 辅助码 tables (v5 on), each converted to `字=码` lines (by `lib/engine-rs/dict/src/aux_codes.rs`; sources and checksums in `EngineDataPlugin.kt`):
  - 魔然: `moran_chai.txt` of [rimeinn/rime-moran](https://github.com/rimeinn/rime-moran), Copyright (C) 2024-2026 Project Moran, [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/). The converted `auxcode-moran.data` is licensed apart from the app under the same terms, for non-commercial use only. The iPhone's text pack does not have it.
  - 墨奇码: [gaboolic/moqima-tables](https://github.com/gaboolic/moqima-tables) (MIT, Copyright (c) 2024 gaboolic).
  - 鹤形 and 虎码首末: from the 野鹤 and 虎码首末 columns of `custom/aux_code.csv` in 万象拼音 ([amzxyz/rime-wanxiang](https://github.com/amzxyz/rime-wanxiang)), which gives the file out under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). 鹤形 is the shape half of [小鹤音形](https://flypy.cc) (何海峰's scheme), its characters divided by [qqj-jj/yehe](https://github.com/qqj-jj/yehe); 虎码 is described at [tiger-code.com](https://www.tiger-code.com). The authors of the two codes state no licence of their own; either is removed if its author asks.
  - The first two letters of 五笔 86 and 98: from the 五笔 tables above.
- Strokes (stroke input, strokes after u, the stroke filter, a card's stroke order): one mainland order a character, 27,863 characters, from two tables this project keeps. `lexicon/stroke-order.tsv` (7,838 characters and parts, each stroke by its shape) was first taken from [cnchar](https://github.com/theajack/cnchar) (MIT, Copyright (c) 2017 - present theajack), corrected against the standard and filled to the Table of General Standard Chinese Characters since; `lexicon/stroke-kinds.tsv` (the other 20,025, in the five kinds only) is derived from [rime-stroke](https://github.com/rime/rime-stroke) (LGPL-3.0-only), its mainland order, built from parts by chaizi's splits above and chosen by Unihan's stroke counts (Unicode-3.0). The stroke table as a whole is LGPL-3.0; the CC BY 3.0 part in it is only which of five kinds each stroke is, close to a fact, credited and marked as adapted as CC BY 3.0 asks.
- The built-in themes 液态玻璃, 霓虹赛博, 国风·天青, 机械键帽, 奶油, 护眼·纸色 and 多巴胺: all their assets are made by this project (images drawn by a program, hand-written SVG icons, key sounds synthesized by a script), licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- Counted and trained by this project: n-grams and new words from web pages of [FineWeb](https://huggingface.co/datasets/HuggingFaceFW/fineweb), [FineWeb-2](https://huggingface.co/datasets/HuggingFaceFW/fineweb-2) (ODC-By 1.0) and [Common Crawl](https://commoncrawl.org);
  sentence models (Apache-2.0) distilled from Qwen3.5-9B-Base (Apache-2.0), in the file format and architecture of [metasequoiaime/chinese-ime-lm](https://github.com/metasequoiaime/chinese-ime-lm); handwriting recognizers trained on synthetic ink only (open handwriting fonts, and three printed ones under OFL-1.1: TW-Kai of the Ministry of Digital Affairs' CNS11643, [LXGW ZhenKai Slab GB](https://github.com/lxgw/LxgwZhenKai) and [Zhuque Fangsong](https://github.com/TrionesType/zhuque); and
  [Make Me a Hanzi](https://github.com/skishore/makemeahanzi)'s and [AnimCJK](https://github.com/parsimonhi/animCJK)'s strokes, Arphic Public License), run by [onnxruntime](https://github.com/microsoft/onnxruntime) (MIT).
- Speech recognition: [X-ASR](https://github.com/Gilgamesh-J/X-ASR) (Apache-2.0), its encoder fine-tuned by this project for accented Mandarin on speech synthesized by [CosyVoice3](https://github.com/FunAudioLLM/CosyVoice) (Apache-2.0) and [Common Voice](https://commonvoice.mozilla.org) (CC0), held to the original by [AISHELL-1](https://www.openslr.org/33/) (Apache-2.0) and [LibriSpeech](https://www.openslr.org/12/) (CC BY 4.0); run with [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache-2.0). What is speech is told by [silero VAD](https://github.com/snakers4/silero-vad) v6.3 (MIT, silero-vad v6.3's own `silero_vad.onnx`, unchanged) in the APK, for the basic and the enhanced voice alike.
- The enhanced voice pack's recognizer: [Fun-ASR-Nano-2512](https://huggingface.co/FunAudioLLM/Fun-ASR-Nano-2512) (Tongyi Lab, FunAudioLLM; Apache-2.0), its language model based on [Qwen3-0.6B](https://huggingface.co/Qwen/Qwen3-0.6B) (Apache-2.0); modified by this project: the audio encoder and adaptor converted to GGUF and quantized to q8_0, the language model converted to GGUF with its vocabulary trimmed to 58,033 tokens and quantized to Q4_K_M (`qwen3-0.6b-q4_k_m-trim20k.gguf`). Run by [Fun-ASR](https://github.com/FunAudioLLM/Fun-ASR)'s runtime (`runtime/llama.cpp`, Apache-2.0, made a library by this project) on [llama.cpp](https://github.com/ggml-org/llama.cpp)/ggml (MIT), its matrix products by Arm's [KleidiAI](https://github.com/ARM-software/kleidiai) v1.24.0 (Apache-2.0); these libraries ship in the arm64 APK. The enhanced pack carries the same polish model, licensed as the next item says.
- The voice polish model (fillers dropped, punctuation, numbers) is trained by this project from [Chinese ELECTRA](https://github.com/ymcui/Chinese-ELECTRA)'s small model (Apache-2.0) on [MagicData-RAMC](https://www.openslr.org/123/)'s transcripts (CC BY-NC-ND 4.0) and polished versions of them (by Qwen3.5, part of them checked by Claude), [RealTalk-CN](https://huggingface.co/datasets/BAAI/RealTalk-CN) (CC BY-NC-SA 4.0), [CS2W](https://github.com/guozishan/CS2W) (CC BY-SA 4.0, its sentences from RAMC), polished versions of [AliMeeting](https://www.openslr.org/119/)'s Train transcripts (CC BY-SA 4.0, by Claude; from 0.7.0), and [FineWeb-2](https://huggingface.co/datasets/HuggingFaceFW/fineweb-2) sentences (ODC-By 1.0) with fillers, take-backs and number readings inserted by rule. As it is trained on data allowed for non-commercial use only, **both voice packs (the basic and the enhanced) are licensed separately, for non-commercial use only ([CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/))**; each dataset's own terms still apply; the app's code stays under LGPL-2.1-or-later, and the text pack is not affected.
- No model or dictionary in the app or the text pack is trained on research-only or non-commercial data (for the voice pack's polish model, see above); [LCCC](https://github.com/thu-coai/CDial-GPT) is used only to evaluate, CASIA only to evaluate and to pick the handwriting recognizers' checkpoint, never to train, [KeSpeech](https://github.com/KeSpeech/KeSpeech) only to evaluate the voice models, never to train them; the recognizer's accent fine-tuning was chosen among versions on evaluation sets that include KeSpeech.
- Thanks to the projects above, and to [Qwen](https://github.com/QwenLM).
