# 用户验收测试（UAT）

这里的每一条测试都站在用户的角度：**在给定的情况下，用户做给定的操作，应该看到给定的结果**。
三个平台（安卓、鸿蒙、iPhone）用同一套用例：由共用的 Rust 代码定的只在那里断言一次，每个平台再验自己那一段
（见"共用的和平台自己的"）。安卓上能在 JVM 上完整断言的，搬到 Robolectric 上的整个键盘里跑（见"在 JVM 上断言的用例"），
设备上只留看胶水的冒烟。单元测试证明逻辑对，这里证明用户用起来对。

每条测试都是独立的：前提里写清从哪个状态开始、自己要先做什么准备，不依赖别的测试先跑过，
也不在乎别的测试跑没跑、留下了什么。可以只挑一条跑，也可以任意顺序跑。

## 文件

| 文件 | 范围 |
|---|---|
| [01-setup.md](01-setup.md) | 安装、向导、添加和排列输入法、切换输入法 |
| [02-keyboard.md](02-keyboard.md) | 全键盘的每个键、长按、滑动、网址邮箱框、网址和邮箱建议、括号成对、滑行输入、笔画筛选 |
| [03-t9.md](03-t9.md) | 九键键盘（拼音的九键、九键英文） |
| [04-panels.md](04-panels.md) | 数字键盘（含日期、时间、电话这些框自带的数字键盘）、符号面板、表情面板、表情拼音搜索 |
| [05-toolbar.md](05-toolbar.md) | 工具栏（含自选的工具栏按钮）、文本编辑、剪贴板（含最近和收藏、切词、历史上限）、状态面板（含 ⋯ 里的「切键盘」）、单手模式、悬浮键盘、计算结果 |
| [06-pinyin.md](06-pinyin.md) | 全拼：整句、简拼、纠错、模糊音、中英混输、笔画、联想、长按候选、学词、拆字、表情候选、自带日期时间、滑行、笔画筛选；拼音 18 键和 14 键 |
| [07-shuangpin.md](07-shuangpin.md) | 双拼 |
| [08-english.md](08-english.md) | 英文 |
| [09-handwriting.md](09-handwriting.md) | 手写 |
| [10-tables.md](10-tables.md) | 五笔、二笔、仓颉、自然码、五笔拼音 |
| [11-quick-unicode.md](11-quick-unicode.md) | 快速输入、Unicode 输入 |
| [12-voice.md](12-voice.md) | 语音输入（要语音包） |
| [13-words.md](13-words.md) | 词库页、用户词库、屏蔽词、导入导出、导入词库、导入的词、清空学到的、自定义短语、常用词 |
| [14-settings.md](14-settings.md) | 设置首页、通用输入、外观、按键、声音与振动、剪贴板与表情、实体键盘、界面语言、开发者、关于 |
| [15-privacy-backup.md](15-privacy-backup.md) | 隐私与权限、密码框和无痕、不用我的输入习惯、清掉最近、备份与恢复（含学到的合并、退回、自动备份） |
| [16-landscape-split.md](16-landscape-split.md) | 横屏、分体键盘、分体时其他面板靠边，竖屏、横屏键盘样式 |
| [17-hardware-keyboard.md](17-hardware-keyboard.md) | 实体键盘 |
| [18-lifecycle.md](18-lifecycle.md) | 转屏、切换应用、换输入框、引擎重启这些时刻 |
| [19-motion-notices.md](19-motion-notices.md) | 提示条（位置、替换、配色）、始终显示悬浮条、候选字号、主题里的宠物 |
| [20-accessibility.md](20-accessibility.md) | 读屏：开着 TalkBack 探索触摸每个键盘、表情/颜文字/符号面板的格子、长按候选的菜单（读的话、节点框、焦点） |
| [21-guide.md](21-guide.md) | 新装的引导（启用、选为默认、导入文字包、选中文输入法、功能介绍）、升级后的版本介绍、关于里的版本介绍 |
| [22-terminal.md](22-terminal.md) | 终端（Termux、ConnectBot）：收到的字节、括号、粘贴、撤销、不学、半角标点 |
| [fixtures/](fixtures/) | 测试页 `fields.html` 和导入用的词表 |

大词库用例（WD-14d、14h、TBL-12c 发版时用发布包脚本跑，平时不跑；14i、14s 等搬到 JVM 的用 fixtures 里的 big-words.txt 或小词表，不要它）要雾凇拼音（[rime-frost](https://github.com/gaboolic/rime-frost/releases)）发布的
`frost_dict_for_fcitx5.txt`，约 89 MB，不放进 fixtures：下载后用环境变量 `UAT_FROST=<路径>` 指给脚本。用例里的数
（1914461 个词、176 行读不懂）出自 SHA-256 为 `86473190c505691c7f1ef7b87345a16b555c75fea30527f472a151b6eb1ad41f`
的那一份（1914637 行），脚本先核对哈希，对不上记为 Blocked；换新版时连同用例里的数一起改。

### 量 Java 堆

每次读数前先让应用做一次垃圾回收：以 root 给它发 SIGUSR1（模拟器上 adbd 是 root，
直接 `adb shell 'kill -10 $(pidof <包名>)'`），等 1 秒，再看 `adb shell dumpsys meminfo <包名>` 里 App Summary 的 Java Heap。
不先回收会读到后台工作留下的、还没回收的垃圾（实测 130 MB，一秒后 60 MB）。第一次读数常偏高，不算；比的是后 4 次的中位数。

用户文档（[`docs/`](../docs/README.md)）说应用该怎样，这里的预期就照它写；两者不一致时，先弄清哪边错了，
改对的那边，不要只改测试迁就现状。

## 一条测试的格式

```
### PY-01 [P0] 空格上屏整句首选
- **前提**：B0。
- **操作**：在「普通文本」框依次点 n i h a o，再点空格。
- **预期**：框里是「你好」。
```

- **编号**：`<区域>-<序号>`，区域见各文件开头；编号定下就不改，删掉的测试编号不再复用。
- **级别**：`[P0]` 是每次发版都要过的主要路径（冒烟时只跑 P0）；`[P1]` 是其余的；`[P2]` 是少见的细节（外观、少用的选项），发版时也跟着功能区跑。发正式版时跑全部 P0，
  加上上一版以来改过的功能区（上面文件表的一行）里的全部用例，结果记在 `runs/v<版本>.md`，有失败或阻塞不发版。
- **前提**：从哪个基线开始（见下），加上这条测试自己的准备。准备步骤也是测试的一部分：做不到就记"阻塞"，
  不算通过。
- **操作**：用户做的事，一步一步写到能照着做。「点」是手指点屏幕键盘，「按」是按实体键盘，
  「长按」是按住约 1 秒。
- **预期**：用户看得到的结果。"框里是「X」"指整个输入框的内容正好是 X（不多不少）。

## 基线状态

**B0（默认状态，竖屏）**
1. 设备系统语言为简体中文，竖屏，没有接实体键盘。
2. 装的是要测的那一版，导入了文字包（语音的测试还要语音包），并且是"重置"后的状态（见下）：默认设置、
   默认的两个输入法（拼音、英文，拼音在前）、没有学到或添加的词、剪贴板历史为空。
3. 幽默输入法已启用并设为当前键盘。
4. 浏览器里打开了测试页（见下），点了「普通文本」框，屏幕键盘已弹出，当前输入法是拼音，键盘上方是工具栏。

默认设置里只改一项：**输入法 → 英文 → 句首自动大写** 关着（用例里的英文按小写写；`uat.py` 的安卓、iOS 驱动每条用例前都这样设好；鸿蒙驱动只在带应用数据组的 UAT 包上设得好，不带时键盘读不到 App 写的设置，句首自动大写还是开着；手工照做时先关掉），要大写的用例在前提里自己打开。

默认的性能档位是「自动」。用例里没学过时的首选按高档写，JVM 回放也按高档跑；
M6 模拟器上自动即高，在自动定成中档或低档的机器上手工照做，先在 **通用输入** 里把 **性能档位** 选成「高档」。

**B0-横屏**：B0，再把设备转成横屏（关掉自动旋转时，用系统的旋转按钮或 `adb shell settings put system user_rotation 1`），
重新点一下「普通文本」框。

**B0-14键**：B0，然后在 **输入法 → 拼音** 里把 **键盘** 选成「14 键」，回测试页点「普通文本」框。

**B0-拼音18键**、**B0-注音九键**、**B0-注音全键盘**：同 B0-14键，**键盘** 选成「18 键」「注音九键」「注音全键盘」。

**B0-18键**：B0，在 **输入法** 里添加"双拼"，然后在 **输入法 → 双拼** 里把 **方案** 选成"自然码"（新装默认是小鹤）、**键盘** 选成「18 键」，回测试页点「普通文本」框，换到双拼。

**B0-九键双拼**：同 B0-18键，**键盘** 选成「九键」。

**B0-手写**：B0，点「普通文本」框，点工具栏的 **手写**（按钮亮起，字母变淡；见 09-handwriting.md）。手写开关记在设置里，脚本在每条之间把它按基线开或关。

**B0-设置**：B0 的第 1–3 步，然后打开"幽默输入法"应用，停在设置首页。

**B-IF（编码行在输入框里）**：B0，然后在 **外观 → 大小与样式** 里把 **编码行** 选成「输入框里（实验性）」，在弹出的说明上点 **确定**，回测试页点「普通文本」框。
LC-01/03/04 的「不留字母」是 B0 下的；B-IF 下由 LC-21 起的几条代替（dev/design/061-code-in-field.md §9）。

前提里写"B0，另外……"的，先到 B0，再做"另外"的部分。

### 重置

把应用恢复成刚装好、导入过资源包的样子（不用卸载重装）。资源包（文字包约 311 MB、语音包约 185 MB，
`./gradlew :app:packs` 打在 `app/build/packs/`）每台设备只导入一次：

```sh
uat/tools/uat.py packs --port 5554    # 装 debug 包并导入两个包（版本相同、文件也和上次导入的相同才跳过）；--no-voice 只导文字包
```

它走 debug 包里只认 shell 的导入口（`PackImportProvider`，`content://<包名>.uat.packs`）：`content write` 把包写进 App 的缓存，
`content call --method import` 交给和「资源包」页同一个 `PackStore.import`（签名、每个文件的 SHA-256、格式号都照查），
`--method state` 查每个包的状态。debug 包信任仓库里的测试密钥和正式密钥。
开发时重做的包版本号不变（`packs.properties` 只在发版时升），所以运行器每导入一个包就在设备上记下它的文件 SHA-256
（`/data/local/tmp/youmo-uat-packs/<包>.sha256`），版本相同但文件变了也会重导。标记里还记着这次导入在 App 里的代号（`files/packs/<包>/current`），在「资源包」页手动导入过别的文件，代号就变了，下次运行也会重导，不用手动删标记。

重置时不能用 `pm clear`：它连资源包一起删，每条用例再导一次要多好几秒。debug 包可以 `run-as`，运行器就先停掉输入法、
`am force-stop`、收回录音权限、删掉外部存储里 App 的目录，再用 App 自己的身份删掉数据目录里除 `files/packs` 以外的一切（设置、词、剪贴板、主题），
效果和 `pm clear` 一样，只留下资源包：

```sh
P=io.github.sraw.youmo.debug; IME=$P/org.fcitx.fcitx5.android.input.FcitxInputMethodService
adb shell "ime disable $IME; am force-stop $P; pm revoke $P android.permission.RECORD_AUDIO; rm -rf /sdcard/Android/data/$P/*"
adb shell "run-as $P sh -c 'find /data/user/0/$P -mindepth 1 -maxdepth 1 -exec rm -rf {} + ; cd /data/user_de/0/$P && find . -mindepth 1 -maxdepth 1 ! -name files -exec rm -rf {} + ; cd files && find . -mindepth 1 -maxdepth 1 ! -name packs -exec rm -rf {} +'"
printf '%s\n' '<map>' '<boolean name="guide_pending" value="false" />' '<boolean name="intro_never" value="true" />' '<string name="intro_seen"></string>' '</map>' |
  adb shell "cat > /data/local/tmp/youmo-guide.xml && chmod 644 /data/local/tmp/youmo-guide.xml"
adb shell "run-as $P sh -c 'mkdir -p /data/user/0/$P/shared_prefs && cp /data/local/tmp/youmo-guide.xml /data/user/0/$P/shared_prefs/${P}_preferences.xml'"
adb shell "ime enable $IME; ime set $IME"
```

`youmo-guide.xml` 那三项把引导和版本介绍记成已经走过（经管道直接写到手机上，电脑上不留文件；`chmod 644` 让 App 的身份读得到）：留着资源包、清掉设置的 App 会被当成升级上来的（21-guide.md），一打开就先出版本介绍。21-guide 的用例各自再写它要的状态。

发布包不能 `run-as`：`UAT_BUILD=release` 时仍 `pm clear`，再从「资源包」页经系统文件选择器导入文字包（用发布密钥签的包，
`local.properties` 有 `youmo.packKey` 时 `:app:packs` 打出的就是）。之后第一次弹出键盘时引擎要准备数据，
等候选能出来再开始。重置的最后照用户的做法在 **输入法 → 英文** 里关掉 **句首自动大写**（基线状态只改的那一项；debug 包的在上面的设置文件里）。测"第一次打开"向导的那几条要真正卸载重装，前提里会写。

### 测试页

[`fixtures/fields.html`](fixtures/fields.html) 有测试用的各种输入框，用例里用「」里的名字指它们：
「普通文本」「句子」「聊天」「密码」「网址」「邮箱」「数字」「电话」「搜索」「下一项」「不要提示」「长文本」，
还有预填好文字、给复制用的「链接」（带跟踪参数的网址）和「短词1」–「短词5」（公园、今天、天气、我们、一起）。
它们的 id 依次是 `text` `sentence` `chat` `password` `url` `email` `number` `tel` `search` `next` `nosuggest` `long`
`link` `clip1`…`clip5`（`#clips` 一起显示那五个短词框）；「会换类型的框」是 `changing`，「有字才发送的框」是 `returnkey`；
地址后加 `#<id>`（例如 `fields.html#chat`）只显示那一个框，放在页面最上面（「聊天」框在最下面，见下）；在已经打开测试页的标签里改 `#<id>` 也马上生效。

在电脑上起一个本地网页服务，转发到手机，用手机的 Chrome 打开：

```sh
python3 -m http.server 8000 --bind 127.0.0.1 -d uat/fixtures &
adb reverse tcp:8000 tcp:8000
adb shell am start -a android.intent.action.VIEW -d http://127.0.0.1:8000/fields.html
```

网页服务只在本机的 127.0.0.1 上（`adb reverse` 用的就是它），局域网里别的机器访问不到；测完在同一个终端里用 `kill %1` 停掉它（`jobs` 能看到它的编号）。

`uat.py` 打开测试页前（`open_page`，`reset` 也经过它）会自己确认这一步：本机这台模拟器对应的端口（5554 → 8800，5556 → 8801）上没有服务就起一个（进程结束时停掉），`adb reverse` 没设就设上。所以 `up`、`packs` 之后单独调用 `reset` 也能打开测试页，不会再出现 `ERR_CONNECTION_REFUSED`。

「聊天」框按回车或点"发送"后会把内容记进它的记录并清空，像聊天应用发出一条消息；`fields.html#chat` 时它和"发送"按钮贴在页面底部，键盘弹出后紧贴键盘上沿，像聊天应用的输入栏。
「搜索」框按回车会执行搜索：搜的词写在框下面，框失去焦点，键盘收起。

### 测试宿主

测试页是 WebView 里的网页框，有几样它给不了：回车是"下一项"并真的跳到下一个框（WebView 不理输入法的"下一项"）、
"不要个性化学习"的框（`IME_FLAG_NO_PERSONALIZED_LEARNING`，无痕标签页的框就这样）、标成敏感的剪贴板内容
（`ClipDescription.EXTRA_IS_SENSITIVE`，密码管理器复制密码时这样标）。这些用调试包里的原生输入框
`TypingHostActivity`（`app/src/debug`，不导出，用 root 起）：

```sh
adb shell su 0 am start -n io.github.sraw.youmo.debug/org.fcitx.fcitx5.android.input.TypingHostActivity --ez next true
#   --ez next true：「第一项」（回车是下一项）和下面的「第二项」；--ez noLearning true：不要个性化学习；
#   --es sensitiveClip mima1234：打开时把这段文字标成敏感放上剪贴板
#   --es clip <文字> --ei clipTimes 3000：打开时把这段文字重复 3000 遍放上剪贴板（像别的应用复制那样，不标敏感）
```

（模拟器上 `adb root` 之后直接 `adb shell am start …`；脚本里是 `open_host(d, next=True)` 这样。）真机上也可以照用例里写的，
用 Chrome 的无痕标签页、真的密码管理器。KB-21、PR-07、PR-08、PR-12 原来用它，现在都在 JVM 上断言（`needs="jvm:…"`）；
脚本里现在只有 TB-54 用它放几十万字的剪贴板（JVM 上没有 binder 的限制）；宿主也留给手工在设备上看这几种框。

## 设备

| 测试 | 设备 |
|---|---|
| 大部分 | 真机或 Android 模拟器（arm64-v8a 镜像，装的就是发布用的 arm64 包；Apple 芯片上原生跑）。发版前至少在一台真机上跑一遍 P0；语音的 VO-23、VO-24、VO-26 也在真机上照「操作」跑（时间戳、开麦前的全零、真实的小声，片段麦克风测不到），VO-55 在真机上量松开到出字的时间（模拟器上只是中位数 ≤ 1500 ms 的粗线） |
| 实体键盘（17） | 真机接蓝牙或 USB 键盘；或者模拟器加一个 uinput 键盘（见 [17-hardware-keyboard.md](17-hardware-keyboard.md) 开头）。模拟器有自己的内核，和别的用例同一台设备上跑；**只在模拟器里造虚拟键盘**（容器类设备如 redroid 和宿主机共用内核，造出来的键盘宿主机也会收到） |
| 横屏与分体（16） | 屏幕横过来宽度不少于 600 dp 的手机或平板，模拟器也行 |
| 宠物的内存（MN-31） | 默认模拟器（测试页要 API 34+）；预算按它的 heapgrowthlimit 定，低端机的 3 MB 预算要在 ≤192 MB 的镜像上量 |
| 用 node 做样本的（ST-203、ST-215） | 任何模拟器；跑 `uat.py` 的电脑要装 node（ST-203 用 `web/theme-maker/tools/make-skin-fixtures.mjs` 做加密的搜狗皮肤，ST-215 还要先 `./gradlew :lib:keyboard-scene:youmoEngine`）；没有 node 时记阻塞 |
| 语音（12） | 真机，有麦克风，导入语音包；arm64 debug 包导入语音包后也能在模拟器上跑（片段麦克风，见「实体键盘和语音」） |

模拟器快照里装了浏览器"WebView Browser Tester"（`org.chromium.webview_shell`），测试页在它里面打开（`am start -a android.intent.action.VIEW -d <地址> -n org.chromium.webview_shell/.WebViewBrowserActivity`）。

## 在哪跑

每条用例按它检查的东西归一类，`needs=` 写它在哪跑（2026-10 F1 逐条分过，分类和理由见各条的 **JVM** 行）：

| 类 | 在哪 | 写法 | 例子 |
|---|---|---|---|
| 引擎和共用的规则（多半标 `[共用]`） | `:lib:ime-eval:uatTest`（真数据：EngineReplay 只有引擎，HostReplay 加宿主的标点、简繁、快速输入、面板、虚拟时钟），都跑 Rust 引擎；或 lib/engine-rs 自己的测试（规则层的成对符号、语音的接缝） | `.md` 写 **JVM** 行，测试方法标 `@Uat`，Rust 的在 `#[test]` 上一行写 `// @Uat("…")`；脚本里不用登记 | 整句、学习排序、标点、快速输入、九键连按 |
| 界面 | `:app:testDebugUnitTest` 的 Robolectric + Roborazzi（`uat/*UatTest`、`KeyboardHarness`、`*KeyboardScreenshotTest`） | 同上 | 键盘样子、状态面板、设置页、词库页、横屏/分体 |
| 只能在设备上 | 模拟器 | 不写 `needs=` | 真窗口和 insets、系统界面（向导、输入法选择框、导航栏、TalkBack）、麦克风、真实体键盘、安装/升级/降级、杀进程、转屏和切应用、锁屏、内存和堆 |
| 冒烟 | 模拟器，另有 JVM 断言 | 不写 `needs=`，`.md` 有 **JVM** 行并写"设备上留作冒烟" | 每区一条胶水最重的 |

搬到模拟器时（2026-11）设备上跑的是下面这些（redroid 上的 33 条，加上原来单独在模拟器上跑的实体键盘 17 条），之后只零星补过几条（PAN-35、T9-71）。这张表不是全部：之后的用例 JVM 断言什么、设备上还看什么写在各条的 **JVM** 行，现在的条数见下面「现在共 … 条」一行。

| 类 | 用例 |
|---|---|
| 只能在设备上（17） | KB-31、LC-01、LC-02、LC-03、LC-08、LC-10、LC-11、LC-13、PR-34、PY-96、SET-01、SET-09、ST-09、ST-26、ST-39、TB-22、TB-41 |
| 冒烟（13） | KB-01、PY-01、T9-02、EN-02、HW-03、TBL-01、TB-08、PR-03、PR-10、LS-03、QU-01、WD-03、ST-29 |
| JVM 断言了一部分、设备上照跑（10） | EN-19、TB-23、WD-37、WD-39、WD-42、T9-60、T9-71、PY-109、ST-48、PAN-35 |
| 实体键盘（17） | HK-01、HK-03、HK-03c、HK-03d、HK-17、HK-24、HK-29、HK-35、HK-36、HK-37、HK-39、HK-40、HK-41、HK-42、HK-43、HK-44、HK-45 |

新用例先想能不能在 JVM 上断言；只有落在"只能在设备上"那几类的才写设备脚本。一条既有引擎半又有界面半时两半各写一个测试，
不因为"界面那半 JVM 没断言"把整条留在设备上。
这十条 JVM 上有测试，剩下的那半还在设备上：EN-19 的打字结果（「hello 」「abc hello 」、退格、逗号）JVM 上断言，设备上只看候选栏不出联想词；TB-23 的 Robolectric 转屏不重排已显示的悬浮键盘，JVM 上是转屏后新起的键盘读回位置。WD-37 的读完前不能导入导出 JVM 上断言，设备上走系统的文件选择器、真的导入导出文件；WD-39、WD-42（常用词）的排序和确认框 JVM 上断言，设备上从真的文件选择器导入、导出，看真引擎的候选。T9-60（注音九键）、PY-109（大千）的键盘排列和引擎 JVM 上断言，设备上看真引擎、真数据打出的码行和候选；ST-48（浮条）的出现、位置和触摸区 JVM 上断言，设备上看真窗口里应用的输入框排到哪里、浮条能不能点。PAN-35（数字框打 -）的键盘和发出的键 JVM 上断言，设备上看真的网页框和 EditText 收没收到。T9-71（一个字的文字像键角小字）的画法 JVM 上断言，设备上经设置页真的设好，量真字体画出的墨迹。原先还没搬的 EN-11、PY-87、T9-31 已于 2026-10-31 整条搬到 JVM。ST-26（动画）和 LC-10（引擎重启）要在 main 代码里加口子（IdleUi/InputWindowManager 的动画、HostDaemon 的引擎工厂）才能上 JVM，先算在"只能在设备上"。

平时模拟器跑这些；发版时跑 `uat.py release`（见「自动跑」）：正式包上跑这些，再加上面 `release,scripted:` 的三条大词库用例，然后在 debug 包上跑 `debug:` 和 `novoice:` 的那些；`jvm` 的 run 文件也要绿。

## 自动跑（模拟器）

`uat/tools/uat.py` 在 Android 模拟器上照用例操作、读回结果；用例脚本在 `uat/scripts/<文件名>.py`，一个 .md 一个，
**.md 仍是准绳**：脚本照前提/操作/预期做，做不到就记"阻塞"并写原因，不放宽预期。每条用例都要有脚本：.md 里有、
脚本里没有的编号，跑的时候记 **阻塞「没有脚本」**，不会从结果里消失。合并过的长用例在每一段前用 `d.step("…")` 起名，
失败或阻塞时结果写"「那一段」这一步：……"。

有些用例有自己的地方跑，用 `needs=` 标出来；在模拟器上它们不跑、不先重置，结果里不算"跳过"，单列在
**「在别处跑」**一节（汇总写"另有在别处跑 N 条，不计入"）：

| `needs=` | 在哪跑 | 例子 |
|---|---|---|
| `voice:…` | 导入了语音包的 debug 包（默认就是；`--no-voice` 时、发布包上在别处跑：发布包没有片段麦克风） | 12 语音、PR-110 |
| `voicefun:…` | 导入了增强语音包的 debug 包（`uat.py run --voice-fun`）；这时基础语音包的 `voice:` 用例在别处跑，`voice,either:` 的两种包上都跑 | VO-60、VO-61、VO-64、VO-73–VO-76（either：VO-71、VO-72、VO-77） |
| `novoice:…` | 没导入语音包的 debug 包（`uat.py run --no-voice`，`uat.py release` 的 debug 包那一段）；用例中途自己导入基础语音包看变化，最后在 `finally` 里用 `drop_voice` 删掉，下一条照样没有语音包；平常带语音包的一轮里在别处跑 | ST-250、VO-34 |
| `debug:…` | debug 包（默认的 `uat.py run` 就是；`UAT_BUILD=release` 时在别处跑）：脚本要用 `run-as` 直接改 App 的设置文件、放进或删掉它的文件，或要 debug 包里的探针。一般不用写：`uat.py` 从脚本调用了什么自己认出来（`mark_debug`），原因也由它写；正式包上另有走法的帮手和用例标 `@both_builds`。用例的 .md 里要有「**注**：脚本在 debug 包上跑……」一行，多了少了 `uat.py counts` 都报错 | KB-351、GD-01、ST-164、LC-38（`uat.py list` 列出全部） |
| `release:…` | 发版时手动（要上一版正式包或两个版本的包） | PR-13、PR-14、PR-35、PR-36、PR-37、TBL-43、TBL-103、TBL-110、QU-20、ST-82、ST-85、TB-76、ST-226、ST-229、SET-16、ST-264、LC-39、SET-17、SET-42、SET-43、SET-29、SET-30、SET-31、SET-33、SET-34、SET-35、PR-75、PR-85、PR-87、ST-561 |
| `release,scripted:…` | 发版时用发布包脚本跑（`UAT_BUILD=release` 时脚本照跑，平时不跑；要雾凇拼音，一条三四分钟） | WD-14d、WD-14h、TBL-12c |
| `manual:…` | 真机或手工 | HK-03a、HK-03b、HK-30、HK-33、MN-13、SET-11、ST-56、ST-57、ST-58、QU-24、ST-68、ST-69、ST-70、ST-73、ST-74、TB-53、VO-37、ST-75、ST-76、ST-77、ST-78、ST-79、ST-80、ST-81、TB-46a、PR-51、ST-83、ST-84、ST-86、ST-87、ST-88、ST-89、ST-91、ST-92、ST-93、ST-94、ST-102、ST-103、KB-84、ST-111、WD-49、PR-52a、ST-116、KB-88、VO-40、PY-121a、LC-33、ST-131、ST-141、ST-189、ST-190、PY-156、ST-224、ST-246、ST-247、ST-249、TB-90、ST-252、ST-262、ST-263、KB-142、TB-88、TB-89、ST-25、MN-42、TBL-81、PR-05、TB-92、PR-79、PR-81、PR-82、PR-83、PR-86、PR-89、SP-90、SP-91、SP-92、PY-183、TBL-88、PAN-44、ST-261、ST-265、ST-266、LC-40、HK-54、TB-324、ST-410、ST-480、ST-481、ST-482、ST-483、ST-484、ST-485、ST-486、ST-487、ST-488、ST-532、ST-560、TB-401、SET-45、SET-46、ST-735 |
| `ios:…` | iOS 的 XCUITest 和单测（`ios/tools/sim-test.sh`，.md 的 **iOS** 行写是哪几个）：用 `IosDriver` 的步骤做不到的 iOS 自己的用例，`platforms="ios"` | PAN-60、PY-200、TB-110 |
| `jvm:<测试>` | JVM 上的测试（.md 有 **JVM** 行、脚本里没有这条的，`uat.py` 自动按 jvm 算，测试名从 `@Uat` 读；`:app:testDebugUnitTest`、`:app:testDebugUnitTestAt29` 的 Robolectric，`:lib:ime-eval:uatTest` 的引擎回放，`:lib:ime-core:test`，`:lib:engine-binding:test`，`:lib:keyboard-scene:jvmTest`，和 lib/engine-rs 的 `cargo test`），`uat.py jvm` 记录 | T9-01、PAN-09、ST-01、MN-20 |

`skip:…`／`block:…` 只留给别的原因，记"跳过"／"阻塞"。

`uat.py harmony-unit` 只认干净的当前提交：先提交，再跑 `harmony/tools/harness.sh`，再记录；带未提交改动跑的（`-dirty`）和别的提交的结果都不收。
它记的是全部 `needs=harmonyunit` 的用例，没有结果的记"阻塞"，命令以失败结束。所以只跑一条（`harness.sh <类>/<用例>`）是写测试时用的，要留记录就整套跑。

### 共用的和平台自己的

打出什么字、候选怎么排、手势认成什么、设置存成什么，三个平台用的是同一份 Rust 代码。这样的用例算**共用**，不算安卓的；
平台之间只比各自要做的那一段。每条用例是下面四种之一：

| 种类 | 怎么认 | 每个平台还要做什么 |
|---|---|---|
| 共用 | **预期** 里的每一句都由三个平台都跑的代码定，而且那里有测试断言它。标题写成 `### PY-02 [P0] [共用] 整句` | 不用再做 |
| 规则共用，平台各有一段 | 那里有测试标了这条的 `@Uat`，但 **预期** 里还有要平台自己做到的：点按送没送到、输入框里真的变没变、键盘和页面上写没写、画没画，这是哪种输入框（密码、网址、不记录）认没认对。标题不加记号 | 各自验自己那一段 |
| 平台自己的 | 没有共用的测试标它 | 每个有这个功能的平台各自验整条 |
| 没有这个功能 | `uat/platforms.tsv` 里写着哪个平台没有、为什么 | 不算缺 |

- "三个平台都跑的代码"指 `lib/engine-rs` 里的 backup、board、core、dict、host、kernel、pack、replay、scene、settings、voice、zip
  （iPhone 没有语音输入，不用 voice），测试写 `// @Uat("…")`；还有 `:lib:ime-eval:uatTest`，它用真数据跑同一个 Rust 引擎和宿主。
- 只有 ffi、ffi-ohos、voice-ohos、ffi-ios、typist、themes、kept 的测试标着的用例，不算那个平台断言过：它们测的是接口，走不到平台的代码，
  表里另列「只测了接口」，仍在「还缺」里。
- 只在安卓的壳里断言的（Robolectric、`KeyboardHarness` 配假引擎）不算共用，看着再像规则也不算：给那条规则在 Rust 里补一个小测试，三个平台就都有了。
- 平台自己那一段验过没有，看两处：那个平台自己的测试标了这条的 `@Uat`（安卓的 JVM 测试、鸿蒙的 harness、iOS 的 XCTest 和 XCUITest），
  或者脚本的 `platforms=` 里有它、在它上面真的跑。**iOS** 行只写了测试名的，不表示每一步都断言了，盖住哪几步看那个测试。手工的（`manual:`）、没有脚本的、发版时手动的都不算验过。
  平台自己的脚本另有编号，盖住安卓哪几条写在 `case(…, covers="TB-08 TB-70")` 里，那几条就算那个平台验过：只写脚本真的断言了其中一段的，
  新写的在那条用例的 **鸿蒙**（**iOS**）行里说明没盖住哪几步；没有这样一行的，盖住多少看那个脚本。
- 只有一个平台有的用例，脚本写 `platforms="harmony"` 或 `"ios"`；安卓独有的写进 `platforms.tsv` 的另外两个平台。
- 功能在一个平台上做出来了，把它从 `platforms.tsv` 拿掉，它就变成那个平台还缺的。
- 还没做的，原因里写缺口的号（`P9`），`lib/engine-rs/platforms/platforms.tsv` 里要有它那一行；补上以后两处一起删，漏了一处 `cargo test -p youmo-platforms` 就报错。
- 「还缺」的条数只许减少：`uat.py` 的 `UNSHOWN` 记着每个平台现在几条，多了 `uat.py counts` 就报错，少了要把数字改小。所以新加的用例在三个平台上都要有测试，或者在 `platforms.tsv` 里写明为什么没有。

`uat.py counts`（CI 跑）守着这些：标了 `[共用]` 却没有共用的测试标它、`platforms.tsv` 里写了没有的用例、脚本说在一个平台跑而
`platforms.tsv` 说它没有、标了 `[共用]` 而 `platforms.tsv` 说有两个平台没有（那是一个平台独有的），都报成问题。`uat.py counts --gaps android|harmony|ios` 按 P0、P1、P2 列出一个平台还缺的。

### 三个平台

脚本对设备只经驱动接口 `Driver` 做事（`uat.py` 的 `DRIVER_STEPS`：点键 `type`/`press`/`space`、读候选 `cands`、选词 `pick`、
码行 `preedit`、框里的字 `field_text`/`expect_field`、`clear`、`shot`、打开测试页的框 `open_field`、`step`）。Android 的驱动是
`Device`（adb + Dumper）；`IosDriver` 是 XCUITest 命令循环（`ios/UITests/UatLoop.swift`，命令和回答经文件 `<n>.cmd`/`<n>.out`），
键、候选、输入框只按无障碍 id 找（`key-<键>`、`cand-<序号>`、`field`、`preedit`），每条用例前重开 App、清掉学到的词；
`HarmonyDriver` 用 `hdc shell`：`uitest uiInput click` 点、`uitest dumpLayout` 读候选（`cand-<序号>`）、码行（`preedit`）和 App 页的框
（`try-lines`）；键盘是一块画布，没有逐键的节点，键的位置读键盘自己写进 hilog 的 `key <id>=左,上,右,下`（画布 `keyboard` 里的像素，
每换一次布局写一遍），每条用例前清掉 App 的数据、重开 App、点框、`ime -s` 切到我们的输入法。清数据分两步：`bm clean -d` 清 App 和键盘自己的沙箱；
学到的词和设置在数据组里，`bm clean` 不清，由 debug 包自己清（`aa start … --ps uat reset`，`UatReset.ets`），只留文字包。release 包不认这个参数，用例记"阻塞"。

iOS 上跑：`ios/tools/build.sh`，`xcrun simctl clone <一台> <名字>` 弄一台自己的模拟器，再
`uat.py run --platform ios --sim <名字> [--pack <文字包>]`（不写 `--pack` 就用 `app/build/packs/` 里最新的；不写 `--ids` 就跑标了 iOS 的全部）。`IOS_BASES` 里有的基线
（B0、B0-九键、B0-英文、B0-五笔、B0-双拼、B0-小鹤双拼、B0-笔画）按 App 的启动参数（`-inputMethods`、`-pinyinKeyboard`）设好；别的基线记"阻塞：基线没到"。

鸿蒙上跑：给用户的包自带文字包（一个单独的模块，HSP），所以主要的一轮（main）用自带文字包的包；不带的（nopack）只是开发包，几条用例专门看它。两个都是 `UAT=1` 编的 debug 包：每条用例开始时驱动用 `hdc` 叫 App 清掉学到的词和设置，别的包不认这条命令，用例记"阻塞"；这种包不要给人用。

```sh
# 编两个包，放在 dev/uat-out/harmony-haps/{main,nopack}；文字包要发布密钥签的（发布的那个文件）
TEXT_PACK=<文字包的完整路径> uat/tools/harmony-haps.sh
(cd harmony-testbed && hvigorw assembleHap)   # 输入测试台，见 TESTBED-harmony.md；一轮里头一次用到时换上这份代码编的
# 一条命令跑完：先装 main 跑，再换 nopack 跑要它的几条
HARMONY_TEXT_PACK=<同一个文字包> HARMONY_VOICE_PACK=<基础语音包> uat.py run --platform harmony --haps [--hdc <serial>]
```

用例要哪一种写在它的 `needs=` 里，跟在 `harmony,` 后面：`nopack` 只在不带文字包的包上跑（SET-18 到 SET-22），`bothpacks` 两个包各跑一遍、记差的那个结果（ST-380），什么都不写只在 main 上跑；`voicepack` 要语音包，用例自己导入（WD-131、ST-388）；`unfolded` 要展开的折叠屏（ST-387，用 Mate X7 模拟器）。缺了就记"在别处跑"，写明要什么。不写 `--haps` 时用已经装着的那个包，另一个包的用例记"在别处跑"。
main 带 `PASTEBOARD=1`，和发布包一样声明 READ_PASTEBOARD（TB-340 到 TB-342、TB-402 要它）。`HARMONY_TEXT_PACK`（默认 `app/build/packs/` 里最新的）是用例自己导入的那个：不带文字包的包没有能用的文字包时（第一条用例，或上一条删了它），驱动把它放进「下载」，点「导入文字包」选它；自带的包上 SET-44 拿它试，要和自带的同一版。

手工的几条另要这些包（除了 SET-46 都用 `YOUMO_OHOS_PROFILE=agc-debug`，不用 `UAT=1`）。`packTextPack` 先删掉 `app/build/packs/` 里别的文字包，先把这一版的那个复制到别处，`TEXT_PACK` 指那一份；每编一个包，HAP 和 HSP 都写在同一个地方，编下一个之前先把这两个文件复制出来：
- SET-42：0.7.3 和这一版，装法写在用例里。
- SET-43：测试包编的时候加 `YOUMO_OHOS_FEATURES=youmo-pack/test-key`（认测试密钥，不给人用），`TEXT_PACK` 照旧。更新的文字包：把 `app/packs.properties` 的 `text.version` 加 1，`YOUMO_PACK_KEY= ./gradlew :app:packTextPack`（空的就用测试密钥签），再把数字改回去；`app/build/packs/` 里出来的那个也挪到别处，不然下一轮会拿它当最新的。坏的：`head -c 1048576 <它> > cut.youmopack`。用 `hdc file send` 放进手机的「下载」。
- SET-45：乙就是 SET-43 的测试包。甲：把 `text.version`、`text.format` 都加 1，照上面打出文字包，趁数字没改回去再编一个同样的测试包（`TEXT_PACK` 还是复制出来的这一版的），然后改回去。
- SET-46：给 `TEXT_PACK`，不写 `YOUMO_OHOS_PROFILE`（没有数据组），先卸再装。
鸿蒙键盘还没有的基线照 iOS 记"阻塞"，有了再在 `HARMONY_BASES` 里加（拼音换键盘的基线，如 B0-九键，在 `HARMONY_PINYIN_KEYBOARDS`，由设置页选）。

脚本默认只在 Android 上跑；`platforms="android,ios,harmony"` 标的也在另两个平台跑（不在这台设备的平台上的，记"在别处跑"）。
标了的用例只能用上面那些步骤：不写 `needs=`，基线是 B0 或选了某个输入法、某种键盘的 B0-…，函数里的 `d` 只用来调
`DRIVER_STEPS`，不交给别的函数（帮手函数可能做了接口以外的事）。`uat.py counts`（CI 跑）把不合这条的标记报成问题；
`uat.py platforms` 列出还没标、照现在的写法就能标的用例（P0 在前），逐区扩大时从这里挑。现在标了的是 EN-02、EN-27、KB-373、KB-375、PY-01、PY-114、PY-137、QU-01、SP-93、T9-02、T9-70、TBL-01、TBL-90（条数在下面「现在共」那一行）。

三个平台的结果合成一张表：`uat.py matrix [<run> …]`（run 名字或目录，每个平台最多一个；不写就取每个平台最新的那个），
从各 run 的 `results.json` 读，写 `runs/<日期>-matrix-<git describe>.md`（标了不止 Android 的用例 × Android/iOS/鸿蒙，
格子里是结果，没通过的带原因；「—」是没标这个平台，「没跑」是没有这个平台的 run 或那次 run 里没有它）和
`dev/uat-out/<同名>/matrix.tsv`（每个用例 × 平台一行：`id platform state seen`）。表的上面先写共用的条数和每个平台自己那部分的数，和下面 `counts` 的一样。run 的平台看名字：`-ios-`、`-harmony-`，其余是 Android。

现在共 2508 条（P0 337、P1 1864、P2 307）：模拟器上跑 372 条（其中 290 条在 JVM 上也断言，设备上留作冒烟或照跑；算上 debug 包的，13 条标了三个平台都跑），在别处跑 2136 条（JVM 1262、发版时 40、真机或手工 455、语音 30、增强语音 7、没有语音包 2、debug 包 28、鸿蒙 186、iOS 的 XCUITest 39、iOS 的 harness 35、鸿蒙的 harness 52）。

共用 363（P0 26）：预期全由三个平台都跑的 Rust 代码定，那里有测试断言，每个平台不用再各验一遍。规则共用、平台各有一段 537（P0 92）：规则也在那里断言，平台只差自己那一段（点按、输入框、页面），算在下表里。

| 平台自己的那部分 | 该有的 | 已断言 | 还缺 | 还缺里只测了接口的 | 没有这个功能 |
|---|---|---|---|---|---|
| 安卓 | 1495（P0 182） | 1276（P0 160） | 219（P0 22） | 1（P0 0） | 231（P0 86） |
| 鸿蒙 | 1683（P0 204） | 672（P0 190） | 1011（P0 14） | 55（P0 3） | 366（P0 104） |
| iPhone | 1166（P0 134） | 532（P0 131） | 634（P0 3） | 27（P0 0） | 668（P0 138） |

| 安卓和它都该有的 | 条数 | 安卓已断言 | 它已断言 |
|---|---|---|---|
| 鸿蒙 | 1352（P0 163） | 1172（P0 148） | 404（P0 153） |
| iPhone | 1051（P0 130） | 910（P0 115） | 438（P0 127） |

共用 363（P0 26）：预期全由三个平台都跑的 Rust 代码定，那里有测试断言，每个平台不用再各验一遍。规则共用、平台各有一段 537（P0 92）：规则也在那里断言，平台只差自己那一段（点按、输入框、页面），算在下表里。

| 平台自己的那部分 | 该有的 | 已断言 | 还缺 | 还缺里只测了接口的 | 没有这个功能 |
|---|---|---|---|---|---|
| 安卓 | 1495（P0 182） | 1276（P0 160） | 219（P0 22） | 1（P0 0） | 230（P0 86） |
| 鸿蒙 | 1683（P0 204） | 672（P0 190） | 1011（P0 14） | 55（P0 3） | 365（P0 104） |
| iPhone | 1166（P0 134） | 532（P0 131） | 634（P0 3） | 27（P0 0） | 667（P0 138） |

| 安卓和它都该有的 | 条数 | 安卓已断言 | 它已断言 |
|---|---|---|---|
| 鸿蒙 | 1352（P0 163） | 1172（P0 148） | 404（P0 153） |
| iPhone | 1051（P0 130） | 910（P0 115） | 438（P0 127） |

（2026-11 从 redroid 搬到模拟器时 `needs=` 改了两处：原来的 `emu:` 去掉，实体键盘用例不再单独跑；`release,redroid:` 改名 `release,scripted:`，意思不变：发版时脚本跑。）

横屏是把屏幕改成 2340×1080（851 dp，`Device.rotate`，等到界面按新尺寸排好）；这是 redroid 时期的做法（它的显示不会真的转），模拟器上照旧，坐标不用重量。手写用 `scripts/hw_strokes.py`
里的笔画在字母区画字（工具栏「手写」开着时）。装包时比较设备上的 APK 和 `app/build/outputs` 里最新的那个（同一个版本号会重新构建），不同就重装。

每次点、划之后只停很短（`PAUSE`：点 0.15 s、打字 0.25 s……），原来停顿（`OLD`）剩下的部分记在账上，
下一次读界面前补齐：打完字马上读框里的字，看到的和原来一样（机器忙时网页框的字会晚到），连着点、中间不读界面的就不用等。
读界面时 Dumper 还会等界面静下来（150 ms 没有变化）。进设置页等页面换了并且两次读到的一样、选列表项等对话框出来再关上、
转屏等尺寸变了、测试页等到标题里是这次的号（`r=`；新的一页还没出来时屏上还是上一页的框和键盘）、测试页的框和键盘连同每个键两次读到的位置一样（窗口滑进来的半路上读到的位置不能点；界面树是一个节点一个节点读的，键盘在滑时可能只有一个键的位置是错的）、另存的文件大小不再变，
都是等到条件满足就走，不是固定秒数；脚本里写明的 `after=` 照写的停。
键盘等不到时，先看当前输入法还是不是我们的（`pm clear` 后系统有时晚一点换成 LatinIME），是就再点一下框，
还等不到就报阻塞，并写明当前输入法、进程在不在、前台是哪个界面。
怀疑失败是时机问题时，加 `UAT_SLOW=1` 用原来的长停顿再跑一次对比。
要核对每条用例都在加载好的引擎上跑，加 `UAT_G12=1`（只用于调试版）：每条用例开始前经 `RustEngineProbe` 的 `get` 看引擎没有加载失败（`failed=none`）、启动时要映射的文件都映射上了（G12），不是就记阻塞，运行记录会写上。不加就不核对。发布包由 SET-17 在开发者页看。其余 Rust 关卡见 specs/testing.md。
要在这份用例下跑另一个检出构建的包（语音的设备用例要调试版的片段麦克风，R15 这类没有它的旧版跑不了），加 `UAT_APK_REPO=<那个检出的路径>`：装包时取它的 `app/build/outputs` 里最新的 APK，用例和脚本仍用这一份。
测试页的本地网页服务按第一台设备取端口（5554 → 8800，5556 → 8801，……，5584 → 8815，每台各一个）；端口被占时运行器直接退出，
停掉占用的服务或用 `UAT_HTTP_PORT=<端口>` 换一个。
跑的时候可以在同一个工作区里编译：运行器开头把这一轮要的 APK 和资源包克隆（APFS，不占地方）到 `dev/uat-out/held-<进程号>/`，全程用那一份，
跑完删掉（被强行结束的，下一轮开头删）。原来直接读 `app/build/packs/`，跑到一半 Gradle 重打资源包把它清空，设备就停了。
一台设备中途停了会说为什么，它没跑到的用例记「没跑到（设备停了；<端口>：<原因>）」。
失败和阻塞的用例把当时的屏幕留在 run 目录里：`<编号>-<时分秒>-end.png` 是截图，`-end.txt` 是界面树上的字和位置；重跑不删。
运行器要 Pillow（截图、拼图）：不往系统 python 装，建个 venv（`python3 -m venv <目录> && <目录>/bin/pip install Pillow`），用 `<目录>/bin/python uat/tools/uat.py …` 跑。

```sh
BUILD_ABI=arm64-v8a ./gradlew :app:assembleDebug :app:packs   # 没有 debug 包或资源包时（运行器只要 arm64-v8a）；:app:packs 的语音包要 ~/.gradle/gradle.properties 里的 youmo.voiceModelDir，没有就用 :app:packTextPack 和 uat.py packs --no-voice
uat/tools/uat.py up --port 5554             # 第一台 emulator-5554；不带 --port 是第二台 5556
uat/tools/uat.py up
uat/tools/uat.py run [--areas 14,06] [--ids PY-01,ST-02] [--devices 5554,5556]
uat/tools/uat.py run --devices auto [--ids …]   # 按内存开尽量多台、分着跑、跑完关掉
uat/tools/uat.py release [--ids …] [--devices …]   # 发版时的一整轮：正式包，接着 debug 包，记在一份里；默认 --devices auto
uat/tools/uat.py up --count auto|N            # 只开机，在空着的偶数端口上
uat/tools/uat.py mark <run> <编号> 通过|失败 [看到了什么]     # 看过拼图后
uat/tools/uat.py down; uat/tools/uat.py down --port 5554   # 用完关掉
```

设备是 AVD `youmo`（android-36 google_apis arm64-v8a，1080×2340，440 dpi，三键导航，简体中文，3 GB 内存）
的模拟器，`uat/tools/avd.sh` 建它并存一个快照 `clean`（要先 `sdkmanager "system-images;android-36;google_apis;arm64-v8a" emulator`）。`up` 从这个快照只读启动（`-read-only -no-snapshot-save`，
约 5 秒），所以每次 `up` 都是干净设备，同一个 AVD 能同时开多台；`adb root` 后 adbd 是 root。
无界面（`-no-window`），GPU 用宿主（`-gpu host`，这台 Mac 没接显示器，GPU 算「离线」渲染器，运行器给模拟器加载 `uat/tools/offline-gl.m` 编出的垫片才拿得到它；`EMU_GPU=swiftshader_indirect` 换软件渲染，但快照是 host 存的，
换了要冷启动）。台数不限：`--devices auto` 按启动时的空闲内存算——（vm_stat 空闲+非活跃+推测页 − 2 GB 余量 − 正在跑的 heavy.sh 任务数 × 7 GB）÷ 每台 5 GB，至少 1 台，`UAT_MAX_DEVICES` 封顶，`UAT_EMU_GB` 改每台预算（2026-11-03 在 Mac mini 上实测：空闲约 23 GB 时 4 台 `-gpu host` 一起跑用例，压缩约 1.5 GB，没用 swap；单台 qemu 的 phys_footprint 约 6 GB，其中一部分被压缩）；端口从 5554 起取偶数，adb 已列出的或有人在听的（别的工作区、别的项目的模拟器）跳过。10 条用例：软件渲染 1 台 466 秒、2 台 334 秒；GPU 4 台 324 秒，大半耗在最长的一条（PR-10 185 秒）上，用例多时才看得出台数的好处。几台一起跑时不分核（macOS 上没法给进程定核）；标了 `heavy=True` 的用例照旧排在最后、
一次只跑一条，别的设备都闲着。别的工作区要自己的设备就开在别的偶数端口（`up --port 5558`，到 5584），
`run --devices 5558`。adb 37 的 mDNS 在这台机器的局域网上会让 adb 服务几秒就崩（`ADB_MDNS=0` 关掉；运行器和
`uat/tools/avd.sh` 自己设，别的地方先起的 adb 服务要带上它）。

键盘只有 060 重绘这一种画法（060-render-p2 S8a 删了旧的和开关）；原来的 `UAT_CANVAS=1` 已去掉，还带着它跑只会提示一句。

测发布包（正式版发版前）：先 `BUILD_ABI=arm64-v8a ./gradlew :app:assembleRelease :app:assembleDebug :app:packs :testbed:assembleDebug`（要签名密钥，没有就只出
`-unsigned.apk`，装不上），再 `uat/tools/uat.py release`。它先看两个 APK（要是同一版）、文字包和语音包（ST-250 中途要导入）、大词库（`UAT_FROST`）、输入测试台、`node`、网页的引擎（ST-215，`./gradlew :lib:keyboard-scene:youmoEngine`）都在，不在就不开设备；然后在正式包上跑
`debug:`、`novoice:` 以外的全部用例，再在 debug 包上跑这两种。两段记在同一份 `runs/<日期>-emulator-<版本>-release.md` 里，「包」一列写每条在哪个包上跑的。
有失败的，改好后用 `uat.py release --ids …` 重跑，每条自己去该去的包；当天重跑的还记在那一份里，隔天的另记一份（名字里有日期）。
有失败的、阻塞的，或有设备中途停了，命令以非 0 退出，末尾列出是哪些。按 Ctrl-C 或 `kill` 它，正在跑的那一段收拾完一起停。
同一天再单独跑 `UAT_BUILD=release uat.py run`，在别处跑的用例不盖掉那一份里已有的结果。语音的用例不在里面：`uat.py run --areas 12` 另跑。
只要正式包的一段，在 `uat.py run` 前加 `UAT_BUILD=release`：装 `io.github.sraw.youmo`，设备上的 debug 包先卸掉
（两个都在时系统的输入法列表有两个幽默输入法）。脚本若调 `open_host`（现在没有用例这样做），它在那一条里临时装上
debug 包（要先有 arm64-v8a debug 包），只当宿主应用、把它自己的输入法停用，这条结束就卸掉，所以别的用例（SET-01 的向导）
仍只看到一个幽默输入法。正式包里不认 debug 包的测试标记，宿主框对它就是别的应用的框。

三个平台的同一画面并排给人看（全键盘、候选、符号、九键、九键候选，浅色和深色，新装时的主题；不比像素）：
`uat/tools/screens.py take android|ios|harmony` 各截一遍，再 `screens.py sheet` 每个画面出一张图到 `dev/uat-out/screens/`，
没截到的平台在图上写原因。鸿蒙的深浅色要在模拟器的设置里切（`--mode`）。

## 在 JVM 上断言的用例

有些用例的 **预期** 在 JVM 上就能完整断言：`app/src/test` 里的 `KeyboardHarness` 在 Robolectric 里造出整个键盘
（真的输入法服务和 `InputView`，引擎换成 `FakeHostApi`，候选等用假事件推进来），设置页用 `MainActivity` 加同一个假引擎；
样子用 Roborazzi 截图，和 `app/src/test/screenshots/` 里提交的金图比。测试方法上标 `@Uat("<编号>")`（keyboard-scene 的测试用它自己的 `org.fcitx.fcitx5.android.scene.Uat`），用例 .md 里多一行
**JVM** 写测试名（「暂无」「没有」「无」开头的不算 JVM 行）；整条搬走的，脚本里不再登记（`uat.py` 把它算作 `jvm:`，测试名从 `@Uat` 读），设备上不跑。`uat.py counts`（CI 跑）把没有一个测试标它的 `@Uat` 的、**JVM** 行写的 `类.方法`、不带类名的长名字和 Rust 的测试名不是哪个测试的，脚本 `needs=jvm` 点名的测试没标这条 `@Uat` 的，正文里写的测试类不存在的，都报成问题。还在设备上留一条冒烟的（看引擎和界面之间的胶水），
.md 里写明。

```sh
./gradlew :app:testDebugUnitTest :app:testDebugUnitTestAt29 :lib:ime-core:test :lib:engine-binding:test :lib:ime-eval:uatTest :lib:keyboard-scene:jvmTest
                                                 # 六个都要跑：jvm 读这六处的结果；截图默认就比对（gradle.properties 的 roborazzi.test.verify）
(cd lib/engine-rs && cargo test --release --locked | tee target/test.log)   # 标了 @Uat 的 Rust 测试，jvm 读这份输出
./gradlew :app:testDebugUnitTest --tests '*UatTest' -Proborazzi.test.record=true -Proborazzi.test.verify=false   # 改了样子后重录
uat/tools/uat.py jvm                             # 读 JUnit 结果，按编号写 runs/<日期>-jvm-<版本>.md
```

`jvm` 读的是结果目录里现有的 XML，不看它是哪次构建留下的：少跑一个任务，那些用例就记成上一次（可能是旧提交）的结果，
不会报"没有结果"。所以在 `jvm` 前把六个任务和 `cargo test` 一起跑（或先删掉 `build/test-results`）。

发版的"全部 P0 + 改过的功能区"照旧逐条对号：设备的 run 文件和 `jvm` 的 run 文件两份都要绿。

## 实体键盘和语音

实体键盘（17）的用例和别的用例一起跑：基线 `B0-实体` 用 `uat/tools/emu-keyboard.sh` 插上一个 uinput USB 键盘（Android 10 没有 `uinput` 命令，脚本改用 `hid` 命令，插的是同一个键盘），
别的基线拔掉。语音（12）要导入语音包（运行器默认导入；`--no-voice` 只导文字包，语音用例单列为"在别处跑"）。
语音片段（`uat/tools/voice-clips.py` 合成，在 `dev/uat-out/voice-clips/`，不进 git）由 debug 包的「片段麦克风」
（`VoiceClipMic`）当作麦克风读到的声音（`Device.say`）：先 `content write` 写进 App 的 files，再
`content call --uri content://<包名>.voiceclip --method queue --arg a.wav,800,b.wav` 排队（数字是停顿毫秒；`on` 打开但不排、
`clear` 清空并关掉、`state` 查询），只认 shell 或 root 的 uid。按实时速度送，放完送很轻的底噪直到这次说话结束。
模拟器用 `-audio none`（不能 `-no-audio`：那会去掉麦克风，片段麦克风照样要打开的 AudioRecord 会失败）。release 包里没有这段代码。`emu-up`/`emu-down` 还在，等于 `up/down --port 5554`。

```sh
uat/tools/uat.py run --devices 5554 --areas 12
```

- **分组**：同一基线（和同一页面）的用例是一组，基线只到一次。组里先跑不改状态的，再跑只因上屏而学词的，
  最后跑改设置、改词的；改过状态的用例之后、下一条之前才重置（清掉资源包以外的数据，见「重置」，再到基线）。要"没学过词"的用例
  （`clean=True`）前面若有上屏过的，也先重置。不改状态的用例之间只做软重置（清空框、回到拼音、收起工具栏）。
  （2026-10-22 量过用快照代替 `pm clear`：杀进程再解包要 9–18 s 且越杀越慢（系统对反复崩溃的服务推迟重启），
  `pm clear` 后解包 7–18 s、有一次键盘没起来；`pm clear` 本身 B0 约 8 s，没有稳定的收益，所以不用快照。）
- **机器判断**：框里的字、候选、拼音行（光标画成 `|`）、设置页的文字和开关、弹出的字符、键的位置大小、
  键盘亮度，都从界面树（每台设备上常驻的 `Dumper.java`，一次约 0.1 s）和截图像素读回来判断。
- **拼图**：只有预期要靠眼睛看的用例（`visual=True`）截图，裁到相关区域、缩小，每组拼成一张
  `dev/uat-out/<run>/sheet-<组>.png`，每格写编号和预期原文。这些用例记为"待看图"，看过后用 `mark` 改。
- **两台并行**：两台设备各取一组；没组可取的设备把别组末尾要重置的用例分走一半。结果自动写进
  `uat/runs/<日期>-emulator-<版本>-<debug 或 release>.md`。
- 设备上只用 `adb shell input`、uiautomator 接口、am/pm/ime/settings；uinput 设备只有实体键盘那一个（脚本只认模拟器）。

### 用代理看拼图

要让代理看拼图时，为了让各代理共用提示缓存：每个代理的**启动提示一字不差**，共同的说明放在一个文件里先读
（[`tools/sheet-review.md`](tools/sheet-review.md)），只有最后一行写各自的拼图路径；同一批用同一种代理。
例如：

```
读 uat/tools/sheet-review.md 并照做。
拼图：dev/uat-out/<run>/sheet-B0-text.png
```

`uat.py` 自己的输出也只给数量和路径（每条一行 `<标记> <编号> <结果>`，最后两行汇总），不打印界面树，
免得调用它的代理每一轮都重读一大段。

## 记录结果

一次测试跑完，在 `uat/runs/` 下记一个文件 `<日期>-<设备>-<版本>.md`：每条一行，编号、结果
（通过 / 失败 / 阻塞 / 跳过）、失败时看到了什么；在别处跑的单列在后面。测试定义文件里不记结果。
