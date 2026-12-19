# 鸿蒙 0.7.3 正式版界面 UAT（release/hm-073-ui，含 release/hm-073 @ 240aa6afb）

- 设备：Mate X7 模拟器（HarmonyOS 6.1，Pura 90 被别的 agent 占用）；折叠（1080×2444）跑全部鸿蒙 P0 + ST-380–388 + MN-06，展开（2210×2416）先跑了一轮 ST-380–388；UAT=1、agc-debug 签名的 HAP；文字包 v3（测试签名）。
- 结果（折叠）：通过 17、待看图 9（都看过，见下）、在别处跑 7、阻塞 1（ST-387：要展开，展开那轮里在 600 vp 前截过图，改宽后没重跑）。
- 看图：首页三步打勾、设置 11 类顺序同安卓、深色各页底色暗（中位亮度 0–25）、1.45 倍字号换行不截断、键盘不溢出、空状态有图标和说明、生僻字关着写「打开后屏蔽」、日期「12月19日 09:38 更新」。ST-388 这台没有语音包，截图只有键盘，语音界面没测到。
- 修过的驱动问题：分体键盘 g/v 记两次、首页节点在键盘下、选项菜单和页面分组同名（九键）、方法列表要滚动。
- 没测：提示条在码行在键盘里、单手、横屏时的位置（MN-06 是手工用例，这轮没做）；Pura 90 直板机；真机。

| 用例 | 结果 | 看到的 |
|---|---|---|
| EN-02 | 通过 | 候选 ['the', 'teh', 'they']，框里「the 」 |
| EN-27 | 通过 | 屏蔽前 ['th', 'the', 'this']，屏蔽后 ['th', 'this', 'they']，thw 空格「thw 」（设置里恢 |
| EN-37 | 在别处跑 | 鸿蒙的 harness：BoardsHarness 的 englishWordInTheFieldWhileTyped |
| HK-51 | 通过 | 「你好食」，图标叫回屏幕键盘，再按字母又收起 |
| HK-52 | 通过 | 「hi 你niAb你ok 」 |
| HW-54 | 通过 | 候选 ['大', '六', '太', '人', '长']，框里「大人」，关掉后拼音行「ni」 |
| LS-73 | 在别处跑 | 鸿蒙的 harness：TypingHarness 的 foldKeepsTheCodeForTheSameField、foldThenAn |
| LS-74 | 在别处跑 | 鸿蒙的 harness：KeyboardActs 的 foldLetsGoOfTheFinger |
| MN-06 | 在别处跑 | 真机或手工：鸿蒙各种状态下看提示条在键盘上方，截图；位置由 ffi-ohos bar 测试和 ArkTS NoticePlace 断言 |
| PY-01 | 通过 | 框里是「你好」 |
| PY-114 | 通过 | 屏蔽前 ['安置', '阿志', '熬制', '啊之']，屏蔽后 ['安置', '阿志', '熬制', '啊只']；a 有「啊」、zhi 有 |
| PY-137 | 通过 | 靠边 ['你好']「ni hao」；正中 ['你和宋', '你护送', '你会送']「ni h so」 |
| QU-01 | 通过 | 栏上 ['幽默输入法', '拼音、双拼、五笔等码表、笔画、英文和语音输入', '已经可以用了'] |
| QU-29 | 通过 | 打 d 出 addr-1，用过的在最前 ['addr-1', 'mail-2'] |
| SET-18 | 通过 | 「需要导入文字包才能打字」，首页「还没有文字包，导入后才能打字」，能切走 |
| SET-19 | 通过 | 「已导入文字包 v3」，候选 ['你好', '拟好', '👋'] |
| SP-93 | 通过 | 候选 ['你好', '拟好', '👋']，框里「你好」 |
| ST-380 | 待看图 | 三步都在、打了勾；文字包 v3（330 MB） |
| ST-381 | 待看图 | 11 个分类顺序同安卓，进去标题对，标题栏返回和系统返回都回到首页 |
| ST-382 | 待看图 | 首页 25，通用输入 25，词库与短语 25，剪贴板与表情 0，剪贴板 0，关于 0 |
| ST-383 | 待看图 | 标题高 1.45 倍 |
| ST-384 | 待看图 | 五页都写着还没有什么、怎么加 |
| ST-385 | 待看图 | 诊断只在关于里 |
| ST-386 | 待看图 | 总开关关：['打开后屏蔽 14,802/14,802', '打开后屏蔽 0/1,605'] |
| ST-387 | 阻塞 | 这台屏宽 1080 px，不是展开的折叠屏（Mate X7 展开再跑） |
| ST-388 | 待看图 | 三个状态都截了图 |
| T9-02 | 通过 | 候选 ['你好', '你敢', '👋']，框里「你好」 |
| T9-70 | 待看图 | 首选「我的iPhone」，回车上屏「iphone」，整句首选「我们今天去吃饭」 |
| TB-93 | 通过 | 搜索「★ hello world」，切词上屏 world，清空后收藏还在 |
| TBL-01 | 通过 | 「我人」 |
| TBL-90 | 通过 | 候选 ['中国', '同时', '影响', '只是']，框里「中国」 |
| VO-79 | 在别处跑 | 真机或手工：鸿蒙的语音手工照做（模拟器的安装没有数据组：导入、设置、写法、备份在真机上） |
| VO-80 | 在别处跑 | 真机或手工：鸿蒙的语音手工照做（模拟器的安装没有数据组：导入、设置、写法、备份在真机上） |
| VO-81 | 在别处跑 | 真机或手工：鸿蒙的语音手工照做（模拟器的安装没有数据组：导入、设置、写法、备份在真机上） |

## 补测（12-18 晚，release/hm-073-ui @ 355c56af7，UAT=1、agc-debug 签名的 HAP）

截图在 `dev/shots/hm-073-ui-check/`（`x7f-` Mate X7 折叠、`x7u-` Mate X7 展开、`p90-` Pura 90），都看过。

**1. 提示条位置（MN-06 手工部分）**：通过。Mate X7 折叠和 Pura 90 各做一遍：退格上滑出「已清除 | 撤销」，分别在编码行「嵌在键盘里」打着 ni、单手（靠右）打着 ni 和空闲、横屏（分体键盘）打着 ni 和空闲时，提示条都在键盘上沿上方，不盖工具栏和第一排键；单手时跟着键盘居中在靠边那块上方；深色（Mate X7 系统深色）、浅色（Pura 90）都看得清。截图 `*-notice-embedded-*`、`*-notice-onehand-*`、`*-notice-land-*`、`x7f-notice-float-*`。
- 小问题：提示条里「撤销」比「已清除」高约 19 px（6 vp），没有和左边的字对齐在一条中线上（`x7f-notice-float-cleared.png`，两台都这样）。

**2. ST-387（Mate X7 展开 2210×2416，600 vp 之后）**：通过。首页、通用输入内容居中，两边留底色；「在键上划」选项右缘 1944 px（屏宽的 88%）；键盘是分体的，比例正常。`x7u-ST-387-1..3.png`。

**3. ST-388 语音界面（Mate X7 折叠）**：通过（手工）。正式签名的基础语音包 v4（176 MiB，页面写 185 MB）在模拟器上能导入（「已导入基础语音包 v4」）；首页「允许使用麦克风」弹系统框，允许后那一行不见了。点 🎤：键盘区变成「准备中…」/「正在听…」和「点这里或麦克风 结束」，不挡输入框；没有录音时模拟器一直「准备中…」，再点结束，回到键盘，提示条「没有听清」在键盘上方（`x7f-ST388-*`）；用组里的录音（`--ps uat voice-clip`，`harmony/voice/speed.wav`）时边听边把字写进框里，录音完自己结束回到键盘，没有残留的「识别中」（`x7f-ST388c-*`）。测完已 `voice-clip-off`。
- 驱动问题（不是 App 的问题）：`uat.py` 自动跑 ST-388 时 B0 基线的 `--ps uat reset` 把语音包清掉、`bm clean` 把麦克风授权也清掉，用例又在 `voice-pack-state` 不在屏幕上时读到空串，没记阻塞，报了「待看图」，截图里只有「语音输入需要导入语音包」（`x7f-ST-388-auto-*`、`p90-ST-388-*`）。要么用例自己导语音包并授权，要么先滚到那一行再判断。

**4. Pura 90（1320 px 宽，HarmonyOS 6.1）全部鸿蒙 P0 + ST-380–388 + MN-06，34 条**：通过 17、待看图 9（都看过）、在别处跑 7（EN-37、LS-73、LS-74、MN-06、VO-79–81）、阻塞 1（ST-387：直板机）。自动用例的结果和 Mate X7 折叠那轮一字不差（EN-02 the、EN-27、HK-51/52、HW-54 大人、PY-01/114/137、QU-01/29、SET-18/19、SP-93、T9-02、TB-93、TBL-01/90 都通过）。看图（`p90-ST-38*`、`p90-T9-70-1`）：
- ST-380、381、384、385、386：版面整齐，11 个分类、空状态图标和说明、诊断只在关于里、生僻字「打开后屏蔽」灰勾，都对。
- ST-382：App 各页深色，剪贴板页的提示是暗黄底浅黄字。键盘那张是浅色：`--ps uat look --ps dark on` 只改 App，键盘跟的是系统（Pura 90 系统是浅色），所以这一张判不了；Mate X7 系统深色时键盘是深色的。
- ST-383（1.45 倍）：字变大、标题变高。两处不好看：①首页点开输入框后整页被顶上去，标题和图标压进状态栏、「幽默输入法」上半截出了屏（`p90-ST-383-4.png`）；②通用输入里「笔画筛选方式」「停笔多久算写完一个字」的选项还在右边，左边说明挤成一行五六个字、拖到七八行（`p90-ST-383-1.png`），用例要求长选项挪到标题下面。
- 首页往下滚时内容从状态栏底下穿过，时间压在卡片上（`p90-ST-380-2.png`、`x7f-voice-imported.png`），两台都这样。
- 没有语音包时点 🎤，提示条「语音输入需要导入语音包：在幽默输入法 App 的首页导入」太长，右边的蓝色按钮被挤出屏幕右缘，只露出半个字（`p90-ST-388-1.png`；文字来自 `lib/engine-rs/ffi-ohos/src/voice.rs:1635`）。MN-06 要求字多时折行或省略，按钮点得到。

**5. 首页「去系统设置」**：失败。步骤：`ime -d io.github.sraw.youmo` 后打开 App，第 2 步出「去系统设置」，点它：系统设置打开了，却是一页空白，只有左上角返回键（`x7f-go-system-settings.png`）；`startAbility` 没报错，所以「打不开系统设置：请自己到…」的提示也没出。手动 `aa start -b com.huawei.hmos.settings -a com.huawei.hmos.settings.MainAbility -U <uri>` 试过：`input_method_settings`、`input_settings`、`input_method`、`keyboard_settings` 都是空白页；`set_input` 直接打开「输入法」页，列出幽默输入法和「未启用」（`x7f-sys-settings-uri-set_input.png`），Pura 90 上一样。建议把 `Index.ets` 的 `IME_SETTINGS` 换成 `set_input`，在真机上再确认一次（代码注释说不认识的 uri 会开设置首页，模拟器上不是）。

截图清单（`dev/shots/hm-073-ui-check/`，86 个）：x7f-home-ime-off、x7f-go-system-settings(-2)、x7f-settings-after-back、x7f-sys-settings-{home,input-manual,uri-set_input}、x7f-b0、x7f-{float,embedded,onehand,land}-composing、x7f-onehand、x7f-land、x7f-notice-{float-cleared,float-composing,embedded-composing,embedded-idle,onehand-composing,onehand-idle,land-composing,land-idle}、x7u-ST-387-1..3、x7f-voice-import{ing,ed}、x7f-mic-dialog、x7f-ST-388-auto-1..3、x7f-ST388-{1-tap,2-3s,3-stop}、x7f-ST388c-{1-tap,2-3s,2b-7s,3-stop,4-after}、p90-{embedded,land}-composing、p90-notice-{embedded-composing,onehand-composing,onehand-idle,land-composing,land-idle}、p90-ST-380..388 各张、p90-T9-70-1、p90-TB-93-1..4、p90-EN-27-1、p90-HW-54-1..2、p90-PY-114-1、p90-PY-137-1..2、p90-QU-29-1..2、p90-shots.json（各张的说明）。
