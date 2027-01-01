# 17 实体键盘

区域代号 `HK`。

**设备**：真机接蓝牙或 USB 键盘；或者 Android 模拟器加一个 uinput 键盘：

```sh
export ANDROID_SERIAL=emulator-5554          # 你的模拟器
uat/tools/emu-keyboard.sh up                 # 插上 "Test USB Keyboard"
uat/tools/emu-keyboard.sh type nihao         # 打字母、数字、空格
uat/tools/emu-keyboard.sh key SHIFT          # 依次按下松开
uat/tools/emu-keyboard.sh combo CTRL SPACE   # 按住前面的，按最后一个
```

Android 10（API 29，youmo29）没有 `uinput` 命令，脚本在那里改用系统的 `hid` 命令插同一个键盘，用法一样；键盘没插上时 `up` 直接报错。

不要用模拟器自带的键盘（qwerty2，它的 Shift 是粘滞的，也不给输入法字符），也不要在 redroid 这类和宿主机共用内核的容器里造键盘（见脚本开头）。

前提里的 **B0-实体**：B0，再接上实体键盘（系统设置里"显示屏幕键盘"保持关闭，这是默认），点「普通文本」框，屏幕键盘弹出来。
"按 X"指按实体键盘上的键。

## 收起与呼出屏幕键盘

### HK-01 [P0] 按实体键盘打字，屏幕键盘收起，候选在光标旁
- **前提**：B0-实体。
- **操作**：按 n i。
- **预期**：屏幕键盘收起；光标附近出现一个小窗，上面是 `ni` 和候选（你、呢…），小窗右端有一个键盘图标。

### HK-02 [P0] 空格上屏，数字选候选
- **前提**：B0-实体。
- **操作**：按 n i h a o，按空格；再按 s h i，按 3。
- **预期**：先上屏「你好」；再上屏 shi 候选窗里的第 3 个；框里是「你好」+ 那个字。
- **JVM**：`HardwareKeyUatTest.keysGoToTheEngineAndTheTouchKeyboardGoes`（键按顺序发给引擎、屏幕键盘收起）+ `HardwareKeysUatTest.spaceCommitsTheFirstADigitPicksByNumber`（空格上屏「你好」，3 选第 3 个（`EngineReplay` 按宿主 `KeyRouter` 把实体键盘的键（isVirtual 为假）交给真的引擎；`:lib:ime-eval:uatTest`））；设备上不跑（实体键盘的冒烟是 HK-01）。

### HK-03 [P0] 点小窗上的键盘图标，屏幕键盘回来
- **前提**：B0-实体，按过 n i 空格，屏幕键盘已收起。
- **操作**：按 Esc 关掉联想；看光标旁；点那里的键盘图标。
- **预期**：联想关掉后只剩一个键盘图标的小方块，在光标右边、和光标同一行（不挡下一行）；点它屏幕键盘弹回来，可以接着用手指打字。再按实体键盘的字母，它又收起。

### HK-03a [P1] 不告诉光标的输入框里，键盘图标在右上角
- **前提**：B0-实体，打开一个不告诉输入法光标位置的应用或输入框（例如有的终端、游戏或自绘编辑器）。
- **操作**：按一个字母再按 Esc，什么都没打着；看屏幕。
- **预期**：键盘图标在屏幕右上角，在状态栏下面，不挡导航栏；点它屏幕键盘回来。

### HK-03b [P1] 不告诉光标时拖动键盘图标，位置记住
- **前提**：同 HK-03a，图标在右上角。
- **操作**：按住图标拖到屏幕左边中间松手；换到这个应用的另一个输入框；再把输入法进程停掉（或重启手机）后回来，按一下实体键盘。
- **预期**：图标跟着手指走，不出屏幕；松手后停在那里，没有弹出屏幕键盘；换框、重启后都还在左边中间。轻点（不拖）仍是叫回屏幕键盘。
- **鸿蒙**：位置的算法和存取见 Rust `float_door::tests`、`KeyboardPicks.test.ets`；拖动在有这种输入框的设备上手工看。

### HK-03c [P1] 普通输入框里拖动键盘图标，只管这个框
- **前提**：B0-实体，测试页「普通文本」框，图标在光标右边。
- **操作**：把图标拖到框下方松手；按几个字母上屏让光标往右走；再点「长文本」框。
- **预期**：在「普通文本」里图标和光标保持拖过去的距离；到「长文本」框后图标又回到光标右边。HK-03b 记住的位置不受影响。

### HK-03d [P1] 拖过图标后叫出再收起屏幕键盘，拖的位置还在
- **前提**：同 HK-03c，在「普通文本」里把图标拖到框下方。
- **操作**：点图标叫出屏幕键盘；不换框，按实体键盘一个字母让屏幕键盘再收起。
- **预期**：图标回到拖过去的位置（和光标保持拖过的距离），不是回到光标右边。

### HK-29 [P1] 在普通应用的输入框里点框，屏幕键盘也回来
- **前提**：接上实体键盘；打开系统"设置"，点顶上的搜索框，按 n i 空格（屏幕键盘收起）。
- **操作**：用手指点一下搜索框。
- **预期**：屏幕键盘弹回来。（Chrome 里的网页输入框点了不会告诉输入法，所以测试页里要用 HK-03 的键盘图标。）

### HK-04 [P1] 回车把字母原样上屏，Esc 取消
- **前提**：B0-实体。
- **操作**：按 a b c，按回车；再按 x y z，按 Esc。
- **预期**：回车后框里是「abc」；Esc 后 xyz 没了，框里仍是「abc」。
- **JVM**：`HardwareKeyUatTest.enterAndEscapeGoToTheEngine`（a b c 回车、x y z Esc 按顺序发给引擎；上屏 abc、Esc 清掉是引擎的事（A））；设备上不跑。

### HK-05 [P1] 退格删字母
- **前提**：B0-实体。
- **操作**：按 n i h a o，按退格。
- **预期**：候选窗里剩 `niha`。
- **JVM**：`HardwareKeyUatTest.backspaceGoesToTheEngine`（退格发给引擎；删字母是引擎的事（A））；设备上不跑。

### HK-06 [P0] [共用] `-` `=` 翻候选页；没在打字时是符号
- **前提**：B0-实体。
- **操作**：按 s h i，记下候选窗第一页；按 =；按 -；按 Esc；再按 - 和 =。
- **预期**：= 翻到下一页（候选换了）；- 翻回第一页；没在打字时按 - = 打出「-=」。
- **JVM**：`HardwareKeysUatTest.minusAndEqualTurnThePagesWhileTyping`（打着字时 = 下一页、- 回第一页；没在打字时是「-=」（`EngineReplay` 按宿主 `KeyRouter` 把实体键盘的键（isVirtual 为假）交给真的引擎；`:lib:ime-eval:uatTest`））；设备上不跑。

### HK-07 [P1] [共用] 刚上屏、正显示联想时按 - 是符号
- **前提**：B0-实体。
- **操作**：按 j i n t i a n 空格（出联想），按 -。
- **预期**：框里是「今天-」，不是翻页。
- **JVM**：`HardwareKeysUatTest.minusAfterACommitIsTheMark`（联想显示时 - 是符号（`EngineReplay` 按宿主 `KeyRouter` 把实体键盘的键（isVirtual 为假）交给真的引擎；`:lib:ime-eval:uatTest`））；设备上不跑。

### HK-08 [P1] [共用] PageUp / PageDown 翻页
- **前提**：B0-实体，键盘有 PageUp / PageDown。
- **操作**：按 s h i，按 PageDown，再按 PageUp。
- **预期**：同 HK-06 的翻页。
- **JVM**：`HardwareKeysUatTest.pageDownAndPageUpTurnThePages`（PageDown/PageUp 翻页（`EngineReplay` 按宿主 `KeyRouter` 把实体键盘的键（isVirtual 为假）交给真的引擎；`:lib:ime-eval:uatTest`））；设备上不跑。

## 切换输入法

### HK-09 [P0] 单按 Shift 中英切换
- **前提**：B0-实体。
- **操作**：按一下 Shift（马上松开）；按 h i 空格；再按一下 Shift；按 n i 空格。
- **预期**：第一次 Shift 后光标旁闪一下"En"；hi 原样上屏；第二次后闪"拼"，ni 空格上屏「你」。
- **JVM**：`HardwareKeyUatTest.aShiftTapSwitchesChineseAndEnglish`（单按 Shift 拼音↔英文，字母照常发给引擎）；设备上不跑。

### HK-10 [P0] 打拼音时按 Shift，拼音原样上屏并切英文
- **前提**：B0-实体。
- **操作**：按 n i，按一下 Shift。
- **预期**：框里是「ni」；切到了英文（光标旁闪"En"）。
- **JVM**：`HardwareKeyUatTest.shiftWhileTypingSwitchesToEnglish`（打着 ni 按 Shift 切到英文；切走时 ni 原样上屏是宿主（`KeyRouter`）做的）；设备上不跑。

### HK-11 [P0] 按住 Shift 打大写不切换
- **前提**：B0-实体，按一下 Shift 切到英文。
- **操作**：按住 Shift 按 a，松开；按 b。
- **预期**：框里是「Ab」；仍然是英文。
- **JVM**：`HardwareKeyUatTest.shiftHeldTypesCapitalsAndSwitchesNothing`（按住 Shift 打 A、再打 b，不切换）；设备上不跑。

### HK-12 [P0] Ctrl+空格 中英切换
- **前提**：B0-实体。
- **操作**：按 Ctrl+空格；按 o k；再按 Ctrl+空格；按 n i 空格。
- **预期**：第一次后是英文，ok 原样上屏，没有多出空格；第二次后回到拼音，打出「你」。
- **JVM**：`HardwareKeyUatTest.ctrlSpaceSwitchesAndTypesNoSpace`（Ctrl+空格 来回切，不多发空格）；设备上不跑。

### HK-30 [P1] 分屏里在设置中加了英文，回来首按 Ctrl+空格 就切换
- **前提**：B0-实体，设置里只留拼音（删掉英文）；分屏，上面是有「普通文本」框的应用，下面是幽默输入法的设置。模拟器上能摆：先打开测试页，进最近任务（`adb shell input keyevent KEYCODE_APP_SWITCH`），点它卡片上的应用图标选 **分屏**，再在下半屏点幽默输入法的设置。
- **操作**：点「普通文本」框；在下面的设置里加回英文；不再点框，直接点回上面的应用窗口，按 Ctrl+空格，按 o k。
- **预期**：第一次 Ctrl+空格 就到英文，ok 原样上屏。

### HK-13 [P1] 从五笔切英文，Shift 回到五笔
- **前提**：B0-实体，添加了五笔；点「普通文本」框，在屏幕键盘上用地球键切到五笔。
- **操作**：按 w，确认是五笔候选；按一下 Shift；再按一下 Shift；按 q。
- **预期**：第一次 Shift 到英文；第二次回到五笔（不是拼音），q 的候选里有「我」。
- **JVM**：`HardwareKeyUatTest.shiftBackFromEnglishIsWubiNotPinyin`（五笔 → 英文 → 五笔）；设备上不跑。


### HK-15 [P1] Shift+Ctrl 顺序反过来也行
- **前提**：B0-实体。
- **操作**：按住 Shift，再按 Ctrl，一起松开。
- **预期**：切到下一个输入法（英文）。
- **JVM**：`HardwareKeyUatTest.shiftThenCtrlToo`（Shift 再 Ctrl 也切到下一个）；设备上不跑。

### HK-16 [P1] Ctrl+C、Ctrl+V 照常给应用
- **前提**：B0-实体，「普通文本」框里有「你好」，按 Ctrl+A 全选。
- **操作**：按 Ctrl+C；按 → 取消选择；按 Ctrl+V。
- **预期**：框里是「你好你好」；输入法没有切换。
- **JVM**：`HardwareKeyUatTest.ctrlCAndCtrlVAreForTheApp`（Ctrl+C、Ctrl+V 不切换输入法）；设备上不跑。

### HK-17 [P1] 系统的输入法切换键照常
- **前提**：B0-实体，设备上还启用了另一个输入法。
- **操作**：按 Meta+空格（或系统设置里实体键盘的"切换输入法"快捷键）。
- **预期**：由系统决定的行为照常（切到下一个输入法应用，或什么都不发生），幽默输入法不吞掉它、不报错。

## 手写和九键遇上实体键盘

0.6.1 起手写不是输入法（工具栏的开关）：0.6.0 的「Ctrl+Shift 跳过手写」「手写里按实体键用拼音打」「叫回屏幕键盘回到手写板」「快捷键切过后不跳回手写」（HK-14、HK-18、HK-19、HK-22）都没有了，所在的输入法本来就能用实体键盘打。

### HK-20 [P1] 九键里按实体键盘打全拼
- **前提**：B0-实体，在 **输入法 → 拼音** 里把 **键盘** 选成「九键」。
- **操作**：按 2 0 2 6 h a o 空格；点光标旁小窗上的键盘图标。
- **预期**：框里是「2026好」；屏幕键盘回来，是九键。
- **JVM**：`HardwareKeyUatTest.nineKeysTypedOnAndBack`（九键里按 2026hao 空格都发给引擎；回来是九键）；设备上不跑。

### HK-21 [P1] 手写里写了字再按实体回车：先上屏，再按才发
- **前提**：B0-实体，点「聊天」框，点工具栏的 **手写**；用手指在字母区写「人」，停笔（「人」在编码处，没上屏）。
- **操作**：按实体键盘的回车；看聊天框；再按一次回车。
- **预期**：第一次回车「人」上屏，还没发出去，和拼音里回车先上屏字母一样；第二次回车发出一条「人」，框清空。没有多发空消息。
- **JVM**：`HardwareKeysUatTest.returnPutsTheWrittenInThenGoesToTheApp`（手写的字第一下回车先上屏，第二下交给应用（`EngineReplay` 按宿主 `KeyRouter` 把实体键盘的键（isVirtual 为假）交给真的引擎；`:lib:ime-eval:uatTest`））；设备上不跑。


## 其他

### HK-23 [P1] [共用] 实体键盘下英文不提示也不改
- **前提**：B0-实体，按一下 Shift 切到英文。
- **操作**：按 t e h 空格。
- **预期**：框里是「teh 」，没有改成 the，没有候选窗。
- **JVM**：`HardwareKeysUatTest.englishTypesTheKeysAsPressed`（英文里实体键盘打 teh 空格就是「teh 」，没有候选（`EngineReplay` 按宿主 `KeyRouter` 把实体键盘的键（isVirtual 为假）交给真的引擎；`:lib:ime-eval:uatTest`））；设备上不跑。

### HK-24 [P1] 密码框里用实体键盘
- **前提**：B0-实体，点「密码」框。
- **操作**：按 a b c 1 2 3；按 Ctrl+空格，按 n i 空格；再按 Ctrl+空格，按 d；点「普通文本」框，按 n i。
- **预期**：abc123 直接打进去（显示为圆点），没有候选窗；Ctrl+空格 后是拼音，n i 出候选窗，空格「你」上屏；再按一次回到英文，d 直接打进去，框里的内容是「abc123你d」。「普通文本」框里还是拼音。
- **JVM**：`PasswordInputMethodHostTest.aHardwareKeyboardsCtrlSpaceGoesBetweenEnglishAndTheOneOtherFieldsAreOn`（真的宿主：Ctrl+空格 在英文和别的框用的输入法之间换，离开后普通框的输入法和 Ctrl+空格 回到的那个不变）；设备上照跑。

### HK-25 [P1] 关掉实体键盘的候选窗
- **前提**：B0-设置，**实体键盘 → 显示候选窗口** 选"禁用"；接上实体键盘，回测试页点「普通文本」框。
- **操作**：按 n i 空格。
- **预期**：屏幕键盘不收起，候选显示在屏幕键盘上方的候选栏里；「你」上屏。
- **JVM**：`HardwareKeyUatTest.noCandidatesWindowKeepsTheTouchKeyboard`（候选窗禁用时屏幕键盘不收起）；设备上不跑。

### HK-25a [P1] 关掉实体键盘快捷键
- **前提**：B0-设置，**实体键盘 → 实体键盘快捷键** 关掉；接上实体键盘，回测试页点「普通文本」框，在拼音里。系统设置里只启用幽默输入法一个输入法（开关关掉后 Ctrl+空格 交给系统，启用了别的输入法时 Android 会切过去）。
- **操作**：单按一下 Shift；按 Ctrl+Shift；按 Ctrl+空格；按 n i 空格。
- **预期**：光标旁不闪输入法名字，一直是拼音；「你」上屏。另添加五笔，排在拼音后面，再按 Ctrl+空格 和 Ctrl+Shift，仍是拼音，不切到五笔。把开关打开后再单按 Shift，切到英文。
- **JVM**：`HardwareKeyUatTest.shortcutsOffSwitchNothing`（快捷键关掉后 Shift、Ctrl+Shift、Ctrl+空格 都不切；打开后 Shift 又切）；设备上不跑。

### HK-26 [P1] 候选窗是竖排
- **前提**：B0-设置，**候选词列表方向** 选"纵向"。
- **操作**：接实体键盘，回测试页按 s h i。打着字时转一次屏。
- **预期**：候选窗里的候选竖着排。转屏以后候选窗还在屏幕里。
- **JVM**：`HardwareKeyUatTest.theCandidatesWindowStandsUp`（纵向时候选窗里的候选一个在另一个下面）；设备上不跑。；`.turnedMidTypingTheCandidatesStayInTheWindow`（转屏后没有再收到光标位置，候选窗在窗口左下角，不在左上角）

### HK-27 [P1] 拔掉实体键盘，屏幕键盘自己回来
- **前提**：B0-实体，按过 n i 空格。
- **操作**：拔掉键盘（或在系统里断开蓝牙键盘；模拟器上 `uat/tools/emu-keyboard.sh down`），不碰屏幕；然后点 h a o 空格。
- **预期**：拔掉后屏幕键盘自动弹出，不用点框；框里是「你好」。
- **JVM**：`HardwareKeyUatTest.unpluggedTheTouchKeyboardComesBack`（系统说键盘没了，屏幕键盘自己回来，点 h 照常）；设备上不跑。

### HK-28 [P1] 横屏分体时接实体键盘
- **前提**：B0-横屏，接上实体键盘。
- **操作**：按 n i 空格；点光标旁小窗上的键盘图标。
- **预期**：打字时屏幕键盘收起，候选窗在光标旁；回来的是分体键盘。
- **JVM**：`HardwareKeyUatTest.landscapeSplitBack`（横屏打字收起，回来是分体键盘（G 两边都有））；设备上不跑。

### HK-31 [P1] Shift+Delete 忘掉高亮的候选，按住也只做一次
<!-- learning: U-80 -->
- **前提**：B0-实体，按 PY-54 在「他」后面连着选两次「点了」（「他 dl」第一个是「点了」）。
- **操作**：打「他」，按 d l；用方向键把高亮移到「点了」；按住 Shift 和 Delete 一两秒再松开；按 Esc 清掉，再打「他」，按 d l。再来一次（先按 PY-54 重新学会「点了」）：按住 Shift 和 Delete，不松 Delete，松开 Shift 再按下，然后两个都松开（只在模拟器上做，交付前跑）。
- **预期**：「点了」上的 **忘掉学到的** 只做了一次（撤销提示在候选窗上方，窗贴屏幕顶时在下方，不盖候选；光标那行的字看得见；只出现一次）；之后「他 dl」第一个是没学过时的那个，回到没学过时的顺序。按住 Delete 时再按一次 Shift 那次：没删掉字，学到的只忘一次，仍是中文。
- **JVM**：`HardwareKeyUatTest.shiftDeleteForgetsTheHighlightedOnceHeld`（按住 Shift+Delete 只忘一次高亮的「点了」，Delete 不给引擎；之后的顺序是引擎的事）；设备上不跑。

### HK-32 [P1] 快速 Shift+Delete 不当轻点 Shift 切中英
<!-- learning: U-80 F2653 -->
- **前提**：同 HK-31。
- **操作**：打「他」，按 d l，用方向键把高亮移到「点了」；快速按 Shift+Delete（按下到两个都松开不到 ¼ 秒）；按 Esc 清掉，按 n i。
- **预期**：「点了」忘掉一次（候选窗上方出现一次撤销提示，窗贴屏幕顶时在下方，不盖候选）；之后仍是拼音：ni 的候选是「你」「呢」这些，不是英文的 ni。
- **JVM**：`HardwareKeyUatTest.aQuickShiftDeleteIsNoShiftTap`（快速 Shift+Delete 忘一次、不当轻点 Shift 切中英）；设备上不跑。

### HK-33 [P2] 候选窗贴着屏幕顶时，撤销提示在窗下方
<!-- learning: U-82 -->
- **前提**：同 HK-31（学会「他 dl」的「点了」），另有一个输入框在屏幕最顶上的应用（候选窗贴着屏幕顶）。
- **操作**：在那个框里打「他」，按 d l；用方向键把高亮移到「点了」，按 Shift+Delete；截图；点提示里的 **撤销**；按 Esc 清掉，再按 d l。
- **预期**：提示在候选窗下方，不盖候选，整条在屏幕里；**撤销** 点得到，撤销后「他 dl」第一个仍是「点了」。

### HK-34 [P1] 每页候选数
（原 PY-13）
- **前提**：B0-设置，**实体键盘** 里 **每页候选数** 设为 3；接上实体键盘，回测试页点「普通文本」框。
- **操作**：按 s h i，数光标旁小窗里的候选；按 =。
- **预期**：小窗里一页 3 个候选（1–3），按 = 换成下一页的 3 个。（屏幕键盘的候选栏是横着滑的一整排，不分页，不受这个设置影响。）
- **JVM**：`HardwareKeysUatTest.thePageSizeSetIsTheWindowsPage`（每页 3 个，= 换下一页的 3 个（`EngineReplay` 按宿主 `KeyRouter` 把实体键盘的键（isVirtual 为假）交给真的引擎；`:lib:ime-eval:uatTest`））；设备上不跑。

### HK-35 [P1] 引擎的提示（Ctrl+. 全角标点）说 1 秒，打字就收起
- **前提**：B0-实体，测试页「普通文本」框，屏幕键盘已收起。
- **操作**：按 Ctrl+.，看到提示后马上按 n；按 Esc 清掉；再按 Ctrl+.，不打字，按下后约 1.5 秒时看；最后再按一次 Ctrl+.。
- **预期**：第一次出现「标点: 已启用全角标点。」或「标点: 全角标点已禁用。」，按 n 后提示马上收起；第二次的提示说的是相反的状态，不打字约 1 秒后自己收起，1.5 秒时已经不在（出错提示才停 2 秒）；第三次的提示和第一次相同。脚本读屏和按键各要几百毫秒，1 秒的提示等不到打字那一下之后再看，所以打字那一步临时把无障碍的阅读时长设成 5 秒（`settings put secure accessibility_non_interactive_ui_timeout_ms 5000`，这一步完就恢复原值，原来没设就删掉），提示停 5 秒，收起的只能是打字；不打字那次在按下后约 1.6 秒看。从按下 Ctrl+. 算到看完，打字那次超过 4.5 秒、不打字那次超过 1.95 秒时分不清是谁收起的，记为 Blocked（读屏太慢）。

### HK-36 [P1] Ctrl+Shift+F 简繁切换
- **前提**：B0-实体，在拼音里，简体。
- **操作**：按 Ctrl+Shift+F；按 g u o j i a 空格；再按 Ctrl+Shift+F；按 g u o j i a 空格。
- **预期**：第一次光标旁提示切到繁體，候选是繁體，框里先是「國家」；第二次提示切回简体，再上屏「国家」。

### HK-37 [P1] Win / ⌘ 加 ` 不进快速输入，系统拿走
- **前提**：B0-实体，在拼音里。
- **操作**：按 Super+`（`combo META GRAVE`）；再按 n i 空格。
- **预期**：没有「快速输入：」小窗，框里没多出字；「你」照常上屏。按住 Win / ⌘ 时按的键 Android 系统先拿走，输入法收不到（系统日志 "Dropped event because policy consumed it"），所以 Fcitx5 的 Super+`、Super+; 在手机上用不了；快速输入用长按「符」或 Ctrl 的那组快捷键。

### HK-38 [P1] [共用] Super+; 进入快速输入（引擎里）
- **前提**：B0。
- **操作**：在引擎里按 Super+;，打 s，↓ ↑ 翻页，Esc。
- **预期**：进入快速输入，候选是颜文字；Esc 退出不上屏。
- **JVM**：`QuickPhraseUatTest.superSemicolonOpensItAndEscapeLeaves`；设备上不跑：Android 不把 Win / ⌘ 组合键交给输入法（HK-37）。

### HK-39 [P1] Ctrl+Alt+Shift+U 按名字找字符
- **前提**：B0-实体。
- **操作**：按 Ctrl+Alt+Shift+U；按 d e g r e e；按 Alt+1；按 s h i。
- **预期**：光标旁显示"Unicode："，候选里有「°」，标号是 Alt 加数字（「A-1.」）；候选词列表方向是默认的「自动」时候选窗竖着排；Alt+1 上屏第一个候选；之后 shi 的拼音候选仍横着排。

### HK-40 [P1] Ctrl+Shift+U 直接打十六进制编码
- **前提**：B0-实体。
- **操作**：按 Ctrl+Shift+U；按 4 f 6 0；按空格。
- **预期**：框里是「你」；之后照常打拼音。

### HK-41 [P1] 去掉的 Fcitx5 快捷键不起作用
- **前提**：B0-实体，在拼音里。
- **操作**：依次按 Ctrl+;（`combo CTRL SEMI`）、Super+空格（`combo META SPACE`）；按 n i 空格。
- **预期**：没有剪贴板历史的列表，也没有切输入法组或闪输入法名字；「你」照常上屏。

### HK-42 [P1] Super+字母不进拼音
- **前提**：B0-实体，在拼音里。
- **操作**：按 Super+J（`combo META J`；J 没有系统快捷键，Super+N 会被系统拿去开通知栏）；再按 n i 空格。
- **预期**：Super+J 后小窗里没有「j」，框里也没多出字母；之后「你」照常上屏。（这组键系统先拿走，输入法收不到，见 HK-37。）

## 14 键遇上实体键盘

### HK-43 [P1] 14 键时实体键盘按全拼打
- **前提**：B0-实体。**输入法 → 拼音** 的「键盘」改成「14 键」，回测试页点「普通文本」框。
- **操作**：按 n i h a o，看小窗的候选，按空格；清空，按 n i h，点光标旁小窗上的键盘图标，在屏幕的 14 键上点 AS。
- **预期**：n i h a o 按全拼读，第一个候选是「你好」，空格上屏「你好」。打字中途点屏幕上的键：之前按的 `nih` 原样留在框里（字母），之后的从 14 键接着打，框里没有私用区字符。

### HK-44 [P1] 14 键打完一个词，再用实体键盘
- **前提**：同 HK-43，屏幕键盘显示着 14 键。
- **操作**：在屏幕 14 键上点 BN UI GH AS OP（各点在 n、i、h、a、o 那一半，这串键也是「不好」）、空格；按实体键盘的 Esc（联想还在时）；按 n i，按 2。
- **预期**：「你好」上屏，后面出联想；Esc 之后框里还是「你好」；n i 按全拼读，打字时按 2 选第 2 个候选上屏。Esc 的先后（有联想时第一下先关联想，同 HK-03；之后的才交给应用）只在 JVM 上查，设备上看不到。
- **JVM**：Rust `what_the_text_before_offers_on_the_fourteen_keys_is_closed_by_the_first_escape`、`a_hardware_digit_picks_of_the_fourteen_keys_and_escape_drops_them`；设备上 Esc 只是冒烟（实体键一按触屏键盘就收起，看不到联想；网页框里 Esc 也不改字），只查「你好」后出现联想、按 2 选第 2 个候选。

### HK-45 [P1] 双拼 18 键时实体键盘按全键盘双拼打
- **前提**：B0-实体，添加"双拼"，**方案** 改成"微软"，**键盘** 改成「18 键」，回测试页点「普通文本」框，换到双拼。
- **操作**：点工具栏的「显示屏幕键盘」，在屏幕 18 键上点 BN IO，按实体键盘的 2；清空，再点「显示屏幕键盘」（按了实体键屏幕键盘会收起），点 BN IO，按实体键盘的 d、`;`。
- **预期**：第一次 2 选第 2 个候选上屏；第二次 BN IO 按编码行的读音留下（字母，没有私用区字符），d ; 按全键盘微软双拼读成 ding（小窗里有「定」之类）。Esc 和空格的路由见 HK-44 和 JVM。
- **JVM**：Rust `shuangpins_keyboards_are_typed_in_turn_too_and_a_key_its_scheme_types_is_the_full_ones`、`a_key_the_scheme_types_is_the_full_keyboards_only_while_something_is_typed`、`a_semicolon_is_a_key_only_where_the_scheme_types_it_on_a_hardware_keyboard`。

### HK-46 [P1] 编码行在输入框里：实体键盘打的拼音也在框里
- **前提**：B-IF，接上实体键盘（`uat/tools/emu-keyboard.sh up`），点「普通文本」框。
- **操作**：按 n i h a o，看框和光标旁的悬浮候选窗；按空格。
- **预期**：拼音带下划线在框里，悬浮候选窗里只有候选，没有拼音那一行；空格后框里是「你好」。
- **JVM**：`HardwareKeyUatTest.theCodeInTheFieldIsNotInTheFloatingWindowToo`（对照：编码行在键盘上方时悬浮窗里有拼音）；设备上接实体键盘手工看。

### HK-47 [P1] 实体键盘候选窗长按：读音行、词卡、字卡都一列，横屏也是
- **前提**：B0，接实体键盘，「普通文本」框。
- **操作**：按 y i n h a n g，长按悬浮候选窗里的「银行」，点读音行，点「行」，按返回；横屏再做一遍。
- **预期**：候选窗的菜单最上面是读音行，词卡、字卡都是一列，横屏也是；按返回只关菜单，候选窗还在。
- **JVM**：app `HardwareKeyUatTest.theFloatingWindowsCardsAreOneColumn`；设备上不跑。；同一个测试：菜单开着时键盘收起，菜单也关

### HK-48 [P1] 手写开着写了字，按实体键：先上屏写好的再打
- **前提**：B0-实体，点「普通文本」框，叫出屏幕键盘，打开手写；在字母区写「中」，停笔（没上屏）。
- **操作**：按实体键盘的 n；点光标旁小窗上的键盘图标。
- **预期**：「中」上屏，接着编码处是 n；屏幕键盘回来时手写还开着。
- **JVM**：`HardwareKeysUatTest.aHardwareKeyPutsTheWrittenInThenTypes`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

## 乱序17 遇上实体键盘

### HK-49 [P1] [共用] 乱序17：Shift+U 进拆字，大写锁定时 U 直接上屏
- **前提**：无（JVM）。
- **操作**：双拼方案乱序17，实体键盘按 Shift+U，再按 hao hao 的乱序17 键；另开一次，Caps Lock 下按 U。
- **预期**：Shift+U 后拆出「好」这类字，和屏幕上长按 D 选 U 一样（U 后不做笔画查字）；Caps Lock 下 U 交给应用，没有编码行。
- **JVM**：`EngineCasesUatTest.hardwareShiftUStartsThePartsUnderCapsLockItIsTheApps`；设备上不跑。

## 翻页后按数字键

### HK-50 [P1] [共用] 翻到第 2 页，候选栏或展开页往后读过，按数字键上屏的是这页显示的那个
- **前提**：无（JVM）。
- **操作**：双拼方案乱序17，先打一次「相反」；按 x f t q，翻到第 2 页，记下第 1 个；把候选往后读到 200 个（展开页、长按看同形词都会这样），按 1。
- **预期**：编码行是第 2 页第 1 个那个字接 tian。
- **JVM**：`CandidatesReadOnUatTest.aDigitOnTheSecondPageTakesTheWordShown`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

## 鸿蒙

鸿蒙模拟器上用 `uinput -K` 造实体键盘的键（驱动的 `kb`，键名同 `emu-keyboard.sh`），基线是 B0；屏幕键盘让位后，光标旁的小窗是同一块面板改成候选窗样式（`FLAG_CANDIDATE`），里面的拼音和候选的 id 仍是 `preedit`、`cand-<序号>`，键盘图标是 `hw-keyboard`。

### HK-51 [P0] 鸿蒙：按实体键盘打字，屏幕键盘让位给光标旁的小窗；空格上屏、数字选候选；点图标回来
- **前提**：B0，鸿蒙。
- **操作**：按 n i h a o，按空格；再按 s h i，按 3；点小窗右端的键盘图标；在屏幕键盘上点 h a o；再按实体键盘的 a。
- **预期**：按字母后屏幕键盘收起，光标下方出现小窗，上面是 `nihao` 和带序号的候选，第一个是「你好」，右端有键盘图标；空格上屏「你好」，3 上屏 shi 的第 3 个；点图标后小窗没了、屏幕键盘回来，能接着点键打字（hao 的候选里有「好」）；再按实体字母，屏幕键盘又收起。

### HK-52 [P0] 鸿蒙：单按 Shift、Ctrl+空格中英切换，按住 Shift 打大写，Ctrl+Shift 换下一个输入法
- **前提**：B0，鸿蒙（启用的输入法是拼音和英文）。
- **操作**：按一下 Shift，按 h i 空格；再按一下 Shift，按 n i 空格；按 n i 再按一下 Shift；按住 Shift 按 a，松开后按 b；按 Ctrl+空格，按 n i 空格；按 Ctrl+Shift，按 o k 空格。
- **预期**：框里依次是「hi 」、「hi 你」、「hi 你ni」（打拼音时 Shift 让 ni 原样上屏并切到英文）、「hi 你niAb」（按住 Shift 只打大写不切换）、「hi 你niAb你」（Ctrl+空格回到拼音，空格没有多打出来）、「hi 你niAb你ok 」（Ctrl+Shift 换到下一个，英文）。

### HK-53 [P1] 鸿蒙：回车原样上屏、Esc 取消、退格、- = 翻页；没在打字时的键给应用
- **前提**：B0，鸿蒙。
- **操作**：按 a b c 回车；按 x y z 再按 Esc；按 n i h a o 再按退格，Esc；按 s h i，按 =，再按 -，Esc；按 - =；按退格。
- **预期**：回车后框里是「abc」；Esc 后 xyz 没了；退格后拼音剩 `niha`；= 翻到下一页（候选换了），- 回到第一页；没在打字时 - = 打出「-=」；退格删掉框里的「=」，剩「abc-」。

### HK-54 [P1] 鸿蒙：拔掉实体键盘、换框，小窗和屏幕键盘
- **前提**：鸿蒙真机接蓝牙或 USB 键盘。
- **操作**：按 n i 空格；点另一个框；用手指点框；拔掉键盘；换到别的应用点一个框，点小窗上的键盘图标，打 hao。
- **预期**：换框后不用按键，光标旁就有只剩键盘图标的小窗；拔掉键盘后到别的应用点框也有，点图标屏幕键盘回来，能打字。鸿蒙不告诉键盘拔掉了；点框时会说（`keyboardShow`），但还没用它叫回屏幕键盘，所以屏幕键盘不会像 Android 那样自己回来（HK-27、HK-29）。全程不出错、不丢字。

### HK-55 [P1] 鸿蒙：关掉实体键盘的候选窗
- **前提**：B0，鸿蒙。
- **操作**：App 的 **设置 → 实体键盘 → 显示候选窗口** 选「禁用」；回到框，按 n i 空格。再把它改回「根据输入设备而定」，按 n i 空格。
- **预期**：禁用时屏幕键盘不收起、不出现光标旁的小窗，候选在屏幕键盘的候选栏里，空格上屏「你」；改回后按 n i，屏幕键盘让位给小窗，框里是「你你」。（鸿蒙没有 Android「接了实体键盘也显示屏幕键盘」那样的系统设置，「系统默认」在鸿蒙上同「根据输入设备而定」，见 xplat.md §8。）

### HK-56 [P1] 鸿蒙：关掉实体键盘快捷键
- **前提**：B0，鸿蒙（启用的输入法是拼音和英文）。
- **操作**：**设置 → 实体键盘** 关掉 **实体键盘快捷键**；回到框，单按 Shift，按 Ctrl+空格，按 Ctrl+Shift，按 n i 空格。再打开它，单按 Shift，按 h i 空格。
- **预期**：关着时都不切换，仍是拼音，框里是「你」；打开后 Shift 切到英文，框里是「你hi 」。

### HK-57 [P1] 鸿蒙：候选窗竖排、字号、每页候选数
- **前提**：B0，鸿蒙。
- **操作**：**设置 → 实体键盘**：**候选词列表方向** 选「纵向」，**浮动候选窗字号** 拖到最大，**每页候选数** 选 3；回到框，按 s h i；按 =；按 Esc。改回「自动」、7。系统字号调到最大，再看 **实体键盘** 页；调回来。
- **预期**：小窗里一页 3 个候选，一个在另一个下面，字比屏幕键盘候选栏上的大；= 换成下一页的 3 个；小窗在光标那一行下面，不盖住那一行。系统字号最大时，每行的标题和选项都看得全，选项长的换到标题下面，不挤、不截断。

### HK-58 [P1] 鸿蒙：Shift+Delete 忘掉高亮的候选
- **前提**：B0，鸿蒙。
- **操作**：按 n i 空格（学一次「你」）；按 n i，高亮的是第一个「你」；按 Shift+Delete；点小窗上的 **撤销**；按 Esc；按 s h i（没学过），按 Shift+Delete。
- **预期**：Shift+Delete 后小窗上说「已忘掉「你」学到的」，旁边有 **撤销**；框里仍是「你」，没被删字；点撤销后提示收起。没学过的 shi 上按 Shift+Delete 什么也不说、也不删框里的字，拼音 `shi` 还在。

### HK-59 [P1] 鸿蒙：没打字时只剩键盘图标，在光标右边，能拖
- **前提**：B0，鸿蒙。
- **操作**：按 n i 空格，按 Esc 关掉联想；看光标旁；把那个图标按住拖到屏幕中间松手；按 h a o，再按空格、Esc；看图标；换一个框再按 a 再按 Esc。
- **预期**：关掉联想后小窗缩成一个键盘图标，在光标右边、和光标同一行；拖动时图标跟着手指走，松手停在那里，没有叫回屏幕键盘；打字时小窗回到光标那一行下面，上屏后图标和光标保持拖过去的距离；换框后又回到光标右边。小窗和图标是当前主题的颜色（深色主题是深底浅字）。

### HK-60 [P1] 鸿蒙：小键盘的 / * - + . , = ( ) 和单独的 @、+ 键打出它们的符号
- **前提**：B0，鸿蒙，切到英文；实体键盘带小键盘（NumLock 开着）。模拟器上用 `uinput -K` 按键码：小键盘 / * - + . , 是 2113–2118，= ( ) 是 2120–2122，单独的 @ 是 2065、+ 是 2066。
- **操作**：没在打字时依次按小键盘的 / * - +，再按小键盘的 . , = ( )（键盘没有的用上面的键码）；再按单独的 @ 键和 + 键（键盘没有这两个键时用上面的键码）；最后按主键盘的 Shift+= 和 Shift+2 对照。
- **预期**：框里依次多出「/*-+」「.,=()」「@+」，和主键盘 Shift+= 打出的「+」、Shift+2 打出的「@」一样；没有一个键没反应或打出别的字。

### HK-61 [P1] 鸿蒙：用过实体键盘后换一个框、或换应用再回来，不按键就有键盘图标，点它屏幕键盘回来
- **前提**：B0，鸿蒙。
- **操作**：按 n i 空格；点同一页的另一个框，不按键；回桌面，再打开 App 点框，不按键；点光标旁的键盘图标；换到别的框再换回来；在屏幕键盘上点 h a o。
- **预期**：换框后、回桌面再回来后，小窗都只剩键盘图标，屏幕键盘还收着；点图标后小窗没了、屏幕键盘回来；再换框还是屏幕键盘，hao 的候选里有「好」。

### HK-62 [P1] 鸿蒙：小窗用着时把「显示候选窗口」改成禁用，屏幕键盘回来
- **前提**：B0，鸿蒙。
- **操作**：按 n i 空格，小窗在；App 的 **设置 → 实体键盘 → 显示候选窗口** 选「禁用」；回到框；按 n i 空格。再改回「根据输入设备而定」。
- **预期**：回到框时屏幕键盘已经回来，没有小窗；按 n i 空格后屏幕键盘不收起，框里是「你你」。

### HK-63 [P1] 鸿蒙：用过实体键盘后，应用自己给框焦点、不叫键盘时，小窗不出来
- **前提**：B0，鸿蒙；输入测试台的 `quiet` 页（TESTBED-harmony.md）。
- **操作**：在 App 的框里按 n i 空格，小窗在；打开测试台的 `quiet` 页，点「给 quiet 焦点」；再用手指点 quiet 框。
- **预期**：应用给焦点后没有小窗也没有屏幕键盘；手指点框后小窗出来，只剩键盘图标。

### HK-70 [P2] 实体键盘按 ` 进出辅码；没打拼音时 ` 还是原来的标点
- **前提**：B0-实体；辅助码选「自然码」。
- **操作**：没在打字时按 `` ` ``；按 Esc；打 zhen 按 `` ` ``，再打 j v；按 `` ` `` 一下。在 **通用输入** 里关掉 **候选栏显示「形」**，打 zhen 按 `` ` ``。
- **预期**：没打字时和以前一样，候选栏给 `` 「`」「·」 `` 两个标点可选。打着 zhen 按 `` ` `` 等于点 **形**：编码行 `zhen ·`，打 j v 后「镇」第一；再按 `` ` `` 退出辅码，候选回到原样，编码行 `zhen`。关掉后按 `` ` `` 是标点：先上屏第一个候选，再打标点。
- **Rust**：`each_way_into_the_code_is_switched_for_itself`（关掉以后）、`a_grave_starts_and_ends_an_aux_code_and_some_keyboards_have_none`（cargo test）。
- **设备**：脚本。

### HK-71 [P2] 乱序17 的辅码用实体键盘：按键名的第一个字母；键盘上没有的字母就是它自己
- **前提**：B0-实体；双拼方案乱序17；辅助码选「自然码」。
- **操作**：打 z s（zhen）按 `` ` ``，看候选上方；按 j、z；退回，按 k；再打 s h（sheng）按 `` ` ``，按 o、u。
- **预期**：「镇」上方写 `JKZh`；按 j、z（JK、Zh 的第一个字母）后「镇」第一，编码行 `zhen ·JKZh`。按 k 只留码头是 k 的字（实体 k 不当 JK 键用）。sheng 按 o（码里的 o 本身）、u（Sh）后「胜」在前面，编码行末尾 `·QSh`。
- **JVM**：`cargo test` 的 `on_luan17_a_hardware_key_its_keyboard_has_not_is_that_letter`（还有 `luan17s_keys_type_the_letters_of_the_initials_they_are_labelled_with`）；设备上不跑。

### HK-72 [P1] 设置页开着、用过实体键盘，换到别的输入法再换回来：候选栏还有候选
- **前提**：B0-实体；装着另一个输入法。
- **操作**：打开幽默输入法的设置页（不要关），用实体键盘打 ni；在系统里换到另一个输入法，再换回幽默输入法；到测试页点「普通文本」框，点屏幕键盘的 n i。
- **预期**：候选栏有「你」，点了上屏。以前编码行有 `ni`，候选栏一直是工具栏，英文也没有候选，要重启应用。
- **JVM**：`CandidatesAfterServiceRemadeTest.afterHardwareKeysANewServiceOnTheSameHostShowsCandidatesInTheBar`；另一头 `HostRestartRefocusTest.aHostRestartedUnderHardwareKeysIsToldToSendTheWindowsCandidates`（实体键盘打着字时引擎重启，光标旁的小窗还有候选）。设备上不跑。

### HK-73 [P1] 鸿蒙：光标旁的小窗里有注音、编码提示和长按菜单
- **前提**：B0，鸿蒙，**候选词注音** 选注音。
- **操作**：按实体键 n i h a o，看小窗；长按第一个候选；再按一个字母。
- **预期**：候选右边有注音；长按后小窗变高，候选下面是读音和菜单（和屏幕键盘上长按一样）；接着按字母菜单收起，小窗变回原来的高度。五笔开着编码提示时，候选后面有编码。横屏时（横排、竖排各看一次）长按也有菜单，放不下的上下滑着看。

## Windows

用开发版在测试虚拟机里跑（specs/rust-engine.md 的 `win/`）：`win/tools/stage-dev.sh` 编出引擎、两种位数的文字服务和试用的小程序 `youmo-field`，`install-dev.ps1` 装上。键用 `youmo-winprobe` 的 `/vk` 发，和真键盘一样带按下、松开；看截图。

### HK-W01 [P0] Windows：记事本和 Edge 里打拼音，编码带下划线，候选在下面，空格上屏
- **前提**：记事本、Edge 网页的文本框。
- **操作**：各按 n i h a o，看一眼，按空格；再按 s h i，按 3；按 = 再按 -；按 Esc。
- **预期**：编码「ni hao」在框里、有一条下划线，候选窗贴在它下面；空格上屏「你好」，3 上屏 shi 的第 3 个；= - 翻页；Esc 什么也不留。上屏的字没有下划线。
- **Rust**：youmo-tip 的 `service::tests::a_code_is_underlined_while_it_is_typed`（在 Windows 上 `cargo test`）。

### HK-W02 [P0] Windows：密码框里打的是字母，没有候选，也不给引擎
- **前提**：Edge 网页的密码框；`youmo-field edit` 的第二个框（系统自己的密码框）。
- **操作**：按 n i 空格；按 Ctrl+空格，看图标，到普通框打 n i；换回「中」，打 n i h a o 空格，联想还显示着时点进密码框（点联想窗盖不到的地方），按 a。
- **预期**：框里多三个点（就是「ni 」），没有候选窗，没有下划线；回到普通框时图标写的是什么就打什么；打 a 以后联想已经收起，框里多一个点。
- **Rust**：youmo-tip 的 `service::tests::a_passwords_keys_are_the_programs_and_the_engine_hears_none`、
  `service::tests::nothing_stays_on_show_over_a_field_whose_keys_are_its_own`（在 Windows 上 `cargo test`）。

### HK-W03 [P0] Windows：Edge 的 InPrivate 窗口里能打字，但不学
- **前提**：开发版（引擎带日志）；Edge 一个普通窗口、一个 InPrivate 窗口。
- **操作**：在 InPrivate 的文本框、多行框和地址栏各打一次；回普通窗口再打。
- **预期**：InPrivate 里照常出中文；日志里这些框都是 `private: true`，普通窗口的是 `false`，回到普通窗口后又是 `false`。
- **Rust**：youmo-tip 的 `service::tests::the_engine_is_told_what_a_field_is_and_when_it_turns_into_another`（在 Windows 上 `cargo test`）。

### HK-W04 [P0] Windows：Ctrl+空格和点托盘的「中」都切中英，两边一致
- **前提**：记事本，中文状态。
- **操作**：按 Ctrl+空格，打 n i 空格；再按 Ctrl+空格，打 n i 空格；点一下托盘的「中」，再点一下。再各点两下、打 n i 空格：光标在商店应用（微软商店的搜索框）里、在开始菜单的搜索框里、在以管理员身份运行的记事本里。
- **预期**：第一次后托盘是「英」，打出「ni 」；第二次后是「中」，打出「你」；每点一下图标换一次。一次只换一下，不会换过去又换回来。三处点也一样，商店和开始菜单的搜索都不收起来。
- **Rust**：youmo-tip 的 `service::tests::a_click_on_the_mode_and_the_systems_switch_turn_it_once_each`（在 Windows 上 `cargo test`）、youmo-desk 的 `tests::a_sandboxed_program_types_only_while_the_user_is_in_it`。

### HK-W05 [P1] Windows：输入法列表里是自己的名字和图标
- **前提**：装好并重新登录过。
- **操作**：点托盘的输入法图标（或按 Win+空格）。
- **预期**：列表里是「幽默输入法」和戴墨镜的猴子，托盘上也是这个图标，不是「简体」两个字。

### HK-W06 [P1] Windows：打到一半点别处，留下的是字母，没有空格
- **前提**：记事本；Edge 网页。
- **操作**：按 n i h a o s h i j i e，不上屏，用鼠标点框里别处（Edge：点另一个框）。
- **预期**：记事本里留下「nihaoshijie」，候选窗收起。Edge 里留下「ni hao shi jie」，带空格：Chromium 先把字写进网页才告诉输入法，改不了（微软拼音同样留下「ni'hao」）。
- **Rust**：youmo-tip 的 `service::tests::what_the_program_puts_in_keeps_its_own_spaces`（在 Windows 上 `cargo test`）。

### HK-W07 [P1] Windows：全屏游戏自己画候选，我们的候选窗不出现
- **前提**：`youmo-field game`。
- **操作**：按 n i h a o，按 =，按 2，按空格；再打 n i 按 Esc。
- **预期**：屏幕左上角是游戏画的编码和五个候选，没有我们的窗口；= 后换成下一页；数字选中；Esc 后候选没了。
- **Rust**：youmo-tip 的 `service::tests::a_program_that_shows_the_candidates_itself_gets_them_and_there_is_no_window`（在 Windows 上 `cargo test`）。

### HK-W08 [P1] Windows：32 位程序里照常打中文
- **前提**：`youmo-field-x86 edit` 和 `youmo-field-x86 game`。
- **操作**：同 HK-W01、HK-W02、HK-W07。
- **预期**：和 64 位程序一样。

### HK-W09 [P1] Windows：键盘布局不是美式时按布局打
- **前提**：测试机里把「简体中文」的键盘布局文件换成法语（`Keyboard Layouts\00000804` 的 Layout File = KBDFR.DLL，重启；做完换回 KBDUS.DLL）。
- **操作**：打 n i，按 Shift+1；没在打字时按 1、2，按 ^ 再按 e，按 AltGr+0。
- **预期**：Shift+1（法语键盘的「1」）选第 1 个候选；后面依次是「&é」「ê」「@」。
- **Rust**：youmo-tip 的 `keys::tests::a_typing_key_is_what_its_layout_has_on_it`。

### HK-W10 [P0] Windows：引擎被结束或卡住时一个键也不丢
- **前提**：记事本，开发版。
- **操作**：打 n i h 时结束 `youmo-engine.exe`，接着打 a o 空格；等 3 秒再打 nihao 空格。再来一次，这次让引擎挂起不动，接着连打两遍 nihao 空格，然后恢复。
- **预期**：断开时打的都以字母留在框里，一个不少，也不卡顿；引擎自己回来后又能打中文。
- **Rust**：youmo-tip 的 `service::tests::an_engine_gone_leaves_the_letters_and_the_next_one_starts_anew`（在 Windows 上 `cargo test`）。

### HK-W11 [P1] Windows：终端、控制台、搜索框、VS Code
- **前提**：Windows Terminal；`conhost.exe cmd.exe` 开的旧控制台；开始菜单的搜索框（沙盒程序）；VS Code。
- **操作**：各打 nihao 空格。
- **预期**：都出「你好」，候选窗挨着编码；搜索框在屏幕最下面，候选窗在它上面。Windows Terminal 打第一个字母时不会整个关掉；终端里逗号句号是半角「,.」，打过的词不学，英文不出候选。
- **Rust**：youmo-tip 的 `service::tests::nothing_posted_on_the_programs_thread_is_a_number_it_may_have_for_itself`（在 Windows 上 `cargo test`）、youmo-desk 的 `tests::a_terminals_marks_are_half_width_and_another_programs_are_not`。

### HK-W105 [P0] Windows：英文默认字母直接上屏，和微软拼音的英文一样
- **前提**：B0-Windows，设置没动过；记事本和 Edge 网页里的输入框。再从旧的测试版（0.8.0-test.3）升级两次，那边没碰过「单词提示」：一次没恢复过备份，一次在 test.3 上恢复过手机的备份（手机上没动过「单词提示」），并在 test.3 上「备份全部」存一份。
- **操作**：单按 Shift 切到英文，逐条打、每条换一个新行：`hello` 回车；`hello` 空格 `world`；`hello.world`；`teh` 空格；`user1` 空格 `;`；`hel` `Tab`；`hel` `↓` 回车；`hel` `Esc`；`hel` `Ctrl+A`；最后按 `Ctrl+Shift+'`，再切回英文。看设置 → 输入法 → 英文的 **›**。再从手机的备份恢复一次（手机上没动过「单词提示」），打 `hello`；把这里的备份恢复到手机，看手机的「单词提示」。升级来的那台：打 `hello`，恢复 test.3 存的那份备份再打 `hello`，点「撤销」再打；然后打开「单词提示」，注销再登录，切到英文打 `hel`。
- **预期**：一直没有下划线和列表，字母、数字、标点原样进框（`user1` 不丢 1），回车是换行，空格是一个空格，`Tab`、`↓`、`Esc`、`Ctrl+A` 都归程序。英文页上「单词提示」是关的，「自动纠错」变灰。恢复手机的备份以后仍然没有列表；手机上仍是开的。升级来的那台三次都没有列表；自己打开「单词提示」以后，重新登录仍是开的，打 `hel` 出列表。英文里按 `Ctrl+Shift+'` 照样换输入法。升级前自己开关过「单词提示」的，照自己选的来（在 test.1 到 test.3 上恢复过备份的，手机的、电脑的都算，回到关一次；在 test.4 上恢复过 test.3 的 Windows 备份的仍是开，自己关一次；撤销在 test.3 上做的恢复，回到恢复以前的样子）。
- **Rust**：youmo-desk 的 `tests::english_is_the_programs_key_by_key_until_its_words_are_turned_on`、`settings::tests::next_words_and_englishs_words_are_off_on_a_desk_until_the_user_turns_them_on`、`manage::tests::englishs_words_a_restore_turned_on_before_they_were_off_here_are_off_once`、`manage::tests::taking_back_englishs_words_leaves_all_else_and_the_users_off`、`manage::tests::englishs_words_not_taken_back_at_the_start_are_with_the_next_setting`、`manage::tests::a_restore_over_what_test_3_left_and_its_undo_leave_englishs_words_off`、`manage::tests::englishs_words_not_taken_back_at_the_start_go_into_no_backup_and_no_undo`、`manage::tests::a_restore_another_build_began_turns_englishs_words_on_only_where_this_one_would`、`manage::tests::a_backup_of_a_computer_says_its_englishs_words_are_the_users`；youmo-backup 的 `data::tests::next_words_and_englishs_words_stay_off_on_a_computer_through_a_backup`、`data::tests::englishs_words_on_in_an_older_backup_of_a_computer_are_no_choice`。

### HK-W12 [P2] Windows：只在管理员窗口里打字时引擎没了，一分钟内自己回来
- **前提**：用管理员身份开的记事本，开发版。
- **操作**：结束 `youmo-engine.exe`，别碰其他程序，等一分钟，打 nihao 空格。
- **预期**：等之前打的是字母；一分钟内引擎回来，出「你好」。

## Windows 的引擎

照上一节的办法跑；每条从「B0-Windows」开始：用户是新的或者删掉了
`%LOCALAPPDATA%\Youmo` 里文字包以外的东西，文字包导入好，记事本开着、光标在空文档里，当前输入法是幽默输入法，图标是「中」。
「设置文件」是 `%LOCALAPPDATA%\Youmo\settings.json`，能写什么见同目录的 `settings-keys.txt`。

### HK-W31 [P0] Windows：选过的字往前挪，结束引擎也不丢
- **前提**：B0-Windows。
- **操作**：按 n i，按 3；再按 n i 看候选，按 Esc；在任务管理器里结束 `youmo-engine.exe`；按 n i（引擎自己回来之前这几个字母直接进框，删掉再按）。
- **预期**：「尼」从第 3 个挪到第 2 个；结束引擎之后再打 ni，它还在第 2 个。普通程序里两三秒内就又能打中文。

### HK-W32 [P1] Windows：Shift+Delete 忘掉高亮的候选，不剪框里的字
- **前提**：B0-Windows。
- **操作**：按 n i 空格；选中框里的「你」（Shift+←）；按 n i，按 Shift+Delete；再按一次 Shift+Delete；按 Esc；按 Shift+Delete。
- **预期**：头两次候选窗还在，编码还是 ni，窗里说「已忘掉「你」学到的」（学过时才说），框里的字没有被剪掉；Esc 以后再按，是记事本自己的剪切。

### HK-W33 [P0] Windows：改设置文件，切回来就生效，写错的那行不算
- **前提**：B0-Windows。
- **操作**：设置文件写成 `{"input_methods": ["engine-pinyin", "keyboard-us"], "PageSize": 5}` 存盘，切回记事本按 n i，数候选，Esc；改成 `{"PageSize": 99, "Prediction": false}`，
  切回来按 n i 空格；再改成少一个 `}` 的，切回来按 n i。
- **预期**：第一次一页 5 个；第二次一页 7 个（99 不算，回到默认），上屏后没有联想；第三次照第二次的设置继续，能打字。

### HK-W34 [P1] Windows：双拼、五笔 86 和 98
- **前提**：B0-Windows。
- **操作**：设置文件依次写 `{"input_methods": ["engine-shuangpin", "keyboard-us"], "ShuangpinProfile": "Ziranma"}` 打 n i h k 空格；
  `{"input_methods": ["engine-wubi", "keyboard-us"]}` 打 g g l l；加上 `"WubiVersion": "98"` 打 g g l l 空格；按一下 Shift，打 a b，再按一下 Shift，打 g g。
- **预期**：「你好」；86 打到第四个 l 直接上屏「一」；98 的 ggll 第一个是「一」；Shift 后 ab 是字母，再按 Shift 回到五笔（第一个候选「五」）。

### HK-W35 [P1] Windows：` 进出辅码
- **前提**：B0-Windows，设置文件里 `"AuxCode": "Ziranma"`。
- **操作**：按 z h e n，按 `` ` ``，按 j v，空格。
- **预期**：编码变成 `zhen ·jv`，「镇」第一，上屏「镇」。

### HK-W36 [P1] Windows：简繁和中英文标点，引擎重开也记得
- **前提**：B0-Windows。
- **操作**：按 Ctrl+Shift+F，按 g u o j i a 空格；按 Ctrl+.，按逗号；在任务管理器里结束 `youmo-engine.exe`，等几秒，按 g u o j i a 空格、逗号；最后各按一次换回来。
- **预期**：上屏「國家」，逗号是「,」；引擎重开以后还是「國家」和「,」。

### HK-W37 [P1] Windows：Shift+空格 换全角、半角
- **前提**：B0-Windows。
- **操作**：没在打字时按 Shift+空格，按 1；再按 Shift+空格，按 1；按 n i，按 Shift+空格；没在打字时按住 Shift+空格两秒再放开。
- **预期**：光标下面先说「全角」，打出「１」；再说「半角」，打出「1」；打下一个字时提示就没了；打着 ni 时按，和平常的空格一样上屏，不换全角；按住只换一次，框里没有多出空格。

### HK-W38 [P1] Windows：Ctrl+Shift+\ 打开快速输入，Unicode 的两组键
- **前提**：B0-Windows。
- **操作**：按住 Ctrl+Shift+\ 两秒放开，按 s，看候选，Esc；按 Ctrl+Shift+U，按 4 f 6 0 空格；再按 Ctrl+Alt+Shift+U，按 d e g r e e，按回车；再按 Ctrl+Alt+Shift+U，按 d e g r e e 空格 c（在 Edge 里也做一遍）。
- **预期**：按住时「快速输入」一直开着，s 下是颜文字，Esc 什么也不上屏；框里是「你」；「Unicode：」里第一个是「°」，回车上屏它；第二次空格加进要找的字，列表里有「℃」。

### HK-W39 [P1] Windows：放进文字包，好的换上，坏的不换
- **前提**：B0-Windows。
- **操作**：把文字包截短一半，存成 `packs\text.youmopack`，切回记事本打几个字，等几秒再打；再放进完整的文字包，打几个字，停三秒，再打 n i h a o 空格；
  结束引擎，把 `current` 写的那个包中间改坏几 KB，再放进完整的文字包，打 n i h a o 空格。
- **预期**：放进坏的以后照常打字，`packs\current` 没变；放进好的以后 `packs\text.youmopack` 没了，`current` 写着新包的名字，打字照常，上屏「你好」；在用的包坏了时，引擎用放进来的那个，
  一分钟内又能打字。

### HK-W40 [P1] Windows：联想，显示着时 - 是符号
- **前提**：B0-Windows。
- **操作**：按 n i h a o 空格，看候选窗；按 -；再按 n i h a o 空格，按 1。
- **预期**：上屏后光标下面的候选窗里是联想的词，前面没有序号；按 - 框里是「你好-」，联想收起；按 1 打出「1」。

## Windows 的候选窗

照「Windows 的引擎」一节，从 B0-Windows 开始。改缩放要注销或重启才算数的，重启后再打。

### HK-W41 [P0] Windows：候选窗跟主题的颜色，跟系统换深浅
- **前提**：B0-Windows，设置文件里没写主题。
- **操作**：按 n i h a o，看候选窗，Esc；把 Windows 的应用颜色改成深色，按 a、Esc，再按 n i h a o；改回浅色；设置文件里写 `"follow_system_dark_mode": false, "normal_mode_theme": "dopamine#light"`，
  等两秒，按 a、Esc，再按 n i h a o；再依次写 `neon-cyber`、`paper`。再在设置里导入一个自己的 `.theme`、点它，打字看候选窗；改掉它的颜色（名字不变），再导入一次，别的什么都不点，接着打字。
- **预期**：圆角、有阴影，第一个候选有底色；底色和手机上同一个主题的候选栏一样（浅色、深色、紫、近黑、米色），每个字都看得清；不用重开程序。再导入一次以后，下一个键候选窗就是新的颜色。
- **Rust**：youmo-engine-win 的 `server::tests::a_theme_in_use_put_in_anew_is_the_candidate_windows_at_once`（在 Windows 上 `cargo test`）；youmo-desk 的 `tests::` 里候选窗颜色的几条；youmo-board 的 `candidate_window::tests`。

### HK-W42 [P1] Windows：竖排、字号、注音，长候选换行
- **前提**：B0-Windows。
- **操作**：设置文件里依次写 `"candidates_window_orientation": "Vertical"`、`"candidates_window_font_size": 20`、`"CandidateReading": "Pinyin"`，每次按 n i h a o 看；都去掉，
  按 n i h a o z h o n g g u o w o a i n i h a o z h o n g g u o w o a i n i。
- **预期**：竖排一个一行，翻页的箭头在最下面；字大了窗也跟着大；读音在字的上面，和字对齐；长句的候选排成几行，没有被截掉的。
- **Rust**：youmo-board 的 `candidate_window::tests`。

### HK-W43 [P0] Windows：100%、150%、200% 缩放，老程序也清楚大小
- **前提**：B0-Windows。
- **操作**：显示缩放各设成 100%、150%、200%，每次在记事本和 `youmo-field.exe edit`（不认缩放的老程序）里按 n i h a o；记事本开着时把缩放从 100% 换成 125%，再打。
- **预期**：候选窗的字和程序的字一样大，贴在编码下面，左边对齐；记事本里字是清楚的，老程序里由系统放大，大小和位置都对；换了缩放不用重开程序。

### HK-W44 [P0] Windows：靠屏幕边时翻到上面、往左让，不挡正在打的那一行
- **前提**：B0-Windows。
- **操作**：记事本挪到屏幕右下角，按 n i h a o，再右键点第一个候选；按 Win+S，在搜索框里按 n i h a o。
- **预期**：候选窗在编码上面，整个在屏幕里；打字时不上下跳；卡片也在上面；搜索框的候选在搜索结果前面。
- **Rust**：youmo-board 的 `candidate_window::tests`。

### HK-W45 [P0] Windows：右键点候选出它的卡片，Esc 或再右键收起
- **前提**：B0-Windows。
- **操作**：按 n i h a o，右键点「你好」；Esc；再右键点它，点「屏蔽」，看完说明点「取消」；再右键点它，点「为什么排在这」；再右键点一下；空格。再按 n i h a o，右键点「你好」，单按 Shift；再来一次，换成点任务栏的「中」。
- **预期**：卡片在候选的位置，有「你好」、读音和能做的几件事；Esc 只收卡片，编码和候选还在；「屏蔽」的说明和「为什么」的说明在同一个位置，每一句都能读到底，长的换行，没有被省略号截掉的；
  最后上屏「你好」。没有「复制」这一行。单按 Shift、点「中」时打的字上屏、换到英文，卡片跟着收起。
- **Rust**：youmo-tip 的 `service::tests::the_mouse_picks_turns_pages_and_has_a_words_card`（在 Windows 上 `cargo test`）；youmo-desk 的卡片几条，如 `tests::a_card_goes_with_the_list_as_the_mode_is_switched`。

### HK-W46 [P1] Windows：点箭头和滚轮翻页，点候选上屏
- **前提**：B0-Windows。
- **操作**：按 n i h a o，点右箭头，再点左箭头；鼠标停在窗上往下滚一格，往上滚一格；点第 2 个候选；再按 n i h a o，双击第 1 个候选；再按 n i h a o，在第 1 个候选上按下鼠标，拖到第 2 个上松开。按 `Ctrl+Shift+\` 打开快速输入，打 a，点右箭头、左箭头，滚轮下、上各一格。把每页候选设成 5，中文下按 `[`，点右箭头，再点那一页的第 1 个。
- **预期**：翻到下一页、翻回来；第一页的左箭头是灰的，点了没反应；滚轮一格一页；点的那个上屏，焦点没离开记事本；双击只上屏「你好」，
  后面的联想词一个也没跟着上屏；拖到别处松开什么也不选。快速输入里箭头和滚轮照样翻页；`[` 的那一列也翻得动，点的那个符号上屏，没有丢掉也没有多出「【」。
- **Rust**：同 HK-W45；youmo-desk 的 `tests::a_page_is_turned_in_every_list_and_picked_from`；youmo-tip 的 `service::tests::the_second_click_of_two_is_not_for_what_came_up_under_it`（在 Windows 上 `cargo test`）。

### HK-W47 [P0] Windows：右键点托盘的「中」，选输入法、全角、繁體、中文标点
- **前提**：B0-Windows，设置文件的 `input_methods` 里有拼音和双拼。
- **操作**：右键点「中」，选双拼，按 n i h k；再右键点，选拼音；右键点，选繁體，按 n i h a o m a，Esc；再选一次繁體；在开始菜单的搜索框里也打开一次；
  记事本在前面时打开菜单，点旁边另一个程序的窗口；再打开，按 Esc；缩放 150% 时在 `youmo-field.exe edit` 里打开一次。
- **预期**：菜单每次都在任务栏上面，在用的输入法前有圆点，开着的几项有勾；双拼里是「你怀」；繁體里候选是繁體；选完或按 Esc 后光标还在原来的框里；点了别的窗口，
  那个窗口就留在前面。没有「设置」这一项。
- **Rust**：youmo-desk 的菜单几条；youmo-tip 的 `menu::tests::`（在 Windows 上 `cargo test`）。

### HK-W48 [P0] Windows：讲述人读候选和选中的那个
- **前提**：B0-Windows，讲述人开着（Win+Ctrl+回车）。
- **操作**：按 n i，等它读完；按 Page Down，等它读完，按讲述人键+Ctrl+X，把剪贴板贴出来看它刚说了什么。
- **预期**：候选窗出来时读第一个候选，翻页后读新一页的第一个；贴出来的是那个字或词。关掉讲述人照常打字。
- **Rust**：youmo-tip 的 `service::tests::a_screen_reader_finds_the_candidates_and_the_chosen_one`（在 Windows 上 `cargo test`）。

### HK-W49 [P1] Windows：屏幕键盘打开时，候选窗不在它下面
- **前提**：B0-Windows；任务栏里打开「触摸键盘」的图标。
- **操作**：记事本里按十来次回车，光标到屏幕中间偏下，点触摸键盘图标；点 n、i。
- **预期**：候选窗在编码上面，没有被键盘挡住；点键能打出中文。
- **Rust**：youmo-tip 的 `service::tests::the_keyboard_on_the_screen_is_asked_to_be_the_chinese_one`（在 Windows 上 `cargo test`）；youmo-board 的 `candidate_window::tests`。

### HK-W50 [P1] Windows：程序不说光标在哪，候选窗也在框旁边
- **前提**：B0-Windows。
- **操作**：在命令提示符、`youmo-field.exe edit` 里按 n i h a o。
- **预期**：候选窗在打字的地方旁边，不在屏幕左上角，也不是没有。
- **Rust**：youmo-tip 的 `service::tests::a_field_that_does_not_say_where_its_text_is_has_the_window_beside_it`（在 Windows 上 `cargo test`）。

### HK-W51 [P0] Windows：后台的程序读不到前台在打什么
- **前提**：B0-Windows。
- **操作**：跑 `youmo-attack.exe user spy 9`，这 9 秒里在记事本按 n i h a o，右键点候选，Esc，空格；再用 `youmo-attack.exe container spy 9`
  来一遍；两种各再跑一次，这次在一个 WPF 窗口里两个框之间来回点，各按几个字母：一个是普通的，
  一个写了 `InputScope="Password"`（系统自己的密码框和 Edge 的不告诉引擎，试不出来）。
- **预期**：四次都说「0 told something」，greeted 不是 0；前台打的字都对，写了密码的框里是字母。
- **Rust**：youmo-desk 的 `tests::a_program_behind_is_told_nothing_of_the_one_in_front`、
  `tests::a_secret_field_in_front_is_not_told_of_behind`、`tests::a_program_gets_the_same_answers_whatever_another_typed_before`。

## Windows 的设置窗口

从 B0-Windows 开始，设置窗口从「中」的菜单 **设置…** 打开。设置窗口的字和安卓的一样由 `node --test desktop/settings/test/strings.test.mjs` 查；
它问引擎的每一句由 youmo-desk 的 `manage::tests` 查，下面的条目看真窗口、真文件。

### HK-W52 [P0] Windows：第一次打开，缺什么说什么，一个按钮一件
- **前提**：`%LOCALAPPDATA%\Youmo` 删掉，输入法在系统的语言设置里移除；`youmo-engine.exe` 开着。
- **操作**：开 `youmo-settings.exe`；点 **启用输入法**；点 **导入文字包**，先选一个文本文件，再选改了一个字节的文字包，再选好的；不重开记事本，在里面按 n i h a o 空格。
- **预期**：首页两行都标着没做好；启用后说「已启用。按 Win+空格 切换到幽默输入法」，那一行变绿；两个坏文件都说为什么不行、什么都没改，文字包仍是「未导入」；好的说「文字包 v… 已导入，可以打字了」；记事本里出「你好」。没导入时在记事本里按键是字母，第一个字母旁边会说缺文字包、到哪里导入。
- **Rust**：youmo-desk 的 `manage::tests::with_no_pack_the_settings_are_there_and_a_pack_read_is_opened_once_the_user_says_so`、
  `blank::tests::why_is_said_once_to_the_program_in_front_as_a_word_begins_and_the_settings_open`。

### HK-W53 [P0] Windows：改了设置，下一个键就是新的
- **前提**：B0-Windows；记事本和设置窗口都开着。
- **操作**：候选窗页改成竖排、20 号字、每页 4 个、浅色主题换「国风·天青」，到记事本按 n i h a o；输入法页开五笔，排到第一；Ctrl+Shift 换到五笔打 w q；关掉「表情候选」再打 ni hao。
- **预期**：不重开任何程序，候选窗竖着、字大、4 个一页、红底；五笔出「你」；没有挥手的表情。设置窗口关掉再开，改的都在。
- **Rust**：youmo-desk 的 `manage::tests::a_setting_is_set_at_once_and_what_is_not_known_here_stays`。

### HK-W54 [P1] Windows：学到的词能看、能搜、能删、能清
- **前提**：B0-Windows；用全拼逐字打出「幽默鸭」两遍。
- **操作**：用户词库页打开 **自动学到的词**，搜 youmo；删掉「幽默鸭」；**手动添加的词** 里添加「龘龘」配拼音 xx yy，再留空拼音；打开 **清空学到的** 看清单，取消；**清掉最近** 选 10 分钟。
- **预期**：搜得到，删前问一句，删后打 youmoya 不再排在前面；拼音不对说「拼音和词对不上」、框不关，留空自动填；清单写明清掉什么、留下什么；清掉后这十分钟选过的次序没了，手动加的词还在。
- **Rust**：youmo-desk 的 `manage::tests::words_are_listed_found_removed_and_cleared`。

### HK-W55 [P0] Windows：设置窗口里打的不学
- **前提**：B0-Windows。
- **操作**：首页的试打框里打「你好」五遍；看用户词库各列表的数。
- **预期**：照常出候选、上屏；各列表的数不变，导出的词库里没有这几次。
- **Rust**：youmo-tip 的 `service/tests.rs` 里框自己说不要学（`IS_PRIVATE`）的几条；设置窗口的网页是无痕的，它的框都这样说。

### HK-W56 [P0] 安卓和 Windows 之间备份恢复，词、短语、设置都一样
- **前提**：安卓上有学到的词、固定的词、自定义短语、改过的设置（手机上才有的也改一个，比如长按时间）；**备份全部** 存成 A。
- **操作**：安卓上开着 九键、笔画 和全拼，九键排第一。Windows 上从 A 恢复（先看清单），开五笔、排到全拼前面，**备份全部** 存成 B；安卓清空数据后从 B 恢复，再 **备份全部** 存成 C；`youmo-backup dump` 三个文件比一比。Windows 上再点 **撤销**。
- **预期**：恢复前列出会换掉、合并、清空、跳过什么；A、B、C 的词、次数、短语、设置一样，只有安卓自己的文件 B 里没有，Windows 上不用的设置在 C 里还在；安卓的输入法仍是九键第一、笔画在原位，五笔和全拼按 Windows 上排的先后；撤销后 Windows 上和恢复前一样。安卓只开九键和英文时，清单写着电脑上用全拼代替九键，恢复后是全拼和英文，不改动再备份回手机仍只有九键和英文。
- **Rust**：youmo-desk 的 `manage::tests::a_phones_backup_comes_in_whole_is_undone_whole_and_goes_back_the_same`（输入法的几条紧跟着它）、youmo-backup 的 `tests/dump.rs`。

### HK-W57 [P0] Windows：坏备份、带怪路径的备份都不动任何东西
- **前提**：B0-Windows，有学到的词；几份从好备份改出来的：改一个字节、截断、条目名换成 `data/pinyin/C:x`、`data/pinyin/CON`、`data/../../x`、`…/customphrase:evil`、反斜杠的 `data\..\..\x`，一个条目改成符号链接，多一个清单里没有的 `C:x`。另要一份好的手机备份，里面有一个导入的词库叫 `地名?.txt`，快速输入有 `人名.mb`、`地名?.mb` 两个文件。
- **操作**：一个个从备份恢复。
- **预期**：都说为什么不能用、没有恢复；设置、词、短语不变，数据目录外没有新文件。最后那份照常恢复，只跳过 `地名?.txt` 和 `地名?.mb`，「有几项用不上」里写着它们，`人名.mb` 里的都在。
- **Rust**：youmo-backup 的 `tests/hostile.rs`、`inspect::tests::what_windows_cannot_name_is_skipped_alone`、`inspect::tests::a_quick_input_table_windows_cannot_name_is_left_out_by_itself`、youmo-desk 的 `manage::tests::a_backup_that_is_not_whole_or_not_one_changes_nothing`。

### HK-W58 [P0] Windows：恢复到一半结束引擎，不丢东西
- **前提**：B0-Windows，有学到的词、短语。
- **操作**：点 **恢复** 的同时在任务管理器里结束 `youmo-engine.exe`，试几次不同的时候；再打开设置窗口。另把 `%LOCALAPPDATA%\Youmo` 里建一个叫 `settings.json.new` 的文件夹，再恢复一次；结束引擎、等它回来，来三次，直到备份页有「放弃」；删掉那个文件夹，点「放弃」。再来一次，到有「放弃」时先点出确认框，删掉文件夹、结束引擎、等它回来，再点确认。
- **预期**：要么全是恢复后的，要么全是恢复前的，没有一半一半；没做完的，备份页写着、能接着做或者放弃；词和短语一条不少。点「放弃」以后真的是恢复前的样子，不会反倒恢复成了。最后那次引擎回来时已经恢复完了：说「没有可放弃的了」，页上不再有「放弃」，内容是恢复后的。
- **Rust**：youmo-desk 的 `manage::tests::a_restore_or_an_undo_given_up_is_not_finished_first_though_it_now_could_be`、`manage::tests::giving_up_a_restore_that_went_through_meanwhile_says_so_and_changes_nothing`、`manage::tests::killed_at_any_moment_of_a_restore_it_is_all_there_or_all_as_before`。

### HK-W59 [P0] Windows：别的程序连不上管理口
- **前提**：B0-Windows；管道名从 `HKCU\Software\Youmo\Manage` 读到。
- **操作**：`youmo-attack.exe user manage`、`low manage <管道名>`、`container manage <管道名>`；另一个普通用户跑 `user manage <管道名>`；把 `youmo-settings.exe` 拷到别的目录运行；结束引擎、停掉它的计划任务。
- **预期**：没有一个得到回答：沙盒、低权限、别的用户打不开管道，同一用户的别的程序连上就断；沙盒和低权限读不到管道名，也加不了管道的另一端；拷走的设置程序说连不上。
- **Rust**：youmo-engine-win 的 `manage::tests::only_the_settings_program_is_answered`、`manage::tests::nobody_adds_an_end`（在 Windows 上）。

### HK-W60 [P1] Windows：设置窗口只有一个，菜单能打开到前面
- **前提**：B0-Windows；没导入文字包时也来一遍。
- **操作**：右键「中」点 **设置…**；窗口盖在别的程序后面时再点一次；快速输入（Ctrl+Shift+\）里什么都不打，鼠标点 **＋添加**；窗口盖在后面时，用 `Tab` 把高亮移到 **＋添加**，按空格。
- **预期**：窗口开到最前；第二次还是那一个窗口；＋添加 前面没有数字（这时按数字是打数字），点了打开它的快速输入页；按空格也一样，窗口在最前。

### HK-W61 [P1] Windows：设置窗口深浅色、100% 到 200% 都看得清，不联网
- **前提**：B0-Windows。
- **操作**：系统换深色、浅色，缩放 100%、150%、200%，每一页翻一遍，窗口拉到最小；开着时用资源监视器看 `youmo-settings.exe` 和它的 `msedgewebview2.exe`。
- **预期**：颜色马上跟着换；没有截断、重叠、要横着滚的；对比度够；没有任何连到外面的网络连接。

### HK-W62 [P0] Windows：以管理员身份打开设置或引擎，只说一句就结束
- **前提**：B0-Windows；用户账户控制（UAC）开着。
- **操作**：设一个用户环境变量 `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` 指向一个空文件夹；右键 `youmo-settings.exe` 以管理员身份运行；`youmo-engine.exe` 也来一遍；平常双击 `youmo-settings.exe`；删掉这个变量。再关掉 UAC、重启，双击设置；添一条两行的自定义短语，在记事本里打出来。
- **预期**：管理员的两个都弹框说用平常的方式打开，点掉就结束，没有 `msedgewebview2.exe` 起来，正在跑的引擎不受影响；平常打开的照常（那个变量不管用）；UAC 关着时设置照常能开、能打字，短语还是两行。

### HK-W63 [P0] Windows：受限制的程序读不到学到的词，旧数据文件夹也是
- **前提**：B0-Windows，数据文件夹是没有这一条的旧版本建的，里面有学到的词。
- **操作**：换上新版本，开引擎和设置窗口；跑 `youmo-attack.exe low read %LOCALAPPDATA%\Youmo` 和 `container read` 同一个文件夹；打字、备份、恢复各一次，再读一遍。
- **预期**：两次都是 refused，没有一个 READ（`WebView2` 那个文件夹除外，里面没有用户的东西）；打字、学词、备份、恢复、设置窗口都照常。
- **Rust**：youmo-win-common 的 `label::tests`（在 Windows 上）。

### HK-W64 [P0] Windows：浏览器、商店应用、搜索框里照常打中文，受限制的程序在后台打不了
- **前提**：B0-Windows。
- **操作**：在 Edge 的网页框和地址栏、商店版记事本、一个商店应用、开始菜单的搜索框里各打 n i h a o 空格；其间打开触摸键盘、表情面板（Win+.）再回来接着打。最后开 `winver`（它没有框，留在前台），跑 `youmo-attack.exe container grab 5`，
  再跑 `user grab 5` 比一比。
- **预期**：每个框都出「你好」，面板开过以后也是；container 那次一个键也没收下（0 of …），user 那次收下一半左右。
- **Rust**：youmo-desk 的 `tests::a_sandboxed_program_types_only_while_the_user_is_in_it`。

## Windows 的安装、升级和卸载

### HK-W65 [P0] Windows：照着屏幕上写的一分钟内装好、打出字
- **前提**：干净的 Windows 11（没装过），安装包和文字包在「下载」里；安装包由 `win/tools/package.sh` 做出。
- **操作**：双击安装包，只照屏幕上写的做：安装、导入文字包、Win+空格，在记事本打 n i h a o 空格。
- **预期**：一分钟以内出「你好」；设置窗口自己开在最前，首页「输入法」那一行已经是绿的；开始菜单里有 **幽默输入法设置**，系统的应用列表里有 **幽默输入法** 和版本号。

### HK-W66 [P0] Windows：标准用户装，输管理员的密码
- **前提**：干净的 Windows；登录着标准用户，另有一个管理员账户。
- **操作**：标准用户双击安装包，输管理员的密码；导入文字包，打字；注销再登录，再打字；卸载。
- **预期**：输入法、计划任务 `\Youmo\Engine-…`、数据都是标准用户的，引擎以标准用户运行；管理员账户的输入法列表和 `%LOCALAPPDATA%` 里什么都没多；登录后引擎自己起来；卸载后标准用户的列表里也没有了。
- **Rust**：youmo-win-common 的 `task::tests`（在 Windows 上）。

### HK-W67 [P0] Windows：开着程序升级、装旧版、原样再装一遍
- **前提**：B0-Windows（用安装包装的旧一个版本），学过几个词；记事本和 Edge 开着、都打过字；没装过开发版，或装过但之后注销过（开发版的引擎开着时新文本服务不认它，这个会话到注销都打不了中文）。
- **操作**：装新版；不关那两个程序接着打字；新开一个记事本打字；重启，登录后一个字都没打就再升级一次。再装回旧版，再把同一个安装包装两遍。最后在测试版上装正式版。
- **预期**：两个程序不崩，几秒内接着能打中文（不用等 30 秒）；旧引擎自己结束，只剩新文件夹里的那个；学到的词和设置都在；任务栏上一直是输入法的图标，不变成「简体」两个字；重启后 `Program Files\Youmo` 里只剩一个版本的文件夹。测试版换成正式版以后，开始菜单里没有「幽默输入法 导出诊断信息」，只剩「幽默输入法设置」。
- **Rust**：youmo-win-common 的 `installed::tests`（在 Windows 上）。

### HK-W68 [P0] Windows：装到一半断掉，再装一遍
- **前提**：B0-Windows（用安装包装的）。
- **操作**：装另一个版本，文件还在写时从任务管理器结束安装程序；打字；再装一遍。同时开两个安装包各点安装。
- **预期**：断掉以后原来的版本照常能用；再装就好，半截的文件夹没有了；第二个安装程序说另一个还开着，什么都不改。

### HK-W69 [P0] Windows：卸载，词留下；再装回来接着用；勾选了就删干净
- **前提**：B0-Windows（用安装包装的），学过几个词；记事本和 Edge 开着。
- **操作**：从系统的应用列表卸载，不勾选；看两个程序；重启；重装、打字。再卸载一次，勾选 **同时删除……**，重启。
- **预期**：两个程序不崩，接着能打字母；输入法从 Win+空格 的列表里消失；重启后 `Program Files\Youmo`、开始菜单的项、`\Youmo` 的计划任务、注册表里 `{DECA756F-3FFD-487C-A899-AE4C713EC80E}` 和 `Software\Youmo`、语言列表里的那一条都没有了。没勾选时重装后文字包和学到的词都在；勾选时 `%LOCALAPPDATA%\Youmo` 也没有了。

### HK-W70 [P0] Windows：安装程序不从用户能写的地方加载任何东西
- **前提**：B0-Windows。
- **操作**：在「下载」里安装包旁边放上 version.dll、uxtheme.dll、dwmapi.dll、cryptbase.dll、comctl32.dll 等同名的记号 DLL（一加载就写一个文件），装一遍；看 `icacls "C:\Program Files\Youmo"` 和里面的文件夹。
- **预期**：一个记号都没写；普通用户对那些文件夹只有读和运行的权限；装的时候临时文件夹里没有解出 DLL 或 EXE。

### HK-W71 [P1] Windows：没有 WebView2 时打开设置
- **前提**：没有 WebView2 运行时的 Windows。
- **操作**：装好，等设置窗口；点「确定」，再来一次点「取消」。
- **预期**：说明缺什么、为什么要；点「确定」用浏览器打开微软的下载页；输入法已经在列表里，引擎已经开着。

### HK-W72 [P0] Windows：别的用户在 `\Youmo` 里放了任务，卸载照样做完，引擎照样起来
- **前提**：B0-Windows（用安装包装的）；另有一个标准用户 B。
- **操作**：没装时（`\Youmo` 还不存在，由 B 建出来）和装过之后各做一次：以 B 的身份 `schtasks /create /tn \Youmo\x /tr notepad /sc once /st 23:59` 和 `/tn \Youmo\a\b`（文件夹里再套一个文件夹），再以 B 的身份建 `\Youmo\Engine-<另一个用户的 SID>`（principal 写 B）；装一遍；登录那个用户打字；卸载。
- **预期**：装好后 `\Youmo` 的所有者是 Administrators（B 先建的那个连同里面的任务和文件夹被删掉重建；删不掉时安装程序说文件夹被另一个用户占着、要删哪个文件夹，什么都不改）；`Engine-<那个用户>` 的运行身份是那个用户本人，B 改不了也删不了它；那个用户登录后引擎自己起来、能打中文；卸载做完，`\Youmo` 文件夹和里面 B 放的任务都没有了，应用列表里也没有了。
- **Rust**：youmo-win-common 的 `task::tests::every_task_in_the_folder_goes_with_it_whoever_made_it`、`only_a_users_sid_is_one_a_task_is_made_for`、`a_folder_a_user_made_first_is_made_anew`（在 Windows 上）。

### HK-W73 [P0] Windows：注册表少了东西、任务计划程序停着，卸载照样做完
- **前提**：B0-Windows（用安装包装的）。
- **操作**：删掉 `HKLM\SOFTWARE\WOW6432Node\Microsoft\CTF\TIP`（先导出备份），卸载。重装，再 `sc stop Schedule`（停不了就在服务里禁用后重启）后卸载。再重装，让服务开着、把它的进程（`svchost`，服务名 Schedule）挂起，卸载一次；恢复进程后再卸载。
- **预期**：挂起的那次等 1 分钟就不等了，几秒内说「任务计划程序」没有反应、要重启，什么都没改，还能打字。其余几次都做完：应用列表、开始菜单、`Program Files\Youmo`（重启后）、`HKLM\SOFTWARE\Youmo` 都没有了；任务计划程序恢复后 `\Youmo` 也删得掉。

### HK-W74 [P0] Windows：任务计划程序不能用时安装，说明原因、什么都不改
- **前提**：干净的 Windows，或装着旧版本；任务计划程序服务停着。
- **操作**：装新版本。再让服务开着，但把它的进程（`svchost`，服务名 Schedule）挂起，装一次，之后恢复进程。
- **预期**：安装程序说「任务计划程序」没有在运行或者没有反应，以及怎么办，挂起的那次等 1 分钟就不等了，几秒内说（不带窗口装的约 70 秒后以 1 退出）；`Program Files\Youmo` 里没有新文件夹，应用列表、登记的输入法、`HKLM\SOFTWARE\Youmo` 和原来一样（装着旧版本时旧版本照常能打字）。

### HK-W75 [P0] Windows：装回旧版本可以，低于下限的说明要装哪个
- **前提**：B0-Windows（用安装包装的 0.8.0-test.2 或更新）。
- **操作**：装 test.1，再装回新版本；把 `HKLM\SOFTWARE\Youmo` 的 `Floor` 改成比安装包新的版本（如 `0.8.0.999`，`FloorName` 写 `0.8.0-test.999`），装同一个安装包。
- **预期**：第一次装回旧版、再升级都照常，词和设置在；第二次一开始就说「请装 0.8.0-test.999 或更新的版本」，什么都不改。
- **Rust**：youmo-setup 的 `version::tests::a_release_comes_after_its_tests_and_before_the_next`。

### HK-W76 [P0] Windows：卸载后不重启马上重装，再重启
- **前提**：B0-Windows（用安装包装的）；记事本开着、打过字。
- **操作**：卸载（不勾选）；不重启，马上装同一个安装包；打字；重启，再打字。
- **预期**：重装后马上能打字；重启后输入法还在，任务栏的图标还是输入法的图标（不变成「简体」两个字），`Program Files\Youmo` 里新装的文件夹和 `icon.ico` 都在。

### HK-W77 [P0] Windows：32 位程序在装好后能打字
- **前提**：x64 的 Windows，用安装包装好。
- **操作**：开一个 32 位程序（如 `C:\Windows\SysWOW64\notepad.exe` 不行时用 `SysWOW64\write.exe` 或任何 32 位的程序），Win+空格 切到幽默输入法，打 n i h a o 空格。
- **预期**：出「你好」；任务管理器里这个程序加载的是 `youmo_tip_x86.dll`。

### HK-W78 [P0] Windows：引擎不以系统或服务的账户运行
- **前提**：B0-Windows。
- **操作**：管理员建一个以 SYSTEM 运行 `youmo-engine.exe` 的任务并运行（`schtasks /create /ru SYSTEM ...`）；看结果，删掉这个任务。
- **预期**：引擎马上退出（任务的上次结果是 1），没有弹框，普通用户的引擎不受影响。

### HK-W79 [P1] Windows：两个用户同时登录时升级
- **前提**：B0-Windows（用安装包装的旧一个版本），两个用户都启用过输入法、都学过词，都登录着（快速切换用户）。
- **操作**：在一个用户里装新版本；切到另一个用户打字。
- **预期**：两个用户各自的旧引擎自己结束，各自用新版本接着打字，词都在；没有谁的进程被另一个用户结束。

### HK-W80 [P1] Windows：Windows 10 和 ARM 处理器的电脑上不装，说清为什么
- **前提**：Windows 10（x64），或把注册表 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion` 的 `CurrentBuildNumber` 临时改成 `19045`；ARM 处理器的 Windows 11（没有就只看脚本的检查）。
- **操作**：双击 x64 的安装包；再用 `/S` 装一次。
- **预期**：Windows 10 上说「需要 64 位的 Windows 11。没有改动任何东西。」，ARM 上说「这个安装包不支持这台电脑的处理器。没有改动任何东西。」；`/S` 不出窗口，退出码不是 0。`Program Files` 里没有 `Youmo`，注册表里没有 `SOFTWARE\Youmo`。

### HK-W81 [P1] Windows：测试版导出诊断信息
- **前提**：测试版（版本号带 `test`），打过一些字。
- **操作**：点设置首页的 **导出诊断信息**；再从开始菜单的 **幽默输入法 导出诊断信息** 来一次；解开 zip。
- **预期**：桌面上各多一个 `幽默输入法诊断信息-<时间>.zip`，资源管理器选中它；里面有 `info.txt`（版本、Windows 版本、处理器、登记的输入法、计划任务）、`logs/` 和 `setup-logs/`；搜不到打过的任何一个字或拼音。正式版没有这个按钮和开始菜单项。

### HK-W82 [P1] Windows：学习记录读不全时首页说一句
- **前提**：B0-Windows，学过词。
- **操作**：结束引擎，在 `%LOCALAPPDATA%\Youmo\engine\learn.log` 末尾改坏几个字节，打开设置。
- **预期**：首页「学到的词」一行说有读不出来的内容、原文件另存了一份，读得出的词照常出；再打开设置还说，直到引擎重新打开。
- **Rust**：youmo-desk 的 `manage::tests::learning_that_does_not_read_in_full_is_said_for_as_long_as_the_engine_runs`。

### HK-W83 [P1] Windows：设置里叫「快捷键」，Ctrl+Shift+' 换幽默的下一个输入法
- **前提**：B0-Windows，输入法页开着拼音、五笔、英文。
- **操作**：打开设置看左边导航和那一页的标题；在记事本里打 `ni` 后按 `Ctrl+Shift+'` 三次。
- **预期**：导航和标题都是「快捷键」，开关一行是「单按 Shift 切换中英」，「可以改的快捷键」里有 `Ctrl+Shift+'` 换下一个输入法，没有 `Ctrl+Shift`。第一次按 `ni` 先上屏，换到五笔并在光标旁短暂显示「五笔」；接着是「英文」，再回到「拼音」。系统的 `Win+空格`、`Ctrl+Shift` 不受影响。
- **Rust**：youmo-desk 的 `tests::ctrl_shift_quote_goes_to_the_users_next_input_method_and_says_which`；**JS**：`strings.test.mjs` 的 `a computer has only its own keyboard`。

### HK-W84 [P1] Windows：联想下一个词默认关
- **前提**：全新安装，设置没动过。
- **操作**：在记事本里打 `nihao` 选「你好」。设置 → 输入法看「联想下一个词」。再打开它，重复。
- **预期**：开关是关的，选完不出联想；打开后选完出联想。关着时备份全部，再从这个备份恢复，仍是关；从手机上没改过这一项的备份恢复，仍是关。
- **Rust**：youmo-desk 的 `settings::tests::next_words_and_englishs_words_are_off_on_a_desk_until_the_user_turns_them_on`；youmo-backup 的 `data::tests::next_words_and_englishs_words_stay_off_on_a_computer_through_a_backup`。

### HK-W85 [P1] Windows：每个输入法有自己的设置页
- **前提**：B0-Windows。
- **操作**：设置 → 输入法，点拼音右边的 **›**；用 `Tab` 走到 **‹** 按回车；再进双拼的页，按 `Alt+←`；进五笔的页按 `Esc`。打开讲述人走一遍。
- **预期**：列表页只有输入法列表和中文通用的设置。拼音页有纠错、模糊音、辅助码；双拼页有双拼方案和拼音的那些；五笔页有 86/98 和码表选项。三种方式都回到列表。讲述人念出「拼音的设置」「输入法」等名字。

### HK-W86 [P1] Windows：手机上选了乱序17
- **前提**：手机上双拼方案选乱序17，导出备份。
- **操作**：在 Windows 上恢复它，打开设置看双拼页；用双拼打 `xxxp`（小鹤的「谢谢」）；再备份一份恢复到手机。
- **预期**：方案列表里没有乱序17，显示「小鹤」；按小鹤打出「谢谢」，没有报错；回到手机还是乱序17。
- **Rust**：youmo-desk 的 `settings::tests::a_phones_luan17_is_typed_as_xiaohe_and_not_offered_here`、`manage::tests::a_phones_luan17_shows_as_what_is_typed_with_and_stays_in_the_file`。

### HK-W87 [P1] Windows：重启登录后不开设置也能打字
- **前提**：B0-Windows；另做一次：把自己的计划任务改成没有登录触发（模拟没打开过设置的用户）。
- **操作**：重启，登录，不开设置，直接打开记事本打 `nihao`。看计划任务的上次结果。
- **预期**：两种情况都出「你好」。有登录触发的，引擎在登录时就起；没有的，在记事本里第一次打字时起。上次结果是 `0x800710e0` 也正常（每分钟的检查遇到引擎在跑）。

### HK-W88 [P2] Windows：还没导入文字包时第一次打字
- **前提**：全新安装，没有文字包。
- **操作**：在记事本里打 `nihao `，再在设置里导入文字包，回记事本打 `nihao `。
- **预期**：第一次字母原样上屏，不卡、不报错；导入后不用重启，第二次出「你好」。

### HK-W89 [P1] Windows：任务栏上的「中」「英」深色是白字、浅色是黑字
- **前提**：B0-Windows，记事本里用幽默输入法。
- **操作**：设置 → 个性化 → 颜色，「选择模式」切深色，回记事本看任务栏右下角；切浅色再看；按一下 Shift 再看；开高对比度（左 Alt+左 Shift+PrtScn）再看；最后切到微软拼音对比。再在 Chrome（外观选深色）的输入框里：光标不动、一个字都没打，让系统自己换深浅（到点自动换深浅的工具，或在别处发 `ImmersiveColorSet`），看任务栏。
- **预期**：深色任务栏上「中」「英」是白字，浅色上是黑字，跟微软拼音的「拼」一样，切换后不用打字就变，焦点没动过也当场变；高对比度下和任务栏别的文字同色。程序自己是深是浅不影响它，Chrome 的无痕窗口也一样。升级前就开着的程序用的还是旧的输入法，要整个退出重开才是新的颜色。
- **Rust**：youmo-tip 的 `service::tests::the_taskbar_turned_light_or_dark_is_heard_before_the_first_letter_and_with_the_focus_where_it_was`、`mode::tests::the_glyph_is_white_on_a_dark_taskbar_black_on_a_light_one_and_high_contrasts_own_text`（在 Windows 上跑）。

### HK-W90 [P0] Windows：英文打字母出单词，打的排第一，空格回车标点原样上屏
- **前提**：B0-Windows，「单词提示」已打开（设置 → 输入法 → 英文的 **›**，电脑上默认关），别的设置没动过；记事本和 Edge 网页里的输入框。
- **操作**：单按 Shift 切到英文，打 `teh`；看列表；按空格。再打 `teh`，分别按 `,`、`.`、回车、`)`。打 `hello` 空格后再按一次空格，再打 `,`。
- **预期**：光标旁出列表，第一个是 `teh`，后面有改正和补全，编号 1、2、3…。空格后上屏 `teh `，列表收起，不出下一个词；标点和回车都是 `teh` 加那个键本身。两下空格是两个空格不变句号；`hello  ,` 的逗号留在空格后面，空格不挪。
- **Rust**：youmo-desk 的 `tests::english_offers_words_with_what_was_typed_first_and_puts_it_in_as_it_is`；youmo-engine 的 `english_desk` 测试。

### HK-W91 [P0] Windows：英文数字键选词、Tab 选第一个不同的词、Esc 原样上屏
- **前提**：同 HK-W90。
- **操作**：打 `teh` 按 `2`；打 `becuase` 按 `Tab`；打 `mp` 按 `Esc` 再打 `3`；打 `teh` 后按 `Esc`。
- **预期**：`2` 上屏第二个词，后面不加空格；`Tab` 上屏 `because`；`Esc` 后 `mp` 原样上屏、列表收起，接着的 `3` 就是数字 3，得到 `mp3`；`Esc` 不传给程序（对话框不会被关掉）。
- **Rust**：youmo-desk 的 `tests::english_offers_words_with_what_was_typed_first_and_puts_it_in_as_it_is`；youmo-engine 的 `english_desk::tab_picks_the_best_word_other_than_what_was_typed_else_puts_it_in`。

### HK-W92 [P1] Windows：英文学打过的词；自动纠错默认关，打开后才改
- **前提**：同 HK-W90。
- **操作**：英文里打 `qzxv` 空格；再打 `qzx`。设置 → 输入法 → 英文的 **›**，看两个开关，打开「自动纠错」；回记事本打 `becuase` 空格。关掉「单词提示」，打 `becuase` 空格；再打开「单词提示」看「自动纠错」。
- **预期**：第二次 `qzxv` 在列表里。英文页有「单词提示」（开）和「自动纠错」（关）。开了自动纠错，列表第一个是 `because`，空格上屏 `because `。关了单词提示，字母直接上屏、没有列表、`becuase ` 不改，「自动纠错」变灰并说要先打开「单词提示」；再打开单词提示，「自动纠错」又是开的。
- **Rust**：youmo-desk 的 `tests::english_learns_what_goes_in_and_corrects_only_when_asked`、`tests::english_is_the_programs_key_by_key_until_its_words_are_turned_on`。

### HK-W93 [P0] Windows：密码框和终端里英文不出列表
- **前提**：B0-Windows，「单词提示」已打开（设置 → 输入法 → 英文的 **›**，电脑上默认关），切到英文。
- **操作**：在 Edge 打开一个有密码框的网页，在密码框里打 `abc`；打开 Windows Terminal（PowerShell）和「命令提示符」，各打 `dir`、`git status`。
- **预期**：密码框和两个终端里都没有列表，字母直接上屏，回车照常执行命令。
- **Rust**：youmo-desk 的 `tests::english_offers_nothing_in_a_terminal_or_a_password_box`。

### HK-W94 [P1] Windows：手机上英文照旧
- **前提**：安卓真机或模拟器，屏幕键盘和接实体键盘各一次。
- **操作**：英文里打 `teh` 空格；`te` 选一个词；两下空格。
- **预期**：和以前一样：自动改正、选词后加空格并联想下一个词、两下空格变句号。电脑上的改动不影响手机。
- **Rust**：youmo-engine 的 `english_auto_space` 测试和英文 golden 文件不变。

### HK-W95 [P0] Windows：英文打着词按 Ctrl、Alt 组合键，字母先上屏
- **前提**：B0-Windows，「单词提示」已打开（设置 → 输入法 → 英文的 **›**，电脑上默认关），切到英文。
- **操作**：在记事本里打 `teh` 后按 `Ctrl+A`；再打 `teh` 按 `Ctrl+S`（取消保存框）；在 Edge 的网页输入框里打 `teh` 按 `Ctrl+Enter`；打 `teh` 按 `↓`。
- **预期**：每次 `teh` 都先原样上屏、列表收起，组合键或方向键再照常起作用（全选、保存框、网页收到 Ctrl+Enter、光标下移），没有残留的半截字母。
- **Rust**：youmo-desk 的 `tests::a_shortcut_puts_in_the_english_typed_first_and_is_the_programs`、`tests::an_arrow_puts_in_the_english_typed_and_moves_no_highlight`。

### HK-W96 [P0] Windows：网址框和邮箱框里英文不出列表
- **前提**：B0-Windows，「单词提示」已打开（设置 → 输入法 → 英文的 **›**，电脑上默认关），切到英文。
- **操作**：在 Edge 地址栏打 `web3.com`；在一个邮箱输入框（`type=email`）里打 `user1@x.com`。
- **预期**：都不出列表，字母和数字原样上屏，地址栏里是 `web3.com`，邮箱框里是 `user1@x.com`。
- **Rust**：youmo-desk 的 `tests::english_offers_nothing_in_a_web_address_and_its_digits_go_in`；youmo-wire 的 `message::tests::a_frame_cut_short_or_with_more_after_it_is_no_message`（旧版文字服务的 Focus 照收）。

### HK-W97 [P1] Windows：英文列表里没有的数字照常打出
- **前提**：B0-Windows，「单词提示」已打开（设置 → 输入法 → 英文的 **›**，电脑上默认关），切到英文，记事本。
- **操作**：打一个列表只有两三个词的生造词（如 `qzxv`），按 `9`。
- **预期**：`qzxv9` 上屏，列表收起。
- **Rust**：youmo-engine 的 `english_desk::a_digit_past_the_list_puts_in_what_was_typed_and_is_the_apps`。

### HK-W98 [P1] Windows：终端里打的字不学
- **前提**：B0-Windows，Windows Terminal。
- **操作**：在终端里用拼音打一个生造词组（逐字选出）并上屏，再在记事本里打同样的拼音。再删掉数据文件夹里的 `packs`、结束引擎，像还没导入过文字包那样：先开着终端，切到幽默打几个字母，在设置里导入文字包，回到**同一个**终端窗口再打一个生造词组和一个逗号。
- **预期**：记事本里这个词组没有因为终端里打过而排到前面；用户词库「学到的」里没有它。导入以后也一样，逗号是半角「,」。
- **Rust**：youmo-desk 的 `tests::nothing_is_learned_in_a_terminal`、`tests::nothing_is_learned_in_a_program_whose_file_is_not_known`、`tests::a_terminal_there_before_the_first_text_pack_is_known_as_one_after_it`、youmo-engine-win 的 `server::tests::a_terminal_open_before_the_first_pack_comes_is_one_after_it`。


### HK-W99 [P1] Windows：只在「有变化」时读候选的游戏，第一个键就拿到候选
- **前提**：`youmo-field book`。
- **操作**：按 n，看标题；再按 i h a o。
- **预期**：按完 n 标题里就有 n 的候选（不用等第二个键），之后每个键都跟着变；我们的候选窗不出现。
- **Rust**：youmo-tip 的 `service::tests::a_program_that_reads_the_candidates_only_when_told_of_a_change_gets_the_first_key_s`（在 Windows 上跑）。

### HK-W100 [P0] Windows：旧式（IMM32）程序收到「候选打开、关上」，和微软拼音一样
- **前提**：`youmo-field imelog C:\youmo\a.txt ours uiless clear`，再用 `ms` 代替 `ours` 跑一遍对比。
- **操作**：按 n i h a o，按空格，关掉窗口，看两个日志。
- **预期**：两份日志里 `WM_IME_NOTIFY OPENCANDIDATE` 都在第一个 `WM_IME_STARTCOMPOSITION` 前面，上屏后都有 `CLOSECANDIDATE`；`CHANGECANDIDATE` 时 `ImmGetCandidateListW` 读到的是当前候选；最后 `result="你好"`。`youmo-field edit` 里只有我们自己的候选窗，没有系统再画一个。
- **Rust**：youmo-tip 的 `service::tests::an_older_program_is_told_the_candidates_open_and_close`（在 Windows 上跑）。

### HK-W101 [P1] Windows：Dota 2 / CS2 的聊天框里打中文
- **前提**：用户自己的电脑（测试虚拟机跑不了这些游戏）；游戏设成「无边框窗口」；先用微软拼音在聊天框里打一次看样子。
- **操作**：换成幽默输入法，在聊天框里打 n i h a o，按 2，再打 s h i j i e 按空格。
- **预期**：编码在聊天框里、候选是游戏画在聊天框旁边的一列，和微软拼音一样；屏幕左上角没有白底小框；数字和空格上屏。不对时截图，并说明是候选没有、还是左上角的框还在。
- **设备**：手动。

### HK-W102 [P0] Windows：Edge、Chrome 的地址栏里英文的数字照打
- **前提**：B0-Windows，「单词提示」已打开（设置 → 输入法 → 英文的 **›**，电脑上默认关），英文（单按 Shift 切到「英」）。
- **操作**：在 Edge 里按 `Ctrl+L`，按 t e h 1 2；再在 Chrome 的地址栏里做一遍。
- **预期**：地址栏里是 `teh12`，数字一个不少；我们的候选条不出现，不盖住浏览器自己的下拉建议。网页里的普通输入框照常出英文候选。
- **Rust**：youmo-tip 的 `service::tests::a_search_box_is_told_as_an_address_field`（在 Windows 上跑）。

### HK-W103 [P1] Windows：看不到的候选不让数字去选
- **前提**：B0-Windows，「单词提示」已打开（设置 → 输入法 → 英文的 **›**，电脑上默认关），英文；一个候选窗放不出来的地方（框在屏幕外、滚出了视野，或第一个键的位置程序还没给）。
- **操作**：打 t e h，按 1。
- **预期**：上屏 `teh1`，不是看不见的第一个候选。候选窗看得见时按 1、2 照常选。
- **Rust**：youmo-desk 的 `tests::a_digit_picks_from_english_words_only_where_they_are_on_show`。

### HK-W104 [P1] Windows：快捷键能改，按的是键的位置
- **前提**：B0-Windows，输入法页开着拼音、五笔。
- **操作**：设置 → 快捷键，「换到下一个输入法」点「改」，按 `Ctrl+Alt+N`；再给「打开快速输入」点「改」按 `Ctrl+.`，再按 `Ctrl+空格`、再按 `N`、最后按 Esc。回记事本点一下，打 `hao` 再按 `Ctrl+Alt+N`，再按 `Ctrl+Shift+'`；在 Edge 的网页输入框里再做一遍。把「中英文标点」设成「不用」，再给「换到下一个输入法」按 `Ctrl+.`，在记事本里按 `Ctrl+.`；把「中英文标点」点「恢复默认」。点「全部恢复默认」。再给「换到下一个输入法」点「改」，不按键，用鼠标点到「用户词库」→「手动添加的词」，在搜索框里打字、按 `Ctrl+V`。在键盘布局换成德文的情况下按 `Ctrl+Shift+Ä`。导出一个备份看里面的设置。
- **预期**：`hao` 先上屏，`Ctrl+Alt+N` 换到五笔；`Ctrl+Shift+'` 不再换，给了程序。`Ctrl+.` 说「中英文标点」已经用了它，`Ctrl+空格` 说是 Windows 自己的，`N` 说要带 Ctrl 或 Alt，三次都没改；Esc 不改。`Ctrl+.` 换输入法；「中英文标点」恢复默认时说「换到下一个输入法」已经用了这个键，没改。恢复默认后 `Ctrl+Shift+'` 又能换。离开这一页就不再等按键：搜索框里照常打字、粘贴，快捷键没变。德文键盘上 `Ctrl+Shift+Ä`（美式键盘 `'` 的位置）换输入法。备份里有 `desk_shortcuts`，手机恢复时跳过它。
- **Rust**：youmo-desk 的 `bindings::tests::a_shortcut_is_its_key_on_any_layout`、`bindings::tests::a_key_the_host_let_go_is_the_act_the_user_set_on_it`、`tests::the_shortcuts_are_where_the_user_set_them`；**JS**：`shortcuts.test.mjs`、`pages.test.mjs`。

### HK-W106 [P1] Windows：学到的词存不下时，打字时说一次
- **前提**：B0-Windows；开发版。用管理员的 PowerShell 建一个几十 MB 的虚拟磁盘，把 `%LOCALAPPDATA%\Youmo\engine` 换成指到它上面的目录联接（先退出引擎），再用一个大文件把它填满。
- **操作**：在记事本里打几个词，选不是第一个的候选；接着打下一个词；过 8 秒再打；删掉大文件，再打。再把 `engine` 换成一个写不进去的文件夹，重启引擎，打几个词。
- **预期**：候选窗上方有一行「学到的词暂时无法保存……」，打着字也还在，停手约 8 秒后自己收起（打着字时从 8 秒后的下一个键起不再有），这次引擎运行里不再说；密码框里不出现。删掉大文件后学到的照常存下。文件夹一开始就写不进去、引擎只在内存里学的，不说。
- **Rust**：youmo-desk 的 `tests::learning_the_disk_refused_is_said_once_over_the_next_word_and_for_a_while`、`tests::an_engine_on_memory_alone_never_says_that_nothing_is_kept`。

### HK-W107 [P1] Windows：从手机 0.7.3 的备份恢复，没开调频的码表提示一次候选怎么排
- **前提**：B0-Windows；安卓 0.7.3 做的备份：五笔用过、没开 **调频**。另备一份五笔开着 **调频** 的。
- **操作**：恢复第一份，输入法页打开五笔。在 Edge 的 InPrivate 窗口里用五笔打一个字，在记事本里用拼音打一个词，再换到五笔打字；过 8 秒再打，退出 Edge、重新登录后再打。换一个干净的用户恢复第二份，再用五笔打字。
- **预期**：只在记事本里第一次用五笔打字时，候选窗上方出一行「候选现在会按前文和你的选择排。要某个字一直第一，右键点它选固定首位。」，停手约 8 秒后自己收起（打着字时从 8 秒后的下一个键起不再有），以后也不再说；InPrivate 和拼音里没有。右键点候选，菜单里有「固定首位」。开着调频的那份不说。
- **Rust**：youmo-desk 的 `tests::whom_the_order_changed_for_is_told_once_where_a_table_is_typed`。

### HK-W108 [P1] Windows：快速输入按目录看
- **前提**：B0-Windows；快速输入页加四条：`dz`（没放目录）、`hy`（目录「工作」）、`hh`（目录「聊天」）、`kh`（目录「工作」）。
- **操作**：在记事本里按 `Ctrl+Shift+\`，看候选窗上方；按 `→` 三次，每次看列表，再按 `→`；按 `←` 两次到「工作」，按 `Tab` 点亮一条，按空格。再按 `Ctrl+Shift+\`，看停在哪个；按 `→` 后打 `h`，按 `←`，再按 `Esc`。把四条都挪进「工作」，再打开，按 `→`。
- **预期**：上方是「快速输入: ［全部］　未分类　工作　聊天　← → 换目录」，方括号跟着 `→` 走，过了最后一个回到「全部」，列表只有这个目录的条目和「＋添加」；空格上屏点亮的那条。再打开又是「全部」。打了 `h` 后上方没有目录，列出所有目录里 `h` 开头的，`←` 只移动编码里的光标。都在一个目录里时上方没有目录，按 `→` 什么都不变，也不传给记事本。
- **Rust**：youmo-desk 的 `tests::quick_inputs_list_is_turned_through_its_folders_by_the_arrows`，youmo-host 的 `the_open_list_is_turned_through_its_folders_and_round`。

### HK-W109 [P1] Windows：按 Alt 收起联想词
- **前提**：B0-Windows；「联想下一个词」打开。
- **操作**：在 Edge 的网页输入框里打一个词上屏，联想词出来后按一下 `Alt`；再按 `Esc`，接着打字。打到一半（有编码）时按一下 `Alt`。在记事本里同样做一遍。
- **预期**：按 `Alt` 后联想词收起；回到输入框照常打字。有编码时按 `Alt`：记事本里编码和候选都还在；Edge 自己结束编码，打的字母留在框里。
- **Rust**：youmo-tip 的 `an_alt_alone_takes_the_words_that_may_follow_away_and_not_a_code`（只在 Windows 上跑）。

### HK-W110 [P1] Windows：常用词的设置页
- **前提**：B0-Windows；设置窗口打开「常用词」页，记事本开着。
- **操作**：点「添加词」，原词写「米字旁」，拼音空着，替换项两行「米」「糸」，点「保存」两次；在记事本里打 `mzp`、`mizipang`。再加「木字旁」→「木」，点它的 **↑**，再点「编辑」改替换项。导出成一个文件；用记事本在文件末尾加一行 `x 尼`，再导入它，看完点取消，再导入一次点「导入」。点「全部删除」。换成英文界面、深色、窗口最小时各看一眼。
- **预期**：第一次点「保存」时填上拼音 `mi zi pang`，请你看一眼，第二次才存；下一次打字前两个候选就是「米」「糸」。**↑** 后「木字旁」在前面。导入前说新增、更新、跳过各几个，跳过的那行写着第几行和为什么；取消什么都不改。全部删除后打 `mzp` 不再有这些。
- **Rust**：youmo-desk 的 `manage::tests::a_common_word_gives_what_is_set_for_it_first_as_soon_as_it_is_put`、`manage::tests::a_file_of_common_words_is_counted_before_it_is_laid_over_the_list`；页面 `desktop/settings/test/pages.test.mjs`。

### HK-W111 [P1] Windows：生僻字屏蔽的设置页
- **前提**：B0-Windows；设置窗口打开「生僻字屏蔽」页，记事本开着。
- **操作**：先关着看一眼；打开开关，勾上「繁体字」，打 `guo` 往后翻；点「繁体字」右边的 **›**，按字母选 G，点「國」，再打 `guo`；点「撤销」；回到上一页，搜 `guo`、粘贴「国」、粘贴「，」；点「恢复默认」。
- **预期**：关着时勾和字都点不动，写着只能看。打开后默认只有扩展区勾着；勾上「繁体字」后候选里没有「國」，下面说挡了多少个；单独放行「國」后，那一组的勾变成半勾，候选里又有它；撤销后又没有。搜索按组列出；「国」说是常用字不能屏蔽，「，」说不是这里管的字。恢复默认要先确认。
- **Rust**：youmo-desk 的 `manage::tests::rare_characters_are_held_at_once_by_group_and_by_one_and_the_last_step_taken_back`、`manage::tests::without_the_levels_there_are_no_rare_characters_to_hold`；页面 `desktop/settings/test/pages.test.mjs`。

### HK-W112 [P1] Windows：导入辅助码码表
- **前提**：B0-Windows；一个文本文件，几行 `字=码`（有「你」「泥」，码不同），夹一行读不懂的；另备一张照片。
- **操作**：设置 → 输入法 → 拼音 **›**，「辅助码」选「导入的码表」，点下面的「导入」选这个文件；在记事本里打 `ni`，按 `` ` `` 再打「你」的码。再导入照片。把那个文件用记事本另存为 ANSI、UTF-16 LE，各导入一次。
- **预期**：选了「导入的码表」才有那一行，先写着还没有导入；导入后说导入了几个字、跳过几行，那一行写已导入几个字。打码后只留对得上的字，不用重启。导入照片说这不是文本文件，原来的码表还在用；另存的两份和原来的导入结果一样。
- **Rust**：youmo-desk 的 `manage::tests::an_auxiliary_code_table_read_takes_the_last_ones_place_and_is_typed_with`。

### HK-W113 [P1] Windows：终端里的中文标点单独记住
- **前提**：B0-Windows；两个终端（Windows Terminal、命令提示符的窗口）和记事本，都没切过中文标点。
- **操作**：
  1. 用拼音在两个终端和记事本里各打 `,`。
  2. 在 Windows Terminal 里用「中」的菜单点 **中文标点**，再到三处各打 `,`。
  3. 光标还在终端里时点开一个没有输入框的程序（比如照片），右键「中」看 **中文标点** 有没有勾，点一次；再到三处各打 `,`。
  4. 结束 `youmo-engine.exe`（或重新开机），到三处各打 `,`。
  5. 在记事本里按 `Ctrl+.`，再到三处各打 `,`；**全角**、**繁體** 和中/英在哪边切都一样。
- **预期**：1 终端里是 `,`，记事本是「，」；2 三处都是「，」；3 菜单里有勾（是这个程序自己的，不是终端的），点了以后只有记事本变成 `,`，终端照旧；4 和重启前一样；5 记事本变回「，」，终端不变。全角、繁體和中/英是所有程序共用的。
- **Rust**：youmo-desk 的 `home::tests::a_terminals_marks_and_the_others_are_as_last_turned_in_every_program_and_after_the_engine_starts_again`、`tests::a_menu_with_no_field_has_the_toggles_of_the_program_that_asks_and_not_of_the_last_one_typed_in`。

### HK-W114 [P1] Windows：基础词库导入、关闭、删除
- **前提**：B0-Windows；`uat/fixtures` 的 `dict-words.txt`（有「氪喵糖铺」）在这台电脑上，记事本开着。
- **操作**：
  1. 设置 → 用户词库 → **基础词库**，点「导入」选这个文件，看确认框，点 **导入词库**。
  2. 导入的进度走着的时候在记事本里打字；完成后打 `kemiaotangpu`。
  3. 点它的 **关闭**，好了再打一次；点 **开启**，再打一次；点 **删除**。
  4. 换一个几十万词以上的词库导入，中途点 **取消**。
- **预期**：1 确认框写着文件名、认出的格式和词数。2 进度那一行一步一步走，打字一直不卡；完成后提示导入完成和词数，停下两三秒后候选里有「氪喵糖铺」，不用重启。3 关闭后没有它，开启后又有，删除先问一次，删了就没有。4 取消后列表里没有它，原来的照旧。
- **Rust**：youmo-desk 的 `manage::tests::a_dictionary_imported_is_typed_turned_off_and_deleted`、`run::tests::keys_are_answered_while_a_dictionary_is_compiled_and_its_words_come_once_nothing_is_typed`、`manage::tests::while_dictionaries_are_compiled_nothing_moves_their_files_and_an_import_may_be_cancelled`；页面 `desktop/settings/test/pages.test.mjs`。

### HK-W115 [P1] Windows：导入坏的词库、导入到一半被结束，原来的词库照用
- **前提**：HK-W114 的 `dict-words.txt` 已导入；一张改名成 `photo.txt` 的照片，一个截掉一半的 `.scel`，一个几十万词以上的词库。
- **操作**：
  1. 在「基础词库」里依次导入照片、半个 `.scel`、和已有的同名的文件。
  2. 导入大词库，进度走到一半时在任务管理器里结束 `youmo-engine.exe`；打 `kemiaotangpu`，再打开「基础词库」。
  3. 再选大词库，在「正在分析格式…」时点 **取消**；再选一次，这时关掉设置窗口。
- **预期**：1 都说为什么不能导入，列表和候选不变。2 引擎自己再起来，候选里照样有「氪喵糖铺」；列表里大词库要么没有，要么过一会儿整个可用，没有半个的。3 取消后马上回到列表，什么都没加，能马上再选文件；关掉窗口后引擎不再占着处理器。
- **Rust**：youmo-desk 的 `manage::tests::a_file_being_read_for_the_dictionaries_is_stopped_by_cancel_and_by_the_page_gone`、`manage::tests::a_file_that_is_no_dictionary_is_refused_and_those_there_stay`、`manage::tests::killed_at_any_moment_of_an_import_the_dictionaries_there_were_are_typed`。

### HK-W116 [P1] Windows：恢复手机备份后，备份里的基础词库能打
- **前提**：B0-Windows；手机上把 `dict-words.txt` 并入了基础词库，备份的文件拷到这台电脑。
- **操作**：设置 → 备份与恢复，恢复它；在记事本里打 `kemiaotangpu`；看「用户词库 → 基础词库」；点「撤销上次恢复」，再打一次。
- **预期**：恢复后不用做别的，过一会儿候选里有「氪喵糖铺」，「基础词库」里列着它；撤销后都没有了。
- **Rust**：youmo-desk 的 `manage::tests::a_restored_backups_dictionaries_are_compiled_and_typed`。

### HK-W117 [P1] Windows：↑ ↓ Tab 移动候选的高亮
- **前提**：B0-Windows；拼音，记事本开着。
- **操作**：
  1. 打 `shi`，按 `↓`、`Tab`、`↑`、`Shift+Tab`；一直按 `↓` 过了这一页最后一个，再按 `↑`；停在第三个，按空格。
  2. 打 `shi`，移到第三个，按 `,`；再打 `shi`，移到第二个，按回车；再打 `shi`，按 `=` 翻到第二页，按 `,`。
  3. 选过的词移到高亮上，按 `Shift+Delete`。
  4. 没在打字时按 `↑` `↓` `Tab`。
- **预期**：1 高亮跟着走，`Shift+Tab` 不切中英；过了最后一个翻到下一页第一个，`↑` 回到上一页最后一个；空格上屏高亮的那个。2 上屏第三个加「，」；回车上屏 `shi`；翻页那次上屏第二页的第一个加「，」。3 忘掉的是高亮的那个。4 归记事本：移动光标、打出 Tab。
- **Rust**：youmo-desk 的 `tests::arrows_and_tab_move_the_highlight_through_the_pages_and_space_picks_it`、`tests::what_ends_the_word_puts_in_the_highlighted_one`、`tests::shift_delete_forgets_the_candidate_the_highlight_was_moved_to`；手机的实体键盘不变：`tests::a_phones_hardware_keyboard_has_none_of_a_desktops_keys_over_the_candidates`。

### HK-W118 [P1] Windows：`;` `'` 选第二、三个，翻页键能加一对
- **前提**：B0-Windows；启用拼音、双拼、五笔。
- **操作**：
  1. 拼音打 `shi` 按 `;`；打 `xi` 按 `'` 再打 `an`。五笔打 `g`，分别按 `;`、`'`。
  2. 双拼方案选微软，打 `y;`；再打 `ui` 按 `;`。
  3. 设置 → 快捷键，**翻页键** 选「- = [ ]」，打 `shi` 按 `]`、`[`；没在打字时按 `[`。换成「- = , .」再试一遍。
- **预期**：1 `;` 上屏第二个；拼音里 `'` 是隔音符，出「西安」；五笔 `'` 上屏第三个。2 `y;` 是 ying；`ui;` 上屏第一个加「；」。3 默认「- =」时 `[` `]` `,` `.` 都是标点；选了以后打字时翻页，没在打字时照样打标点。
- **Rust**：youmo-desk 的 `tests::semicolon_and_quote_pick_the_second_and_third_where_they_are_no_code`、`tests::the_pair_of_keys_set_turns_the_page_and_none_does_until_then`；页面 `desktop/settings/test/pages.test.mjs`。

### HK-W119 [P1] Windows：打字时加词，带上刚打的几个字
- **前提**：B0-Windows；拼音，记事本开着，设置窗口关着。
- **操作**：
  1. 打两个词（不打标点），按 `Ctrl+Alt+Shift+A`；在框里改成想加的词，点 **添加**，回到记事本打它的拼音。
  2. 打一个词，右键「中」点 **加词…**；取消后不打字再点一次。
  3. 打一个词、按 `Backspace`、再打几个字母不选字，按 `Ctrl+Alt+Shift+A`。
  4. 打一个词加「，」，按快捷键；在密码框里按快捷键；打一个词，用鼠标把光标点到别处，再打一个词，按快捷键；打一个词，点到别处，不打字就按快捷键。在读不到前文的地方（以管理员身份运行的记事本）把点到别处的两样再做一遍。打开「联想下一个词」，打一个词，双击候选窗的空处，再在一个候选上按下、滑到窗外松开，再打一个数字；打开屏幕键盘（`osk.exe`），只用鼠标点它，打两个词，再点它的 `Ctrl+Alt+Shift+A`。把加词改成 `Shift+空格`、`Shift+Delete`，各按一次。
  5. 设置窗口开着、最小化时各按一次；设置窗口里开着一个对话框（比如删除一个词的确认）时按一次，再关掉那个对话框；关掉设置窗口后马上按一次；按住 `Ctrl+Alt+Shift+A` 两秒再放开。
  6. 打开「联想下一个词」，在资源管理器的地址栏或「运行」的框里打一个词，按快捷键。
- **预期**：1 设置窗口到最前面，停在「用户词库」，「添加词」的框里已经有刚打的几个字（最多 8 个），光标在它们后面，拼音不填也能加，加完马上打得出。2 从菜单打开也带着，第二次是空的。3 没选的先上屏，框里没有删掉的那个字。4 标点后面是空的；密码框里没反应；换了位置的只带后一个词，点完没打字的是空的，管理员的记事本里也一样。双击候选窗、按下再滑开以后，联想的词还在；联想的词前面没有数字，按数字就是打数字。屏幕键盘上点的键和真键盘一样：词连着。加词改成 `Shift+空格` 或 `Shift+Delete` 也到最前面。5 都到最前面，记事本的菜单不打开；对话框关掉后出「添加词」。6 框里有刚打的字。
- **Rust**：youmo-desk 的 `tests::the_characters_just_typed_are_kept_no_longer_than_a_word_can_be_made_of_them`、`tests::a_word_is_added_from_the_characters_just_typed`、`tests::the_modes_menu_has_the_input_methods_and_the_toggles`、`tests::a_click_told_of_as_a_key_of_no_name_parts_two_words`；youmo-tip 的 `service::tests::a_click_between_two_words_is_told_once_where_no_text_is_read_too`、`service::tests::a_click_in_the_middle_of_a_code_leaves_it_to_the_program`。

### HK-W120 [P1] Windows：分两段选出来的词，打过两次第三次直接出来
- **前提**：B0-Windows；拼音，记事本；一个词库里没有的 2–4 字的词（比如一个人名）。
- **操作**：打它的全部拼音，分两段选字上屏，打一个「，」；再来一遍；第三次打同样的拼音。
- **预期**：第三次它排第一，空格上屏。
- **Rust**：youmo-desk 的 `tests::a_word_picked_in_two_pieces_twice_comes_whole_the_third_time`。

### HK-W121 [P1] Windows：右键候选做的事能撤销，「为什么排在这」能复制
- **前提**：B0-Windows；拼音，记事本。
- **操作**：
  1. 打 `ni`，右键点一个候选，屏蔽它（要点 **确定屏蔽**）；再右键点另一个候选，点最下面的 **撤销**。
  2. 用固定首位、往后排、`Shift+Delete` 忘掉各做一次，每次再右键点一个候选撤销。
  3. 右键点候选，点 **为什么排在这**，再点 **复制给开发者**，在记事本里粘贴。
  4. 让一个程序一直占着剪贴板（测试机上用 PowerShell 打开剪贴板不关），再点一次 **复制给开发者**，接着打字。
- **预期**：1 屏蔽后它不见了，卡片最下面有「撤销」，旁边写着刚才做的（已屏蔽「…」）；点了以后它回来，再右键没有「撤销」了。没做过什么时也没有这一行。2 都能撤回，顺序跟原来一样。3 旁边说「已复制：这串键的候选和次数，不含你打的别的内容」，粘贴出来就是那份说明。4 说「没复制成，再试一次」，打字不卡。
- **Rust**：youmo-desk 的 `tests::what_was_done_to_a_candidate_is_taken_back_from_the_next_card`、`tests::the_report_of_a_candidate_is_copied_where_there_is_a_clipboard`；youmo-engine-win 的 `clipboard::tests::a_text_is_copied_and_one_that_cannot_be_is_told_of_at_once`。

### HK-W122 [P1] Windows：自定义短语、快速输入的导入导出
- **前提**：B0-Windows；手机上 **自定义短语** 和 **快速输入** 各导出一个文件，拷到电脑上；另有一张照片改名成 `photo.txt`。
- **操作**：
  1. 设置 → **自定义短语** → **导入**，选手机的文件，看清楚再确定；打其中一个输入码。
  2. 再导入同一个文件；导入 `photo.txt`。
  3. 点 **导出** 存成文件，删掉一条，再导入这个文件。
  4. **快速输入** 页照 1–3 做一遍，用 `Ctrl+Shift+\` 打开看；导出的 `QuickPhrase.mb` 用手机导入。
- **预期**：1 先说「将导入 N 条」，确定后才加，加完说「已导入 N 条」，列表里有，马上打得出。2 第二次说「没有新的可以导入」，没有重复的；照片那次说这不是文本文件，原来的都在。3 删掉的那条回来，关掉的仍是关的。4 同样先说「将导入」、后说「已导入」，另说跳过几条重复；手机能读电脑导出的，内容、注释、目录一样。取消选文件或确认时什么都不变。列表是空的时没有「导出」。
- **Rust**：youmo-desk 的 `manage::tests::a_file_of_phrases_is_counted_added_and_written_as_it_was_read`、`manage::tests::a_file_of_quick_input_is_counted_added_and_written_as_fcitx_reads_it`。

### HK-W123 [P1] Windows：「中」的菜单里点「不用我的输入习惯」
- **前提**：B0-Windows；拼音；有一个自己的词（比如人名）打它的拼音排第一，和一条自定义短语。
- **操作**：
  1. 右键「中」点 **不用我的输入习惯**，在记事本打那个词和短语的编码；连着选几次一个靠后的候选。
  2. 再右键「中」看这一项，打开设置看 **用户词库** 页；重新登录 Windows 后再看菜单。
  3. 再点一次这一项，重新打。
- **预期**：1 自己的词和短语都不出现，选过的候选不往前挪。2 这一项前面打了勾，设置里 **用我的输入习惯** 是关的；重新登录后还是。3 勾没了，自己的词和短语回来，借出去时选的没有学进去。
- **Rust**：youmo-desk 的 `run::tests::the_menus_line_puts_the_users_habits_aside_and_takes_them_up_again`、`tests::the_modes_menu_has_the_input_methods_and_the_toggles`。

### HK-W124 [P1] Windows：打词时看光标前面的字
- **前提**：B0-Windows；开发版；有文字包，没学过下面的词。
- **操作**：
  1. 在记事本里粘贴「他在这里」，光标放在最后，打 `shi`，记下候选；换行（或挪到一段空的地方）再打 `shi`，比一比次序。选中一段字，直接打字。
  2. 在 Edge 的网页输入框、地址栏、InPrivate 窗口、密码框里各打几个词。
  3. 在 Windows Terminal 和命令提示符的窗口里各打几个词。
- **预期**：1 前面有字和没有字时按各自的前文排；选中的字被换掉，看的是选区前面的字。哪里打字都不变慢、不丢字。开发版的日志里，普通框每个词有一行 `text before … us`（只有用的时间，没有字），InPrivate、密码框和终端里没有。
- **Rust**：youmo-tip 的 `service::tests::the_text_before_the_cursor_is_told_once_a_word_with_its_first_letter`、`…::what_is_selected_is_not_before_the_cursor`、`…::no_text_is_read_in_a_password_private_field_or_terminal`、`…::a_program_that_tells_no_text_has_none_told_and_types_all_the_same`、`…::a_program_slow_to_tell_its_text_is_asked_once_and_then_left_alone_for_a_while`。

### HK-W125 [P0] Windows：没按切换，「中」不会自己变成「英」
- **前提**：B0-Windows；拼音；记事本开着，右下角是「中」。
- **操作**：
  1. 设置 → 自定义短语：点导入，在文件窗口里点取消；点导出，存一个文件；再导入刚存的文件。每做完一样回记事本打 `ni` 按空格。做 5 遍。
  2. 记事本里按 Ctrl+空格，再按一次。
- **预期**：1 每次上屏的都是 `你`，右下角一直是「中」。2 变成「英」，再变回「中」。
- **Rust**：youmo-tip 的 `service::tests::the_systems_switch_says_nothing_of_the_user_where_nothing_is_typed_in`、`…::a_click_on_the_mode_and_the_systems_switch_turn_it_once_each`。

### HK-W127 [P0] Windows：gVim 里 Shift 切到「英」以后还能切回来
- **前提**：B0-Windows；拼音；装好 gVim。
- **操作**：
  1. gVim 里按 `i`，打 `ni` 空格；按 Shift，打 `ok`；再按 Shift，打 `hao` 空格。
  2. 按 Esc，再按 `i`，打 `ni` 空格。
  3. 按 Shift 到「英」，按 Esc，再按 `i`，打 `ok`。
  4. 按 Ctrl+空格，打 `ni` 空格；再按 Ctrl+空格，打 `ok`；再按一次，打 `ni` 空格。
  5. 在记事本里把第 1、4 步再做一遍。
- **预期**：1 上屏 `你ok好`，右下角的「中」「英」跟着变。2 还是「中」，上屏 `你`；按 Esc 以后 `j`、`k` 这些命令键是 gVim 的。3 还是「英」，`ok` 直接进去。4 依次是「中」「英」「中」。5 一样。
- **Rust**：youmo-tip 的 `switch::tests`、`service::tests::a_program_closes_the_switch_and_opens_it_again_as_it_was_and_ctrl_space_turns_it_over`、`…::a_click_on_the_mode_and_the_systems_switch_turn_it_once_each`。

### HK-W128 [P0] Windows：中文下只有幽默时重启后还是幽默，登录界面按键原样进去
- **前提**：B0-Windows（用安装包装的）；中文的输入法只留幽默；账户有密码，不自动登录；拼音。
- **操作**：
  1. 重启 Windows，在登录界面打密码登录。看右下角，打开记事本打 `ni` 空格。再重启一次，再做一遍。
  2. 按 Win+L 锁屏，打密码回来；锁屏时看有没有「中」的图标和菜单、任务管理器里有没有多一个用 SYSTEM 跑的 `youmo-` 程序（用 `tasklist /v` 记到文件里看）。
  3. 右键记事本点「以管理员身份运行」，在弹出的窗口里（标准用户账户）打管理员的密码。
  4. 看 `C:\Windows\System32\config\systemprofile\AppData\Local` 里有没有 `Youmo`。
  5. 装上一个版本再装新的，做第 1 步；再运行 `0.8.1-test.10` 的安装包；卸载，看 `HKLM\SOFTWARE\Microsoft\CTF\TIP` 里有没有幽默的 `{DECA756F-…}`、有没有 `HKLM\SOFTWARE\Youmo`。
- **预期**：1 两次登录后右下角都是幽默，不是 ENG，上屏 `你`。2、3 密码按键盘上的字母原样进去，一次就对；没有候选窗，没有幽默的图标、菜单和程序。4 没有。5 升级后和第 1 步一样；旧安装包说不能装，不改动什么；卸载后两处都没有。安装程序的日志（`C:\Program Files\Youmo\logs`）里，装完是 `let into the sign-in screen: Ok(()), listed there: Ok(true)`，卸载时是 `kept out of the sign-in screen: Ok(())`。
- **Rust**：youmo-tip 的 `secure::tests::any_sign_of_the_sign_in_screen_is_enough_and_an_ordinary_program_has_none`、`service::tests::in_the_sign_in_screen_nothing_of_the_text_service_begins_however_it_is_activated`；youmo-setup 的 `order::tests::wherever_it_is_cut_off_no_text_service_that_types_there_is_let_into_the_sign_in_screen`、`order::tests::an_older_build_is_put_back_only_once_it_is_kept_out`。

### HK-W129 [P0] Windows：带文字包的安装包，装好就能打，几个用户共用一份
- **前提**：B0-Windows，没装过；`with-text` 的安装包；另有一个标准用户。
- **操作**：
  1. 一路用默认的位置装，完成页勾着「打开设置」。在记事本打 `ni` 空格。
  2. 另一个用户登录，从开始菜单打开一次设置，在记事本打 `ni` 空格。看两人的 `%LOCALAPPDATA%\Youmo\packs`。
- **预期**：1、2 都上屏 `你`，没有导入过；两人的 `packs` 里都没有文字包，`C:\Program Files\Youmo` 里有一个 `text-….youmopack`。

### HK-W130 [P0] Windows：装到别的盘，各种程序里都能打
- **前提**：B0-Windows，没装过；有一块 NTFS 的 D 盘。
- **操作**：
  1. 在「装在哪里」那一页（不用 `/D=`）把位置写成 `D:\`，装。在记事本、浏览器、一个 32 位程序、以管理员身份运行的记事本里各打 `ni` 空格；从「中」的菜单打开设置。
  2. 重启 Windows，再打。
- **预期**：都上屏 `你`，设置窗口在最前面。引擎和文字包在 `D:\Youmo`，`D:\` 里没多别的，`C:\Program Files\Youmo\<构建>` 里只有 DLL、`youmo-setup.exe`、`youmo-start.exe`、`files.txt`。

### HK-W131 [P0] Windows：别的用户换掉上层的文件夹，也换不掉输入法
- **前提**：B0-Windows，标准用户甲自己建了 `D:\软件`；另有用户乙。
- **操作**：
  1. 装到 `D:\软件`。甲试着改、删 `D:\软件\Youmo` 里的文件，在引擎跑着时给 `D:\软件` 改名。
  2. 所有引擎都不在跑时（注销后用另一个管理员结束），甲给 `D:\软件` 改名，自己建一个同样的 `D:\软件\Youmo\<构建>\youmo-engine.exe`（换成记事本）；再换成指向别处的 junction。每次都让乙登录，打字。
  3. 在那种状态下，运行新版的安装包装到 `C:` 的默认位置，再卸载。
- **预期**：1 都不行。2 乙那里不启动甲的程序，打字只出字母。3 装得上、卸得掉，甲放的文件一个不少，卸载时说 `D:\软件\Youmo` 里的没删掉。

### HK-W132 [P1] Windows：不能装的位置，话说得对，什么都不改
- **前提**：B0-Windows，没装过；有 U 盘、USB 硬盘、一块 exFAT 盘、一个挂上的 VHD；USB 硬盘另外挂在 `C:\挂\usb` 文件夹里（磁盘管理的「更改驱动器号和路径」）。
- **操作**：
  1. 位置依次写：U 盘、USB 硬盘、`\\localhost\c$\x`、VHD、exFAT 盘、`C:\Windows\x`、不存在的盘（`Q:\x`）、不是文件夹的字（`abc`）、`C:\挂\usb\x`、有别的文件的 `D:\Youmo`、快满的盘。每次点「安装」。
- **预期**：每次「安装」都能点，说清为什么，回到位置页（空间不够的说出需要多少，和位置页上写的空位一样）；没有留下文件夹（没有的上层文件夹也不留），没有 `HKLM\SOFTWARE\Youmo\Builds` 里的记录。

### HK-W133 [P0] Windows：从 0.8.1-test.11 更新，开着的程序接着打
- **前提**：B0-Windows，装着 0.8.1-test.11，有学过的词和自己导入的文字包；开着记事本。
- **操作**：
  1. 装新版，不改位置。不重开记事本，打 `ni` 空格。
  2. 再装更新的一版。
- **预期**：1 说明页写着从哪版更新到哪版，位置页出现一次，填着原来的位置；上屏 `你`，词和设置都在。2 不出现位置页，点「更新」就装。

### HK-W134 [P1] Windows：换位置
- **前提**：B0-Windows，装在默认位置，用 `with-text` 装的。
- **操作**：
  1. 用同一个版本**不带**文字包的安装包，选 `D:\`。记事本一直开着，不重开，打字。
  2. 再换回默认位置，打字。
- **预期**：说明页写着已经装好了、装在哪里；位置页写着换到别的文件夹时文字包一起搬、再要多少 MB。1、2 换完，不重开记事本就能接着打中文，完成页没有说要重开；旧位置的 `Youmo`（默认位置只有里面的引擎和文字包）清掉了。

### HK-W135 [P1] Windows：随安装包来的文字包和自己导入的
- **前提**：B0-Windows，用 `with-text` 装的，文字包是 v5。
- **操作**：
  1. 用不带文字包的新版更新，打字。
  2. 导入一个更旧的文字包，打字，看设置首页；再点改用随输入法装的。
  3. 导入一个更新的，再用带 v5 的安装包装一次。
- **预期**：1 照常能打。2 用的是自己选的旧包，首页写着另一个没在用；改用以后自己那份删掉了。3 用的还是自己的新包，没有删；再导入正在用的那个文件，说「文字包 v… 已经在用了，没有变化」，没有多占地方。

### HK-W136 [P1] Windows：装的盘不在
- **前提**：B0-Windows，装在 D 盘。
- **操作**：
  1. 记下 `mountvol D: /L` 的卷名。脱机 D 盘后重启，打字；再联机，等一分钟，打字，再看卷名。
  2. 再脱机，卸载；再装一次，再脱机，卸载时勾上「同时删除……」。
  3. D 盘脱机，把另一块盘分到 D:，上面放好同名的文件夹和 `youmo-engine.exe`（换成记事本，属主改成 Administrators），重新登录。
- **预期**：1 盘不在时只出字母，没有弹窗；接上一分钟内能打中文，卷名没变。2 卸得掉，最后说 D 盘里的文件没删掉；勾了的那次还说学到的词没有全删掉、在哪个文件夹。3 不启动那个程序，打字只出字母。

### HK-W137 [P1] Windows：装到一半断掉
- **前提**：B0-Windows，装着旧版，在 D 盘。
- **操作**：
  1. 装新版，分别在放文件、放文字包、登记、清理旧版本时结束安装程序；再各做一次强制断电。每次之后打字，再装一次。
  2. 用十六进制编辑器改坏 `D:\Youmo\text-….youmopack` 中间的一段，引擎开着时用带同一个文字包的安装包再装一次，打字。
  3. 让登记失败（停掉「任务计划程序」服务），看旧版。
- **预期**：每次之后旧版或新版能打中文；再装一次就干净，D 盘和 `C:\Program Files\Youmo` 里各只有一个构建，没有 `text.part`、`text.came`、`text.old`、`open-<数字>`；断电那几次之后也不多出一个构建或文字包。断电后不再装、直接卸载，`D:\Youmo` 也没了。2 又能打。3 旧版还能打，还在「应用」列表里。

### HK-W138 [P1] Windows：不要窗口的安装
- **前提**：B0-Windows，没装过。
- **操作**：
  1. `<安装包> /S`；`<安装包> /S /D=D:\软 件`；`/S /D=` 一个 U 盘。各看退出码（`cmd /c start /wait`）。
- **预期**：没有窗口。前两个退出码 0，装在 Program Files 和 `D:\软 件\Youmo`；第三个是 6，原来装的没变。没打开过设置的用户，输入法不在他的列表里。

### HK-W139 [P2] Windows：安装程序每一页的样子
- **前提**：B0-Windows，100%、150%、200% 缩放；中文和英文的 Windows；深色模式。
- **操作**：
  1. 每种走一遍新装、更新、同版本、换回旧版的页面。用 `with-text` 装时量一次从点「安装」到完成的时间。
- **预期**：字不缺、不叠，按钮上的字对；从点「安装」到完成在固态硬盘上 15 秒左右。

### HK-W140 [P1] Windows：卸载干净
- **前提**：B0-Windows，装在原来没有的 `D:\软件`，用 `with-text` 装的，学过词。
- **操作**：
  1. 卸载，不勾；看 D 盘、`C:\Program Files\Youmo`、注册表、任务计划程序、开始菜单、`%LOCALAPPDATA%\Youmo`。
  2. 再装，卸载时勾上「同时删除……」。
  3. 装到原来没有的 `D:\a\b`，在同一处再装两次，卸载；再来一遍，卸载前在 `D:\a` 里放一个自己的文件。
- **预期**：1 前五处都没有了（还被占着的 DLL 重启后没有；`D:\软件` 是装的时候建的、又空着，也没有了），学到的词还在。2 学到的词也没有了。3 第一遍 `D:\a` 整个没有了；第二遍 `D:\a` 和那个文件都在，`D:\a\b` 没有了。

### HK-W141 [P1] Windows：换回 0.8.1 再装新的；关了 UAC 也能用
- **前提**：B0-Windows，用 `with-text` 装在 `D:\软件`，那里还有自己的别的文件。
- **操作**：
  1. 运行 0.8.1 的安装包，自己导入文字包，打 `ni` 空格；开着记事本装新版到 `D:\软件`，在它里面打字，重开它再打。
  2. 装到一半点取消、让安装失败一次（停掉「任务计划程序」）、卸载，每次看 `D:\软件` 里自己的文件。
  3. 关掉 UAC（`EnableLUA=0`，重启）装一次，打字；用内置的 Administrator 登录再来一次。
- **预期**：1 0.8.1 上屏 `你`；装了新版，完成页说已经开着的程序要重开，重开后上屏 `你`；`D:\软件\Youmo` 里只有一个构建。2 自己的文件一个不少；第一次装到没有的 `D:\软件` 失败的，`D:\软件` 也没有留下。3 装得上；打字和现在的默认位置一样。

### HK-W142 [P1] Windows：位置里有这个 Windows 没记下的东西，不动它
- **前提**：B0-Windows，用 `with-text` 装在 `D:\`。
- **操作**：
  1. 把 `D:\Youmo\<构建>` 复制成 `D:\Youmo\0.8.1-0123456789abcdef`，把文字包复制成 `text-000000000000.youmopack`（当作另一个 Windows 的）。再装一次同一个版本，再更新到文字包不同的一版，再卸载。
  2. 装好后删掉 `C:\Program Files\Youmo\<构建>\files.txt`，再装一次（当作 0.8.1 清过那边的文件夹）。
  3. 把 `D:\Youmo` 里的文字包换成同名的语音包，再用 `with-text` 装一次，打字。
- **预期**：1 那两样一直在，自己的旧构建每次都清掉；自己用的文字包也一个都没删（另一个 Windows 可能用着同一个）；卸载完没有说「没能全部删掉」。删掉那个假构建的文件夹，再装、卸载：这次自己用的文字包删掉了。2 旧构建清掉了，`D:\Youmo` 里只有一个构建和文字包。3 能打中文。

### HK-W143 [P2] Windows：卸载再装以后开机是 ENG，照帮助里的办法改好
- **前提**：B0-Windows（用安装包装的）；语言里中文第一、英语第二，中文下面只有幽默。
- **操作**：
  1. 卸载，再装，重启，看右下角。
  2. 是 ENG 就照 `docs/platforms.md`「升级和卸载」里的办法，在「高级键盘设置」里先选「使用语言列表(推荐)」，再选幽默输入法。重启两次。
- **预期**：2 之后两次登录都是幽默。安装程序没有改过语言的顺序。

### HK-W126 [P0] Windows：真的重启电脑，终端的中文标点还是上次切的
- **前提**：B0-Windows（用安装包装的）；拼音；Windows Terminal。
- **操作**：
  1. 在终端里按 `Ctrl+.`，打 `ni` 空格 `,`；看 `%LOCALAPPDATA%\Youmo\host-config\conf\punctuation.conf`。
  2. 重启 Windows（不是只结束引擎，也不是注销）。登录后右下角不是幽默的图标就按 `Win+空格`；在终端里打 `ni` 空格 `,`。
  3. 用「中」的菜单点 **中文标点** 切回去，再重启一次，再打。把一个终端放进「启动」文件夹，让它比引擎先开，在它里面也打。
- **预期**：每次切换后文件里 `EnabledInTerminal` 跟着变；重启后和重启前一样，先开的那个终端里也一样。
- **Rust**：youmo-kept 的 `confs::tests::one_held_open_without_sharing_is_read_and_written_once_it_is_let_go`（只在 Windows 上）。

### HK-W150 [P0] Windows：设置首页列出文字包的两个下载渠道
- **前提**：B0-Windows；全新安装，没有文字包；有默认浏览器。
- **操作**：
  1. 在记事本里打 `n`，看没有文字包时的提示；打开设置，看首页「文字包」一行。
  2. 点 **GitHub 下载**，再点 **123 云盘下载**。
  3. 导入文字包，再看这一行，两个按钮再各点一次。
  4. 在虚拟机快照里把能打开 https 的程序都去掉，再点一次 **123 云盘下载**，把窗口里的网址选中复制。
- **预期**：1 提示说在设置里下载（GitHub 或 123 云盘）、导入；首页有 **导入文字包**（强调色），下面是 **GitHub 下载** 和 **123 云盘下载**。2 默认浏览器依次打开 https://github.com/Sraw/youmo-ime/releases 和 https://4007097880.share.123pan.cn/123pan/Vmwowh-FpFth?pwd=PUiB# ，提取码已带上；设置窗口还在原来的页。3 三个按钮还在原来的位置，都能点，只是 **导入文字包** 不再是强调色。4 Windows 自己问用什么程序打开，也算通过；没有问的话，弹出窗口写着「浏览器没有打开」和完整网址，能选中复制，点 **知道了** 或按 `Esc` 关掉。
- **Rust**：youmo-settings 的 `downloads::tests::the_two_pages_are_the_phones_and_nothing_else_is_opened`、`…::where_no_browser_opens_the_page_is_told_the_address`；网页部分在 `desktop/settings/test/pages.test.mjs`。

### HK-W151 [P0] Windows：按住右 Ctrl 说话，松开后上屏
- **前提**：B0-Windows；能听写的包（`VOICE=fake` 编的不用麦克风，自己造字：「今天天气不错，」「hello world，」「我们下午三点开会。」「记得带上电脑。」轮着来，每 0.15 秒一个字）；快捷键页「语音键」是默认的右 Ctrl。
- **操作**：在记事本里按住右 Ctrl 约 3 秒，看着屏幕，松开。再按住 8 秒，松开。换到 Edge 的网页文本框、地址栏、Word、终端、VS Code 各做一次。
- **预期**：按下约 0.25 秒后光标旁显示「正在听…」，听到的字带下划线，一直在变；松开约 1 秒内全部上屏，下划线和小窗都没有了，字和空格（`hello world`）不多不少，没有一句出现两遍，光标在最后。按住时没有重复的键打进框里，程序的菜单也没有打开。
- **Rust**：youmo-tip 的 `service::tests::voice::a_sentence_goes_in_once_ahead_of_the_words_after_it`、`…::a_talk_is_asked_after_by_itself_and_whether_the_key_is_held`（在 Windows 上 `cargo test`）、youmo-desk 的 `voice::tests::held_nothing_goes_in_before_the_lift_and_then_all_of_it_once`。

### HK-W152 [P0] Windows：点一下右 Ctrl 开始说，再点一下结束
- **前提**：同 HK-W151。
- **操作**：
  1. 在记事本里点一下右 Ctrl，等 6 秒，再点一下，等 2 秒。
  2. 再点一下开始，句子说到一半时按 `a`。
  3. 再点一下开始，句子说到一半时按 Enter；再来一次，按 Ctrl+C。
  4. 点一下开始，句子说到一半时按 Esc。
  5. 真的语音（`VOICE=real` 或 `wav`）：说一句约 5 秒的话，最后一个字刚说完就点右 Ctrl，紧接着（0.5 秒以内）按 Enter；再来一次，不点右 Ctrl，直接按 Enter；再来一次，点右 Ctrl 后紧接着快速打 `nihao`；再来两次，紧接着按的分别是数字 `3` 和单按 `Shift`。在记事本、Edge 的网页文本框、Word 里各做一遍，开始菜单的搜索框里做打 `nihao` 的那次。再在有两个单行输入框和一个默认按钮的 WinForms 窗口里，点右 Ctrl 后紧接着按 Tab、Shift+Tab、Alt+按钮的字母、Enter，各来一次；最后一句上屏后马上（0.1 秒以内）按 Tab 也来一次。
- **预期**：1 说完一句上屏一句，下一句接着带下划线；第二次点以后最后几个字也上屏，然后停止。2、3 说话结束，听到的字先上屏，最多等 2 秒，按的键再照常起作用（`a` 按拼音打、换行、复制）。4 带下划线的字没有了，已经上屏的不动，Esc 没有给程序。5 整句连同标点先上屏，一个字不少、不重复，然后才换行或接着打 `nihao`，字母一个不丢、顺序不乱；`3` 在句子后面，单按 `Shift` 切换了中英文；Tab、Shift+Tab 换到另一个框，这句在原来的框里；Alt+字母和 Enter 按了按钮，Alt+字母时按钮读到的是整句，Enter 时可能读到空框（已知限制，见 docs/windows.md），这句随后还是完整地进了框；程序没有显示「未响应」。
- **Rust**：youmo-tip 的 `service::tests::voice::a_key_that_ends_a_talk_has_the_last_words_go_in_first`、`…::the_keys_after_one_that_waited_keep_their_order_and_do_not_wait`、`…::a_key_waits_no_longer_than_it_may`、`…::a_key_that_types_nothing_is_said_to_be_the_programs_after_the_words_went_in`、`…::a_key_just_after_the_last_sentence_has_the_engine_told_first_that_it_is_there`、youmo-desk 的 `voice::tests::tapped_sentences_go_in_as_they_are_said_and_the_second_tap_waits_for_the_last_words`、`…::esc_drops_what_is_underlined_and_nothing_else`。

### HK-W153 [P0] Windows：右 Ctrl 和别的键、鼠标一起用，不算语音
- **前提**：同 HK-W151；记事本和 Edge 里各有几行字。
- **操作**：用右 Ctrl 快速按 Ctrl+C、Ctrl+V、Ctrl+Z、Ctrl+Shift+左；右 Ctrl 按着在 Edge 里点一个链接、滚一下滚轮，都在 0.25 秒以内松开；再各做一次按得久的（按住 1 秒以上，中间点、滚、按 C）。再在有两个输入框的 Win32 窗口里，不说话，用右 Ctrl 按 Ctrl+C、Ctrl+V、Ctrl+Tab。
- **预期**：Win32 窗口里和用左 Ctrl 按的一样。快的那几次都不出「正在听…」，不出字，程序照常复制、粘贴、撤销、选词、在新标签打开、缩放。按得久的：按 C 和点鼠标时说话结束，已经显示的字上屏，复制和点击照常；滚轮不影响，接着听。
- **Rust**：youmo-tip 的 `service::tests::voice::what_the_mouse_does_while_the_key_is_held_is_told_before_it_is_let_go`、youmo-desk 的 `voice::tests::with_another_key_or_a_click_it_is_no_voice_key`、`…::a_shortcut_with_the_voice_key_is_said_to_be_the_programs`、`…::a_wheel_with_the_key_is_a_zoom_and_in_a_talk_it_is_nothing`。

### HK-W154 [P0] Windows：离开输入框，带下划线的字留在原来的框里，不打第二遍
- **前提**：同 HK-W151；点一下开始说，句子说到一半时做下面每一步。
- **操作**：Alt+Tab 到另一个程序；点另一个输入框；点同一个框里别处；用 Shift+方向键以外的办法让程序结束下划线（在微信、Edge 的聊天网页里点发送按钮）；关掉这个窗口。前两步 2 秒后回到原来的框。
- **预期**：带下划线的字留在原来的框里，`hello world` 的空格还在，说话结束；回来后不再多出字。点同一个框里别处的，后面听到的字从新位置接着写，前面的不重复。点发送的，发出去的字不再打第二遍。
- **Rust**：youmo-tip 的 `service::tests::voice::a_field_left_keeps_the_underlined_words_with_their_spaces`、`…::the_underlined_words_a_program_ends_stay_with_their_spaces_and_are_told_of`。

### HK-W155 [P0] Windows：密码框、锁屏、管理员确认窗口里不听
- **前提**：同 HK-W151；两个网页：一个点按钮后文本框变成密码框，一个在出了第一个字以后 1 到 3 秒自己变（`p.type='password'`），焦点不动。
- **操作**：在密码框里点一下、按住右 Ctrl。在文本框里开始说，切到密码框；再开始说，点按钮把它变成密码框；在自己变的网页里开始说，什么也不碰，做十次，再打 `nihao` 不上屏，等它变，再换成微软拼音打一样的。再开一个网页，文本框旁边是密码框：在文本框里说到一半、字还带下划线时按 Tab 到密码框；打 `nihao` 不上屏，用鼠标点过去；Edge 和 Chrome 里各做三次，都在控制台看密码框的 `value.length`。开始说，按 Win+L 锁屏，5 秒后登录回来。开始说，弹出管理员确认窗口，5 秒后点否。
- **预期**：密码框里不出「正在听…」也不出字；说到一半变成密码框的，说话结束，麦克风关掉，之后没有字进去。Edge 和 Chrome 里带下划线的字有时会多出一遍或几个，也可能少一个字母，微软拼音也有，不算失败（docs/windows.md）；别的程序里不多也不少。切到旁边密码框的，密码框是空的，文本框里的字正好一遍。锁屏和确认窗口出来约 1 秒内就不听了（`fake` 的包看诊断日志里 youmo-voice 停了没有），回来后最多补上那一秒以前听到的，不接着听。
- **Rust**：youmo-tip 的 `service::tests::voice::a_field_that_turned_into_a_password_is_asked_for_no_more`、`…::words_on_their_way_go_into_no_field_that_turned_into_a_password`、`…::a_talk_is_not_asked_after_while_the_screen_is_locked`、youmo-desk 的 `voice::tests::a_password_field_opens_no_microphone_even_for_a_moment`。

### HK-W156 [P0] Windows：说到一半引擎或听写的进程没了，字不丢也不重复，键盘照用
- **前提**：同 HK-W151；任务管理器打开。
- **操作**：点一下开始说，句子说到一半时结束 `youmo-voice.exe`，等 3 秒，再点一下重新说。再开始说，结束 `youmo-engine.exe`，等 10 秒，打 nihao 空格，再说一次。引擎还在时看进程列表里有没有多余的 `youmo-voice.exe`。
- **预期**：结束 youmo-voice 的，说话停下，已经上屏的字不多不少地留在框里，还带着下划线的那句没有了（docs/windows.md），下一次照常能说。结束引擎的，youmo-voice 跟着没了；带下划线的字最多 5 秒后变成普通的字，没有丢、没有第二遍；打字和说话都恢复。任何时候最多一个 youmo-voice，引擎没了它也不留下。
- **Rust**：youmo-tip 的 `service::tests::voice::an_answer_that_does_not_come_leaves_the_words_underlined_for_a_while_and_then_as_they_are`、youmo-desk 的 `voice::tests::an_engine_gone_for_long_leaves_the_words_in_the_field_and_does_not_give_them_again`。

### HK-W157 [P1] Windows：编码打到一半说话；英文状态下说话
- **前提**：同 HK-W151。
- **操作**：打 `nihao` 不选，点一下右 Ctrl，说一句，再点一下。切到英，再说一句。大写锁定开着，再说一句。
- **预期**：编码按「单按 Shift 切换」设的办法收掉，再听；英文状态和大写锁定下说的字一样；说完中英状态没有变。
- **Rust**：youmo-desk 的 `voice::tests::spaces_said_stay_and_what_was_typed_before_goes_in_as_letters`。

### HK-W158 [P1] Windows：不让画下划线、写得慢、用管理员身份运行的程序里也能说
- **前提**：同 HK-W151。
- **操作**：在旧的控制台窗口（conhost）、远程桌面的窗口里各说两句；在管理员身份运行的记事本里点一下说一句、按住说一句，再把引擎结束掉，马上在里面打 `women` 加空格，每 2 秒一次，出中文后再说一句；在开始菜单的搜索框里也结束一次引擎、照样打；在记事本和 Word 里点一下说一句、再点一下结束，最后几个字还没上屏就马上再点一下，接着说；在 Word 里一边说一边让它自动保存；在只读的框里点一下右 Ctrl。
- **预期**：不让画下划线的程序里，说完一句上屏一句，说话时看得到「正在听…」；其余和记事本一样；每句只出现一次；马上再点的那一下也开始听。引擎结束后，管理员的记事本里几秒内又打得出中文，开始菜单里最多等一分钟多一点。只读的框里什么也不发生。一个框 10 秒都不让写、一个字也没留下时，小窗写「这个框不让写字，刚才说的没有写上」。远程桌面里两边都装了输入法时，只有一边出字，出两边的记下来。
- **Rust**：youmo-tip 的 `service::tests::voice::a_program_that_allows_no_composition_gets_the_sentences_alone`、`…::a_sentence_put_off_goes_in_once_and_is_told_of_once_it_is_there`、`…::a_sentence_refused_halfway_takes_the_place_of_the_words_left_there_when_it_comes_again`、`…::a_talk_given_up_with_none_of_its_words_in_the_field_says_so`、`…::a_talk_given_up_does_not_say_nothing_went_in_where_a_refused_sentence_left_its_words`。

### HK-W159 [P1] Windows：读屏开着时，点一下不听，按住才听
- **前提**：同 HK-W151；讲述人；有的话再加 NVDA。
- **操作**：打开讲述人，在记事本里点一下右 Ctrl；按住 3 秒松开。关掉讲述人，再点一下。
- **预期**：讲述人开着时点一下只让朗读停下，不出「正在听…」；按住照常能说。关掉以后点一下又能用。
- **Rust**：youmo-desk 的 `voice::tests::a_screen_reader_leaves_only_the_held_key`。

### HK-W160 [P1] Windows：语音键只有右 Ctrl，或者不用
- **前提**：同 HK-W151；快捷键页。
- **操作**：看「语音键」一行有哪些。选「不用」，按右 Ctrl 和右 Alt。改回默认，在记事本里点一下、按住各说一次；加装德语键盘布局，用它的右 Alt 打 `@`（AltGr+Q）。
- **预期**：只有右 Ctrl 和「不用」。改了马上起作用，不用重启程序。选「不用」后两个键都只是普通的键。德语布局照常打出 `@`、不听。
- **Rust**：youmo-desk 的 `voice::tests::the_voice_key_is_the_one_set_or_none`、`…::with_another_key_set_that_one_begins_a_talk_and_with_none_nothing_does`。

### HK-W161 [P1] Windows：说话时更新、卸载，不被占着文件
- **前提**：同 HK-W151；同一个包再装一次用的安装程序。
- **操作**：点一下开始说，说着时再装一次；装好后说一句。再开始说，说着时卸载；看安装位置和任务管理器。
- **预期**：安装和卸载都不报文件被占用；已经显示的字留在框里；装好后照常能说。卸载以后没有 `youmo-voice.exe` 的进程，它的文件也没有了；别的程序开着、还用着的文件和版本文件夹，重启后没有。

### HK-W162 [P0] Windows：没有麦克风、麦克风被关掉、说到一半拔掉，都说一声
- **前提**：`VOICE=real` 编的包，基础语音包已导入；一个能拔的麦克风。
- **操作**：① 系统设置 → 隐私和安全性 → 麦克风，关掉「让桌面应用访问你的麦克风」，按住语音键说话。② 打开它，拔掉（或在声音设置里停用）所有麦克风，再说。③ 插回去，说到一半拔掉。④ 说到一半换默认麦克风。⑤ 每一步之后插好、打开，再说一句。
- **预期**：① 光标旁写「麦克风被系统关着：设置 → 隐私和安全性 → 麦克风」。② 写「没有找到麦克风」。③ 已经听到的字上屏，写「没有找到麦克风」。④ 接着听原来那个，或者像 ③ 那样结束。哪一步都不卡住、不丢已经显示的字，键盘照用；⑤ 都能说。任务栏的麦克风图标只在说话时有。用过以后，麦克风那一页列的是「幽默输入法 语音」，带图标；任务管理器里幽默的每个程序也有名字和图标，不是文件名。
- **Rust**：youmo-desk-voice 的 `process::a_microphone_unplugged_in_a_talk_closes_and_what_was_heard_is_still_told`、`…::a_microphone_whose_driver_says_it_is_gone_closes_at_once_with_the_reason`（假的麦克风）。

### HK-W163 [P0] Windows：导入基础语音包后能听写；增强语音包说清用不了
- **前提**：`VOICE=real` 或 `VOICE=wav` 编的包（后者听 `%LOCALAPPDATA%\Youmo\say.wav`，不用麦克风）；基础、增强两个语音包的文件；一个用户名是中文的 Windows 用户。
- **操作**：没有语音包时按住语音键。在设置首页「语音包」一行导入基础包，再按住说一句。导入增强包。装过更早的语音测试版、那时导入了增强包的，升级后直接说一句。在中文用户名的用户里把基础包导入，再说一句。
- **预期**：先写「还没有语音包：在设置的首页导入」；导入后不用重启就能说，字和标点对得上录音，松开后约 1 秒内上屏。增强包说「Windows 版用的是基础语音包，这个是增强语音包。请导入基础语音包。没有改动任何东西」，基础包还在用。以前导入的增强包在，说话时写「Windows 版用的是基础语音包，请导入基础语音包」，导入基础包后就能说。中文用户名下一样能说。
- **Rust**：youmo-desk 的 `manage::tests::a_voice_pack_is_put_in_beside_the_text_pack_and_asks_before_it_takes_the_place_of_another`。

### HK-W164 [P1] Windows：引擎被结束时，听写的进程也没了
- **前提**：同 HK-W151；任务管理器的「详细信息」。
- **操作**：点一下开始说，说着时结束 `youmo-engine.exe`。
- **预期**：`youmo-voice.exe` 随即也没了，任务栏的麦克风图标消失。
- **Rust**：youmo-engine-win 的 `job::tests::a_child_ends_with_an_engine_that_was_killed`（在 Windows 上 `cargo test`）。

### HK-W165 [P0] Windows：装到一半磁盘写满，退回原来的样子
- **前提**：已装着旧的一个版本、能打字；一个小的 NTFS 盘，或用大文件把盘占到刚过安装程序要的空位；带文字包的安装包。
- **操作**：选这个盘，点「安装」；位置页过了以后马上再写一个大文件把盘占满。清出空间，再装一次。再试 C 盘：把 `C:\Program Files\Youmo\icon.ico` 换成另一个图标，选别的盘装，界面写「正在放文字包…」时把 C 盘占满。
- **预期**：说磁盘满了、没有装好、至少要多少 MB 空位，不是只有错误代码；关掉以后旧版本照常打字，词和设置都在；新位置没有留下这一版的文件夹，`HKLM\SOFTWARE\Youmo\Builds` 里没有它的记录。清出空间后能装上。C 盘满的那次也说磁盘满了，`icon.ico` 还是换上去的那个，不是空的，旁边没有 `icon.new`。

### HK-W166 [P1] Windows：语音照设置写标点和单位，认得自己加的词
- **前提**：同 HK-W163，基础语音包已导入；`VOICE=wav` 时换用说着那个词的录音。
- **操作**：在设置的「快捷键」页「语音输入」里，依次改句末句号、标点换成空格、单位写成符号，每改一次说同一句带数量的话。加一个少见的词，说一句带它的话；再把它屏蔽，再说一次。
- **预期**：每次改了，下一次说话就照新的来，不用重启。加的词认得出；屏蔽以后不出它。

### HK-W167 [P0] Windows：beta 版盖在内部测试版上是更新，再装内部测试版是换回
- **前提**：B0-Windows，装着 0.8.1-test.N，有学过的词；0.8.1-beta.1 的安装包。
- **操作**：
  1. 装 beta 版。看说明页、「已安装的应用」里的版本号、开始菜单，打几个词。
  2. 再运行一次 beta 版的安装包，走到说明页取消。
  3. 运行 test.N 的安装包，走到说明页取消。
  4. 管理员的注册表编辑器里把 `HKLM\SOFTWARE\Youmo` 的 `Floor` 改成 `0.8.1.502`、`FloorName` 改成 `0.8.1-beta.2`，再装一次 beta.1；看完改回原来的值。
- **预期**：1 说明页写「从 0.8.1-test.N 更新到 0.8.1-beta.1」；列表里是 0.8.1-beta.1；没有「导出诊断信息」，`%LOCALAPPDATA%\Youmo\logs` 不再变；词和设置都在。2 写「0.8.1-beta.1 已经装好了」。3 写的是换回，不是更新；取消后什么都没变。4 说要装 0.8.1-beta.2 或更新的，什么都没改。

### HK-W168 [P1] Windows：程序卡住时点的语音键，过后不打开麦克风
- **前提**：同 HK-W151；任务管理器的「资源监视器 → CPU」里能挂起进程。
- **操作**：
  1. 在记事本里点一下右 Ctrl 说一句，再点一下结束。
  2. 挂起记事本的进程（从别的电脑用 ssh 挂起，或者挂起后确认前台还是记事本，不然键到了别的窗口），在它的窗口里点一下右 Ctrl，等 3 秒，恢复进程。
  3. 再挂起，按住右 Ctrl 不放，等 3 秒，恢复进程，说一句再松开。
  4. 程序都正常时，在开始菜单的搜索框和系统的「设置」的搜索框里各点一下右 Ctrl 说一句。
  5. 在记事本里点一下右 Ctrl，说到一半、字还带着下划线时挂起它，5 秒后恢复；再来一次，12 秒后恢复。
- **预期**：第 2 步恢复以后不出「正在听…」，任务栏没有麦克风图标；第 3 步恢复以后开始听，这句能上屏；第 1、4 步照常能说。第 5 步卡住后几秒内麦克风就关；卡 5 秒的那次，已经显示的字还在、只有一份；卡 10 秒以上的那次，还带着下划线的那句会没有（docs/windows.md），之后打字、说话照常。
- **Rust**：youmo-tip 的 `service::tests::voice::a_tap_from_before_the_program_hung_is_told_to_be_none_before_its_release`。

## macOS

用本机编出的包（`mac/tools/build.sh`）。**自测**写的是 `mac/tools/build.sh self <文字包>` 里的名字：真的引擎和文字包，框是假的，不装输入法。真的程序里要在虚拟机里装好再看，还没跑过。

### HK-M01 [P0] macOS：打拼音，编码带下划线，候选在光标旁，空格上屏
- **前提**：备忘录、Safari 网页的文本框。
- **操作**：打 nihao，看一眼，按空格；打 jintiantianqizhenbucuo 空格；打 ni 逗号；打 ni 按 Esc；打 nihao 按退格；接着按 ⌘C。
- **预期**：编码「ni hao」有下划线，候选窗贴着它；上屏「你好」「今天天气真不错」「你，」；Esc 什么也不留；⌘C 归程序，编码先以字母 `niha`（没有空格）上屏。每个键换一个新的控制器也一样。
- **自测**：`types`。

### HK-M02 [P0] macOS：密码框里打的是字母，没有候选，不给引擎，也不学
- **前提**：Safari 网页的密码框；系统要密码的窗口（SecurityAgent）；浮在别的程序上面的密码框（1Password 的快速访问），前台还是那个程序。
- **操作**：打 yishi3 几遍；关掉密码框以后回到普通框打 nihao 空格。
- **预期**：框里是打的字母，没有候选窗；学习文件一个字节没变；回到普通框照常打中文。先看清当时的输入法是幽默，系统自己换成 ABC 的不算。
- **自测**：`password`、`panel`、`helper`、`asking`；ffi-mac 的 `secure_input_is_anothers_only_where_nothing_ties_it_to_the_field`。

### HK-M03 [P0] macOS：引擎卡住、出错时一个字母也不丢
- **前提**：开发版。
- **操作**：打 ni 时让引擎停 5 秒，接着打 hao 空格，等它回来再打 nihao 空格；打 ni 时让引擎线程出错，接着打 hao 空格，再打 nihao 空格。
- **预期**：卡住时第一个键最多等 0.4 秒，后面的不等；字母全在框里，引擎回来以后也不再补打；之后照常打中文。卡了 2 秒以上再打字，光标旁说一次引擎没有反应，菜单里是这句话和「重试」。引擎开了不到一分钟就出错的，自己再起一次；开了一分钟以上的，整个输入法 1 秒内退出，由系统再开。
- **自测**：`stall`、`between`、`break`、`crash`、`crash-early`、`exit`。

### HK-M04 [P0] macOS：单按 Shift 切中英，光标旁说一下
- **前提**：备忘录。
- **操作**：打 nihao 空格；按一下 Shift；打 nihao 空格；再按一下 Shift；打 nihao 空格；按住 Shift 打 a，放开，再打 nihao 空格；按住 Shift 点一下鼠标，放开，再打 nihao 空格。
- **预期**：「你好」；光标旁闪一下「英」，字母直接上屏；闪一下「中」，约 1.5 秒后自己消失，又是「你好」；带字母、带点击的 Shift 不切换。
- **自测**：`shift`。

### HK-M05 [P1] macOS：打到一半点别处，留下的是字母
- **前提**：备忘录，两个窗口。
- **操作**：打 nihao，点同一个框里编码以外的地方，打 hao 空格；再打 nihao，点另一个窗口。
- **预期**：编码以字母 `nihao` 留在原来的框里，只有一份（点的是同一个框里的别处时是 `ni hao`，文本框自己收的，苹果的拼音也这样）；候选窗收起；点完接着打的是「好」，点的是另一个框时进那个框。
- **自测**：`click`、`fields`；外壳的 `testAClickOutOfTheCompositionPutsItIn`、`testAFieldLeftHasItsLettersAndTheNextBeginsAnew`；ffi-mac 的 `a_composition_the_system_ends_goes_in_without_its_spaces_and_its_word_goes_on_in_the_program`。

### HK-M06 [P0] macOS：法文、德文、Dvorak 键盘按布局打
- **前提**：系统里加上这几种键盘。
- **操作**：每种各打一句拼音、ni 逗号；按反斜杠位置的 Ctrl+Shift+\；按写着 F 的键的 Ctrl+Shift+F，打 guojia 空格，再按一次换回来；打 ni 按 ⌘C；法文键盘打 ni 后按 Shift+é。
- **预期**：字母按键上写的来，和美式一样上屏；快速输入按位置、简繁按字母；⌘C 归程序；Shift+é（2）选第二个。
- **自测**：`layouts`。

### HK-M07 [P0] macOS：终端里照常打，不学，标点半角
- **前提**：终端、iTerm2；再开着终端的「安全键盘输入」来一遍。
- **操作**：打 yishi 选几遍，打 ni 逗号；按 Ctrl+. 再打逗号，到备忘录打逗号，按 Ctrl+. 再打，回终端打；结束输入法，两边再各打一个逗号。
- **预期**：能打中文，标点先是「,」；学习文件一个字节没变。终端按过以后，两个终端都是「，」，备忘录照旧；备忘录按过以后是「,」，终端不变；重开以后还是这样。
- **自测**：`terminal`、`marks`。

### HK-M08 [P0] macOS：选过的字往前挪，重开输入法也在
- **前提**：备忘录。
- **操作**：打 yishi 选第三个，再打 yishi 选同一个，共六遍；打 yishi 空格；结束输入法再打 yishi 空格。
- **预期**：两次都是选过的那个字。
- **自测**：`learns`。

### HK-M09 [P0] macOS：别的程序开着安全输入、认不出的程序里：能打，不学
- **前提**：Safari 停在密码框，再换到别的程序；一个没有标识的程序；一个在后面占着安全输入不放的程序。
- **操作**：在备忘录和那个程序里各打 yishi 选几遍。
- **预期**：Safari 离开时就放开了，照常上屏中文；没有标识的程序里也是，不学。有程序占着不放时是字母，没有候选，也不学：系统只说最前面的程序占着，分不出是不是真的密码框。
- **自测**：`secure-behind`、`unknown`。

### HK-M10 [P1] macOS：双拼、五笔 86 和 98、仓颉
- **前提**：设置文件依次写 `{"input_methods": ["engine-shuangpin", "keyboard-us"], "ShuangpinProfile": "Ziranma"}`、`engine-wubi`（再加 `"WubiVersion": "98"`）、`engine-cangjie`。
- **操作**：nihk 空格；ggll；ggll 空格；onf 空格。
- **预期**：「你好」；86 的 ggll 直接上屏「一」；98 按空格上屏「一」；「你」。改了设置文件，切回来就生效。
- **自测**：`methods`。

### HK-M11 [P1] macOS：` 进出辅码
- **前提**：设置文件里 `"AuxCode": "Ziranma"`。
- **操作**：打 zhen，按 `` ` ``，打 jv，空格。
- **预期**：「镇」。
- **自测**：`methods`。

### HK-M12 [P1] macOS：快捷键：换输入法、中英文标点、简繁、全角半角
- **前提**：开着拼音、五笔、英文。
- **操作**：打 ni 按 Ctrl+Shift+' 打 ggll，再按两次；Ctrl+. 后打逗号；Ctrl+Shift+F 后打 guojia 空格；Shift+空格 后打 1；各再按一次。
- **预期**：ni 先以字母上屏，依次是五笔、英文、拼音，光标旁说名字；「,」和「，」；「國家」和「国家」；「１」和「1」。
- **自测**：`shortcuts`。

### HK-M13 [P1] macOS：Ctrl+Shift+U、Ctrl+Shift+\、Shift+Delete
- **前提**：备忘录。
- **操作**：Ctrl+Shift+U 打 4f60 空格；Ctrl+Shift+\ 打 s，Esc；打 ni 按 Shift+Delete，Esc，再按一次。
- **预期**：「你」；快速输入打开，Esc 什么也不上屏；忘掉候选时编码还在，没在打字时那个键归程序。
- **自测**：`shortcuts`。

### HK-M14 [P1] macOS：[ ] 不翻页，= - 翻页
- **前提**：备忘录，设置没动过。
- **操作**：打 ni] 空格；ni[ 空格；ni= 再按 1。
- **预期**：「你】」「你【」；= 换到下一页。
- **自测**：`brackets`。

### HK-M15 [P1] macOS：光标前的字帮着排候选
- **前提**：备忘录；一个取前文很慢的程序（很长的 Word 文档、网页编辑器）。
- **操作**：光标前是「他在银行取」和什么都没有时，各打 qian 空格；选中几个字再打；切到英文打 hello world 空格；在密码框、终端里再打；在慢的程序里打一句。
- **预期**：有前文时是「钱」，没有时是「前」；只读光标前 64 个字以内，一个词读一次（英文也是），密码框和终端里一次也不读；选中时按选区前面的字排。慢的程序里最多卡第一个键一下，之后一分钟内不再问，只是不按前文排。前文里的字不进学习文件。
- **自测**：`before`、`word-once`、`slow`、`unread`、`password`、`terminal`；外壳的 `testAnEmptyFieldIsToldAsOneAndOfASelectionWhatIsBeforeIt`、`testAProgramSlowToSayWhereTheCursorIsIsNotAskedForTheText`、`testAProgramSlowWithItsTextIsAskedOnceAMinute`、`testAFieldThatTellsNoneSilencesNoOther`、`testAnotherFieldEnteredWhileAProgramIsWaitedForGetsNothingOfTheKey`、`testAFieldTurnedIntoAPasswordWhileItIsWaitedForGetsItsKeyItself`、`testTheTextOfAPasswordATerminalOrAnUnknownProgramIsNotEvenAskedFor`；ffi-mac 的 `a_password_is_told_to_nobody_and_its_text_not_read`、`letters_the_program_gets_are_one_word_that_asks_for_the_text_once`。

### HK-M16 [P0] macOS：引擎开不起来：说为什么，字母照常打，菜单里能重试
- **前提**：数据文件夹换成别的用户的；data.lock 换成一个文件夹；另一个引擎占着；各来一次。
- **操作**：打 nihao；点菜单栏的输入法菜单。
- **预期**：字母一个不少；第一次打字时光标旁说原因和怎么办，最多 8 秒，只说一次；菜单里是原因和「重试」，点了输入法自己重开。
- **自测**：`crash-early`；外壳的 `testAnEngineThatEndedIsToldOfOnceAndTheMenuHasWhatStartsItAgain`；youmo-desk-socket 的 `a_shells_process_whose_engine_cannot_start_is_told_why_and_lives_on_until_it_is_replaced`。

### HK-M17 [P0] macOS：候选窗跟主题的颜色，跟系统换深浅
- **前提**：备忘录，设置文件里没写主题。
- **操作**：打 nihao 看候选窗，Esc；系统换成深色，按 a、Esc，再打 nihao；再依次用 `dopamine#light`、`neon-cyber`、`paper#light`。
- **预期**：浅色、深色、紫、近黑、米色，和手机上同一个主题的候选栏一样；第一个候选有底色，字都看得清；正在组的词不变色。
- **自测**：`looks`；外壳的 `testTheHighlightThePaperAndTheShadowAreInTheirPlaces`、`testAnEmojiHasItsColours`。

### HK-M18 [P1] macOS：竖排、字号、注音，长候选排成几行
- **前提**：备忘录。
- **操作**：设置文件里依次写竖排、字号 20、注音「拼音」，各打 nihao；都去掉，打六遍 nihaozhongguowoai。
- **预期**：竖排一个一行；字大了窗也大；读音在字上面；长句的候选排成几行，没有被截掉的。
- **自测**：`lines`。

### HK-M19 [P1] macOS：点候选上屏，点箭头、滚轮、触控板翻页
- **前提**：备忘录；鼠标和触控板。
- **操作**：打 nihao，点右箭头、左箭头；滚轮下一格、上两格；触控板两指滑一下；点第 2 个候选；再打 nihao，双击第 1 个；再打，在第 1 个上按下，拖到第 2 个上松开；再打，点候选窗外面那圈阴影下面的一行字。
- **预期**：翻过去、翻回来；第一页再往前没反应；触控板松手后不接着翻；点的那个上屏，备忘录不丢焦点；双击只上屏一次；拖开了什么也不选；点阴影就是点那行字，光标过去。
- **自测**：`mouse`；外壳的 `testAClickIsForWhatItWentDownAndCameUpOn`、`testTheMouseIsTheCardsAloneAndTheShadowsTheProgramsUnderIt`、`testTheSecondClickOfTwoIsForOneMorePageAlone`、`testANotchOfTheWheelIsAPageAndOnATrackpadAWay`、`testAClickOnACandidatePutsItInTheFieldTypedIn`；ffi-mac 的 `the_mouse_asks_for_what_is_there`。

### HK-M20 [P1] macOS：右键点候选出它的卡片，Esc 或再右键收起
- **前提**：备忘录。
- **操作**：打 nihao，右键（或 Ctrl 加左键）点「你好」；Esc；再右键点，点「为什么排在这」；再右键点一下；空格。
- **预期**：卡片在候选的位置，有「你好」、读音和能做的几件事；Esc 只收卡片，编码还在；最后上屏「你好」。
- **自测**：`card`；外壳的 `testTheOtherButtonAnywhereOnACardShutsIt`。

### HK-M21 [P0] macOS：候选窗在屏幕四角、第二块屏幕上都整个看得见，不挡正在打的那一行
- **前提**：两块屏幕，程序坞在下面、在左边、自动隐藏各来一次；一个报不出光标位置的程序。
- **操作**：在每块屏幕的四角、中间和紧挨着程序坞的地方各打 nihao；在报不出位置的程序里打 ni；打一句很长的拼音，长到框里换行。
- **预期**：窗整个在光标那块屏幕里，不在程序坞和菜单栏下面，在那一行的下面或上面，编码换了行就在它所有行的外面；报不出位置时在上一次的地方，没有上一次就在程序窗口的左下角。
- **自测**：`corners`；外壳的 `testAWordOverTwoLinesHasTheWindowBesideBoth`；ffi-mac 的 `the_window_has_the_room_the_dock_leaves_of_the_lines_screen`。

### HK-M22 [P1] macOS：旁白读候选和选中的那个
- **前提**：旁白开着，备忘录。
- **操作**：打 nihao，按 Page Down，Esc；Ctrl+Shift+\ 打 s，按 Tab；都退掉，单按 Shift。
- **预期**：念「1，你好」，翻页后念新一页的第一个，快速输入里 Tab 念新选中的，切英文念「英」；同一个不念两遍。候选窗是一个列表，每个候选有字、读音或注释，能按。
- **自测**：`spoken`；外壳的 `testAScreenReaderHasTheListAndHearsWhatIsChosen`、`testAScreenReaderKeepsWhatItAskedForWhileTheListIsTheSame`；ffi-mac 的 `a_window_says_what_is_chosen_or_else_its_line`。

### HK-M23 [P0] macOS：第一次导入文字包，一边导入一边打字
- **前提**：刚装好，还没有文字包；文字包在「下载」里，另备一个改坏的、一个只有一半的；好的那个在访达里锁上。
- **操作**：在设置首页点「导入文字包」，先选改坏的，再选只有一半的，最后选好的；导入时在备忘录里不停打字母。
- **预期**：前两个说包不完整，什么也没留下；好的能进。导入时字母一个不少直接进备忘录，程序不卡；导入完接着打 nihao 空格出「你好」，不用重开。`run/in` 是空的，`tmutil isexcluded` 说 `packs` 不备份。
- **自测**：`importing`。

### HK-M24 [P0] macOS：备份和恢复，坏的备份不动原来的
- **前提**：选过几个词，改过每页几个候选。
- **操作**：在「备份」页导出到桌面，同名的再导一次；清空学到的词，把候选数改掉；先选改坏的、只有一半的备份，再选好的恢复；最后点「撤销上次恢复」（对话框里默认选中的是「取消」）。
- **预期**：桌面上只有一个文件，是后一次的；坏的和一半的都说「备份不完整：什么都没有恢复」，词和设置都没变；好的恢复后词和候选数都回来，恢复前说是 Mac 上的备份；撤销后说「已撤销，回到恢复前」，候选数是恢复前改的那个。
- **自测**：`backup`；设置程序的 `a_file_is_passed_on_and_nothing_of_it_stays_on_the_way`、`what_was_there_is_replaced_whole_or_stays`。

### HK-M25 [P1] macOS：Mac 的备份在手机的正式版上能恢复
- **前提**：装着 0.8.0 正式版的安卓、鸿蒙手机，iPhone。
- **操作**：把 Mac 导出的备份放到手机上恢复。
- **预期**：设置和学到的词都在；Mac 才有的设置跳过，不报错。

### HK-M26 [P0] macOS：输入法没在跑，设置程序会启动它；启动不了就说原因
- **前提**：输入法装了，没有启用，也没在跑；再把它从 `/Library/Input Methods` 挪走试一次；放回去，让它的引擎开不起来（同 HK-M16）再试一次。
- **操作**：打开设置，看首页；点「导入文字包」。最后一次照页面说的，在输入法菜单里点「重试」，回到设置。
- **预期**：在跑起来以后首页照常，能导入。挪走以后马上说输入法没有装好、重新运行安装程序；数据文件夹里一个字节没变，没有多出文件。引擎开不起来时约 5 秒内说点「重试」，不是等 25 秒；引擎起来以后页面自己恢复。放回去以后，输入法菜单里可能没有它，注销再登录就回来，能打中文。
- **自测**：设置程序的 `with_no_engine_it_says_why_and_the_folder_stays_as_it_is`、`a_process_that_runs_without_an_engine_is_not_waited_for`、`an_engine_that_is_not_there_is_started_and_one_that_ended_is_started_again`；`pages`。

### HK-M27 [P0] macOS：照首页的几步启用输入法，页面自己变成「已启用」
- **前提**：装好、注销再登录过，还没启用。
- **操作**：打开设置，点「启用输入法」，系统问时点「不允许」，再照页面上的几步在系统设置里加上，看回设置。
- **预期**：打开的是「系统设置 › 键盘」；加上以后几秒内首页自己变成「已启用」，那几步收起来。在设置的输入框里能打中文，打的不学。
- **自测**：`pages`；页面的 `macOS tells how to turn it on for as long as it is off`。

### HK-M28 [P1] macOS：输入法菜单和快速输入里的「设置…」打开对的那一页
- **前提**：备忘录。
- **操作**：从输入法菜单点「设置…」；设置开着、停在别的页，再从快速输入里打开一次；把设置窗口收进程序坞，从菜单点一次，再收一次，点程序坞上的图标；关掉设置，从快速输入里打开；在设置的输入框里按 ⌘C、⌘V、⌘A。
- **预期**：第一次在首页；第二次窗口回到最前，转到快速输入那一页，不多开一个窗口。收起来的两次都弹回最前面；关掉再打开的也在快速输入那一页。⌘C、⌘V、⌘A 照常。
- **自测**：`settings-page`（只到写下是哪一页）；`pages`；设置程序的 `the_page_asked_for_is_the_first_or_told_later_but_not_lost`。

### HK-M29 [P1] macOS：基础词库导入、关闭、删除
- **前提**：`uat/fixtures` 的 `dict-words.txt`（有「氪喵糖铺」）在「下载」里，备忘录开着；另备一个几十万词以上的词库。
- **操作**：同 HK-W114，在备忘录里打字；再把 `dict-words.txt` 在访达里锁上导入一次（先删掉原来的）。
- **预期**：同 HK-W114；锁上的也能导入。导入完 `run/in` 是空的。
- **自测**：设置程序的 `a_file_is_passed_on_and_nothing_of_it_stays_on_the_way`（读文件那一步）。

### HK-M30 [P1] macOS：导入坏的词库、导入到一半被结束，原来的词库照用
- **前提**：HK-M29 的 `dict-words.txt` 已导入；坏文件同 HK-W115。
- **操作**：同 HK-W115；结束的是活动监视器里的幽默输入法。
- **预期**：同 HK-W115；输入法由系统再开，原来的词库照用。

### HK-M31 [P1] macOS：恢复手机备份后，备份里的基础词库能打
- **前提**：手机上把 `dict-words.txt` 并入了基础词库，备份的文件拷到这台 Mac。
- **操作**：同 HK-W116，在备忘录里打字。
- **预期**：同 HK-W116。

### HK-M32 [P1] macOS：↑ ↓ Tab 移动候选的高亮
- **前提**：拼音，备忘录开着；旁白关着和开着各一遍。
- **操作**：同 HK-W117。
- **预期**：同 HK-W117，第 4 步的键归备忘录；旁白开着时念新高亮的候选。

### HK-M33 [P1] macOS：`;` `'` 选第二、三个，翻页键能加一对
- **前提**：启用拼音、双拼、五笔。
- **操作**：同 HK-W118。
- **预期**：同 HK-W118。

### HK-M34 [P1] macOS：打字时加词，带上刚打的几个字
- **前提**：拼音，备忘录开着，设置关着。
- **操作**：
  1. 打两个词（不打标点），按 `Ctrl+Option+Shift+A`；在框里改成想加的词，点 **添加**，回到备忘录打它的拼音。
  2. 打一个词，点菜单栏输入法菜单里的 **加词…**；取消后回到备忘录，不打字再点一次。
  3. 打一个词加「，」，按快捷键；打一个词，用鼠标把光标点到别处，再打一个词，按快捷键；打一个词，点到别处，不打字就按快捷键。在密码框、终端里按快捷键。
  4. 设置窗口开着、停在一个输入框里，和收进程序坞时，各在备忘录打一个词按一次；设置里开着一个对话框时按一次，再关掉那个对话框。
- **预期**：1 设置窗口到最前面，停在「用户词库」，「添加词」的框里有刚打的几个字，加完马上打得出。2 从菜单打开也带着，第二次是空的。3 标点后面是空的；换了位置的只带后一个词，点完没打字的是空的；密码框里没反应，终端里打开是空的。4 都回到最前面，带着那个词；对话框关掉后出「添加词」。
- **自测**：`add-word`；设置程序的 `the_page_asked_for_is_the_first_or_told_later_but_not_lost`；youmo-desk 的 `tests::the_characters_a_word_is_asked_for_of_wait_for_the_page_alone`。

### HK-M35 [P1] macOS：分两段选出来的词，打过两次第三次直接出来
- **前提**：拼音，备忘录；一个词库里没有的 2–4 字的词（比如一个人名）。
- **操作**：同 HK-W120。
- **预期**：第三次它排第一，空格上屏。

### HK-M36 [P1] macOS：右键候选做的事能撤销，「为什么排在这」能复制
- **前提**：拼音，备忘录。
- **操作**：同 HK-W121 的 1–3，在备忘录里粘贴。
- **预期**：同 HK-W121；复制的是纯文本，剪贴板历史一类的程序里也看得到。
- **自测**：`card`（到交给剪贴板为止）。

### HK-M37 [P1] macOS：自定义短语、快速输入的导入导出
- **前提**：手机上 **自定义短语** 和 **快速输入** 各导出一个文件，拷到 Mac 上；另有一张照片改名成 `photo.txt`。
- **操作**：同 HK-W122；导出的文件存到桌面，同名的再存一次。
- **预期**：同 HK-W122；桌面上各只有一个文件，是后一次的。

### HK-M38 [P1] macOS：输入法菜单里点「不用我的输入习惯」
- **前提**：拼音；有一个自己的词打它的拼音排第一，和一条自定义短语。
- **操作**：同 HK-W123，菜单是菜单栏的输入法菜单；注销再登录后再看。
- **预期**：同 HK-W123。
- **自测**：`habits`。

### HK-M39 [P0] macOS：装安装包，照最后一页做，能打中文
- **前提**：没装过的 Mac（虚拟机的干净克隆）；`mac/tools/package.sh` 的安装包、文字包。从浏览器下载一次，用 scp 拷一次。
- **操作**：双击安装包，看每一页，输密码；先不注销，打开设置看首页；照最后一页注销再登录，打开设置，导入文字包，点「启用输入法」，系统问时先点「不允许」，退出「系统设置」，再点一次「启用输入法」，点「允许」；在备忘录里打 nihao 空格。再在 Intel 的 Mac 或 macOS 13 上双击一次（没有就不做）。
- **预期**：欢迎页写着版本，最后一页说清注销和启用，写着不注销打的字会全部丢掉；注销以前设置首页说先注销，没有「启用输入法」，这时把时钟拨快、拨慢一天再打开设置也一样，注销再登录以后才有；不允许以后还是「还没启用」，允许以后几秒内自己变成「已启用」；没签名的只在浏览器下载的那次被拦，照 `docs/macos.md` 能放行。出「你好」。`/Library/Input Methods/幽默输入法.app` 和 `/Applications/幽默输入法设置.app` 属主是 root，`/Library/Application Support/Youmo` 不在。设置首页的版本和安装包一样。不合要求的 Mac 上说为什么，什么都没装。
- **自测**：`mac/tools/try-package.py`（`package.sh --try` 每次打包都跑，在干净的虚拟机里从安装做到打出「你好」）、`mac/tools/check-package.py`（每次打包都跑）、`mac/tools/test_package.py`。

### HK-M40 [P0] macOS：开着三个程序更新，不注销，旧的自己换成新的，词都在
- **前提**：HK-M39 装好并启用；备忘录、Safari、终端都开着，选过几个词；设置窗口开着；一个版本号更高的安装包。
- **操作**：在备忘录里打 ni 不选，装新的安装包；看旧进程多久退出，再打 nihao 空格；看系统设置里的列表；在开着的设置窗口里点一页，关掉再打开。再装一次同一个包，再装一次旧版。
- **预期**：旧进程十秒内自己退出，框里留下 ni；接着在三个程序里都能打中文，选过的词还在前面；幽默输入法一直在列表里、还是启用的。旧的设置窗口请人重新打开，新的照常，版本是新的。
- **自测**：`update`；`desk-socket` 的 `a_settings_program_of_another_version_has_the_engine_leave`。

### HK-M41 [P1] macOS：更新到一半失败，原来的照用
- **前提**：装着旧版。
- **操作**：安装时强制关机；开机后打字，再装一次。用 `chflags uchg` 锁住 `/Library/Input Methods/幽默输入法.app`，装一次；解开再装。
- **预期**：关机那次，两个程序各自不是旧版就是新版，都是完整的，能打；正好一新一旧时打开设置，打字会断断续续；再装一次成功，不留 `/Library/Application Support/Youmo`。锁住那次安装程序说失败，两个程序都还是旧版；解开后能装。
- **自测**：`update`（上次剩下的一半）、`update-fails`（写不进磁盘、第二个换不成）、`install`（原来没装过）、`half-there`。

### HK-M42 [P0] macOS：从设置里卸载，留词就只留词，不留就什么都没有
- **前提**：选过几个词，加过一个词，改过设置，导入过主题。
- **操作**：设置首页点「卸载」，密码那里先取消；再点一次，不勾，输密码；看下面几处；装回来，导入文字包，打那几个词。再卸载，勾上「学到的词和短语也删除」。另从装好的克隆卸一次：刚打过一个新词就卸，写着「正在卸载」时点窗口的红点、按 Cmd+Q、从程序坞退出；再锁住 `/Applications/幽默输入法设置.app`（`chflags uchg`）卸一次。
- **预期**：取消以后什么都没变。密码框写着是幽默输入法设置在问。卸载以后两个程序都不在，`~/Library/Application Support/Youmo` 里只有 `engine` 和 `host-data`，输入法列表里没有幽默输入法，`pkgutil --pkgs` 里没有它，`~/Library` 的 `Caches`、`WebKit`、`Preferences`、`Saved Application State` 里没有它的名字。装回来以后词都在，设置是默认的；系统记着启用过，不用再加一次。勾上的那次连 `Youmo` 文件夹也没有了。正在卸载时窗口关不掉、程序退不了，做完后同上，那个新词也在。锁住的那次说出错，两个程序都还在，能打。
- **自测**：`remove`；设置程序的 `the_two_apps_go_and_nothing_beside_them`、`an_app_that_cannot_go_leaves_both_where_they_were`、`the_program_stays_until_the_removal_is_over`、`the_words_alone_stay_or_nothing_does`、`nothing_goes_while_an_engine_may_still_write`、`what_macos_keeps_of_the_programs_goes_once_they_have_ended`；`pages`。

### HK-M43 [P0] macOS：安装包装的，别的程序停在密码框时照样能打
- **前提**：HK-M39；Safari 停在一个网页的密码框里，放在后台。
- **操作**：在备忘录里从输入法菜单再选一次幽默输入法（进密码框时系统换成了 ABC，不一定换回来，苹果的拼音也这样），打 nihao 空格，连打一分钟。
- **预期**：出「你好」，输入法的进程没有被系统停掉（进程号不变）。

### HK-M50 [P0] macOS：设置首页列出文字包的两个下载渠道
- **前提**：macOS 虚拟机，输入法已启用；全新安装，没有文字包；有默认浏览器。
- **操作**：
  1. 在「文本编辑」里打 `n` 再按空格，看没有文字包时的提示；到「备忘录」里打 `n`，过 8 秒再回来打 `n`；打开设置，看首页「文字包」一行。
  2. 点 **GitHub 下载**，再点 **123 云盘下载**。
  3. 导入文字包，再看这一行，两个按钮再各点一次。
- **预期**：1 提示说在设置里下载（GitHub 或 123 云盘）、导入，按了空格也还在，停手 8 秒后收起；每个程序里只说一次；首页有 **导入文字包**（强调色），下面是 **GitHub 下载** 和 **123 云盘下载**。2 默认浏览器依次打开 https://github.com/Sraw/youmo-ime/releases 和 https://4007097880.share.123pan.cn/123pan/Vmwowh-FpFth?pwd=PUiB# ，提取码已带上；设置窗口还在原来的页。3 三个按钮还在原来的位置，都能点，只是 **导入文字包** 不再是强调色。
- **Rust**：youmo-settings 的 `downloads::tests::the_two_pages_are_the_phones_and_nothing_else_is_opened`、`…::where_no_browser_opens_the_page_is_told_the_address`；网页部分在 `desktop/settings/test/pages.test.mjs`。

### HK-M51 [P1] macOS：在设置首页导入语音包
- **前提**：能听写的包（`VOICE=real` 或 `fake` 编的），文字包已导入，没有语音包；两个语音包文件在「下载」里。
- **操作**：
  1. 打开设置，看首页「语音包」一行；点 **导入语音包**，选基础语音包。
  2. 再选一次同一个文件。
  3. 选增强语音包，先点取消，再选一次、点 **替换**。
  4. 选一个改坏了一个字节的语音包。
- **预期**：1 导入前写着未导入、文件名样子和 CC BY-NC-SA 4.0；导入后写「基础语音包」、版本和大小，不用重启就能按住说话。2 说已经导入过，没有变化。3 问要不要换成增强语音包，写着两个包的名字和大小；取消后还是基础包，替换后写「增强语音包」。4 说文件已损坏，原来的包照用。文字包一直不受影响。
- **Rust**：youmo-desk 的 `manage::tests::a_voice_pack_is_put_in_beside_the_text_pack_and_asks_before_it_takes_the_place_of_another`；网页部分在 `desktop/settings/test/pages.test.mjs`。

## Linux

在 sraw-server 的容器里跑（linux/README.md）：引擎和插件是真的，fcitx5 是真的，框是测试程序经 D-Bus 建的。先 `linux/test/compile.sh`，再
`linux/test/in-box.sh <镜像> 900 <结果> dbus-run-session -- python3 headless.py`；「容器」一行写的是 `headless.py` 里的名字。前提里的「普通框」是能显示编码、有程序名的框。

### HK-L01 [P0] Linux：打拼音，编码在框里，候选在下面，空格上屏
- **前提**：普通框。
- **操作**：按 n i h a o，看一眼，按空格。
- **预期**：编码「ni hao」在框里、光标在最后，第一个候选是「你好」；空格上屏「你好」，编码和候选都收起。
- **容器**：`a_word_is_typed`。

### HK-L02 [P1] Linux：先选前面的字，光标还在对的地方
- **前提**：普通框。
- **操作**：按 n i h a o，翻到「你」按它的数字；按一次 ←。
- **预期**：编码是「你 hao」一类，光标在最后；← 以后光标在 o 前面，没有跑到汉字中间。
- **容器**：`the_cursor_stands_where_the_engine_says`。

### HK-L03 [P0] Linux：我们不要的键归程序
- **前提**：空的普通框。
- **操作**：按 Ctrl+A、退格、1。
- **预期**：都由程序收到，框里是「1」。
- **容器**：`keys_nobody_takes_are_the_programs`。

### HK-L04 [P1] Linux：成对标点，光标回到中间
- **前提**：用户文件夹的 `host-config/conf/punctuation.conf` 里写着 `TypePairedPunctuationsTogether=True`（从备份带来的；电脑的设置页没有这一项）。
- **操作**：按 "，再打 n i 空格。
- **预期**：先是「“”」、光标在中间，再是「“你”」。
- **容器**：`the_cursor_goes_between_a_pair`。

### HK-L05 [P1] Linux：= - 翻页，数字选字
- **前提**：普通框。
- **操作**：按 s h i，按 =，按 -，按 3。
- **预期**：翻到下一页、翻回来；上屏第一页的第 3 个。
- **容器**：`a_long_word_by_every_key_of_a_page`。

### HK-L06 [P0] Linux：打到一半点别处，X11 程序里留下「nihao」
- **前提**：X11 程序（XIM 的除外）。
- **操作**：按 n i h a o，点别的窗口。
- **预期**：框里是「nihao」，不带空格，只有一份。
- **容器**：`leaving_the_field_puts_the_letters_in_once_without_spaces`。

### HK-L07 [P0] Linux：打到一半点别处，Wayland 程序自己决定留什么
- **前提**：Wayland 程序（sway、KDE）。
- **操作**：按 n i h a o，点别的窗口。
- **预期**：我们不再上屏。Chrome 留下「ni hao」，带空格；GTK 4 和 foot 什么也不留：fcitx5 自带的拼音也一样。
- **容器**：`a_program_that_commits_by_itself_gets_nothing_from_us`。

### HK-L08 [P1] Linux：不能在框里显示编码的程序
- **前提**：xterm 等 XIM 程序。
- **操作**：按 n i h a o，点别的窗口。
- **预期**：打字时编码在候选窗上面一行；点走后框里是「nihao」。
- **容器**：`a_program_that_shows_no_composition_gets_the_letters_from_us`。

### HK-L09 [P0] Linux：左 Shift 由 fcitx5 切到键盘，打到一半的字母留下
- **前提**：fcitx5 默认设置。
- **操作**：按 n i h a o，按一下左 Shift，按 a b c，再按一下左 Shift，按 n i 空格。
- **预期**：框里是「nihaoabc你」。
- **容器**：`left_shift_turns_to_the_keyboard_and_back_with_the_letters_in`。

### HK-L10 [P0] Linux：Ctrl+空格 同左 Shift
- **前提**：fcitx5 默认设置。
- **操作**：按 n i h a o，按 Ctrl+空格。
- **预期**：切到键盘，框里是「nihao」。
- **容器**：`control_and_space_turns_to_the_keyboard_with_the_letters_in`。

### HK-L11 [P1] Linux：程序自己清掉编码
- **前提**：普通框。
- **操作**：打到一半时程序清掉（比如发出消息），再打 n i 空格。
- **预期**：清掉的不再出现，只有「你」。
- **容器**：`the_programs_own_end_of_a_composition_drops_it`。

### HK-L12 [P1] Linux：两个框各打各的
- **前提**：两个窗口。
- **操作**：在一个里按 n i，点另一个打 z h o n g w e n 空格。
- **预期**：一个是「ni」，一个是「中文」。
- **容器**：`fields_do_not_mix`。

### HK-L13 [P0] Linux：fcitx5 管着左 Shift 时，右 Shift 不切
- **前提**：fcitx5 默认设置。
- **操作**：按一下右 Shift，按 n i 空格；再来一遍。
- **预期**：一直是中文。
- **容器**：`right_shift_changes_nothing_where_fcitx5_has_the_left` 和 `fcitx5s_shift_leaves_none_of_the_shifts_to_the_engine`。

### HK-L14 [P1] Linux：按住 Shift 打大写，不切
- **前提**：fcitx5 默认设置。
- **操作**：按住左 Shift 按 A，放开；右 Shift 同样。
- **预期**：还是中文。
- **容器**：`a_shift_held_over_a_letter_turns_nothing`。

### HK-L15 [P1] Linux：fcitx5 不管 Shift 时，左右都由幽默切
- **前提**：fcitx5 的「临时切换输入法」清空。
- **操作**：按 n i，按一下左 Shift，按 a b 空格，按一下右 Shift，按 h a o 空格。
- **预期**：「niab 好」。
- **容器**：`without_fcitx5s_shift_either_turns_the_engine_to_english_and_back`。

### HK-L16 [P2] Linux：Shift 按住一秒再放，不切
- **前提**：同 HK-L15。
- **操作**：按住左 Shift 一秒放开，按 n i 空格；再按一下左 Shift，按 n i 空格。
- **预期**：「你ni 」：只有按一下的那次切了。
- **容器**：`a_shift_held_long_turns_nothing`。

### HK-L17 [P1] Linux：各种修饰键的先后，和没有 fcitx5 时一样
- **前提**：fcitx5 的快捷键全清空。
- **操作**：照 `parity/keys/hardware-keys-in.txt` 按一遍；同一份直接给引擎一遍。
- **预期**：每一步收不收、上屏什么、编码、候选都相同。
- **容器**：`the_keys_of_the_shared_script_do_what_they_do_with_no_fcitx5_between`。

### HK-L18 [P1] Linux：电脑版的快捷键
- **前提**：fcitx5 不管 Shift；开着拼音、五笔。
- **操作**：Ctrl+Shift+F 打 guojia；Ctrl+. 按逗号，两次；Shift+空格 打 1，两次；Ctrl+Shift+U 打 4f60；打 ni 按 Ctrl+Shift+'，打 ggll。
- **预期**：「國家」、「,」「，」、「１」「1」、「你」；最后「ni」上屏，光标旁写「五笔」，出「一」。
- **容器**：`the_computers_shortcuts`。

### HK-L19 [P1] Linux：Shift+Delete 忘掉高亮的候选
- **前提**：普通框。
- **操作**：打 ni 选第三个字，三次，它排到第一；再打 ni，按 Shift+Delete，按 Esc，再打 ni。
- **预期**：写「已忘掉「…」学到的」，说的是它；编码还在，框里的字没动；再打时候选和最初一样。
- **容器**：`what_was_learned_of_a_candidate_is_forgotten_by_shift_and_delete`。

### HK-L20 [P0] Linux：每个输入法都能打，改了设置下一个字就是新的
- **前提**：设置文件依次写全拼、双拼（自然码、小鹤）、五笔 86 和 98、五笔拼音、仓颉、自然码、二笔、英文、带辅码的拼音。
- **操作**：各打一个字或词。
- **预期**：都出对的字；不用重启 fcitx5。
- **容器**：`every_input_method_types`。

### HK-L21 [P0] Linux：密码框里打的是字母，不给引擎
- **前提**：fcitx5 默认设置。
- **操作**：打到一半框变成密码框，按 n i h a o。
- **预期**：框里是「nihao」，前面打到一半的丢掉；引擎一个键也收不到。
- **容器**：`a_password_never_reaches_the_engine`。

### HK-L22 [P1] Linux：打开了「密码框里允许输入法」也不组字、不学
- **前提**：fcitx5 5.1 起；打开这一项。
- **操作**：在密码框里打 nihao 空格、shishi3。
- **预期**：框里就是这些字母，没有候选；用户文件夹里一个字节没变。
- **容器**：`a_password_the_user_lets_us_have_is_said_to_be_one` 和 `nothing_is_kept_of_a_password`。

### HK-L23 [P0] Linux：选过的词排到前面，引擎被结束也不丢
- **前提**：普通框。
- **操作**：打 shishi，选第三个以后的一个词，两次；结束 `youmo-engine`；再打 shishi。
- **预期**：它排第一。
- **容器**：`a_word_picked_in_an_ordinary_field_is_kept_over_an_engine_that_dies`。

### HK-L24 [P0] Linux：无痕、终端、认不出的程序里不学
- **前提**：四种框：标了无痕的、标了终端的、只认得出名字是终端的、没有程序名的。
- **操作**：各选两次第三个词。
- **预期**：照常上屏；用户文件夹里一个字节没变。
- **容器**：`nothing_is_kept_of_what_is_typed_where_it_is_not_to_be`。

### HK-L25 [P1] Linux：打到一半框变成无痕的
- **前提**：普通框。
- **操作**：按 n i，框变成无痕的。
- **预期**：「ni」留在框里，之后打的不学。
- **容器**：`a_field_that_turns_private_is_told_again_and_keeps_its_letters`。

### HK-L26 [P1] Linux：终端里标点是半角
- **前提**：Konsole；另一个普通框。
- **操作**：各打 n i 空格 逗号。
- **预期**：终端里「你,」，普通框「你，」。
- **容器**：`a_terminal_has_the_marks_of_a_shell`。

### HK-L27 [P1] Linux：fcitx5 自带的标点、简繁、全角不改我们的字
- **前提**：fcitx5-chinese-addons 装着，自带拼音用过一次。
- **操作**：打 guojia 空格 逗号；按 Ctrl+Shift+F、Ctrl+.，再打一遍；按 Shift+空格，按 1。
- **预期**：「国家，國家,１」，没有转换两遍。
- **容器**：`fcitx5s_own_punctuation_and_characters_change_nothing_of_ours`。

### HK-L28 [P0] Linux：引擎被结束，一个字母不少，三秒内又能打中文
- **前提**：普通框。
- **操作**：按 n i h a，结束 `youmo-engine`，按 o 空格，再打 nihao 空格。
- **预期**：「nihao 」一份，三秒内打出「你好」。
- **容器**：`an_engine_that_dies_loses_and_doubles_no_letter_and_is_back_in_three_seconds`。

### HK-L29 [P0] Linux：引擎卡住，只等一下，之后不补打
- **前提**：普通框。
- **操作**：按 n i h a，让引擎停 5 秒（`kill -STOP`），接着打，再让它继续。
- **预期**：只有一个键等 0.4 秒，字母都直接进框；引擎继续以后框里不多出字，又能打中文。
- **容器**：`an_engine_that_hangs_costs_one_wait_and_types_nothing_after`。

### HK-L30 [P0] Linux：引擎起不来，试三次就停，告诉用户
- **前提**：数据目录的位置放一个文件。
- **操作**：打几个词；再自己在终端里起一次 `youmo-engine`。
- **预期**：引擎最多被起三次；光标旁写「打不了中文：幽默输入法的数据文件夹建不了或打不开，请查查磁盘和权限，再注销登录」，从第一次打字起 8 秒，每个程序只说一次；字母照常进框。终端里写着原因，没有用户的路径。
- **容器**：`an_engine_that_cannot_run_is_tried_three_times_and_the_user_is_told_why`。

### HK-L31 [P1] Linux：一个键很快
- **前提**：普通框。
- **操作**：连着打三百遍 nihao 空格。
- **预期**：插件等引擎：中位数 0.5 毫秒以内，百分之一的键不超过 5 毫秒。
- **容器**：`a_trip_to_the_engine_is_short`。

### HK-L32 [P0] Linux：真的程序里打字，学不学分得清
- **前提**：Arch 镜像里没有屏幕的 sway：GTK 4、foot、Chromium 的普通窗口、无痕窗口、密码框、网址框。
- **操作**：各打 n i 空格、n i h a o，打到一半点别的窗口；看截图。
- **预期**：编码在框里，候选窗在光标下面；普通窗口和网址框打的学，foot、无痕窗口和密码框的不学；密码框一个键也不给引擎。
- **容器**：`sway.py`，看它写的和截图。

### HK-L33 [P1] Linux：只有幽默一个输入法时，左 Shift 由幽默切中英文
- **前提**：fcitx5 默认设置，它的输入法列表里只有幽默。
- **操作**：按 n i 空格，按一下左 Shift，按 a b 空格，再按一下左 Shift，按 h a o 空格。
- **预期**：「你ab 好」。
- **容器**：`the_only_input_method_there_has_the_left_shift_itself`。

### HK-L34 [P0] Linux：引擎能起来却一再退出，起三次就停，告诉用户
- **前提**：普通框。
- **操作**：每打出一个字，下一个词打到一半就结束 `youmo-engine`，一直这样打。
- **预期**：引擎一共起三次（好好用过一分钟的不算）；光标旁写「打不了中文：幽默输入法的引擎一再退出，请注销再登录」。
- **容器**：`an_engine_that_ends_again_and_again_is_not_started_for_ever`；一分钟那一半是 youmo-door 的 `an_engine_is_one_that_stays_once_it_answered_for_a_minute`。

### HK-L35 [P1] Linux：引擎和插件的版本对不上
- **前提**：开着的引擎说的是另一版协议，而且不退出。
- **操作**：打几个词。
- **预期**：五秒后光标旁写「打不了中文：幽默输入法更新过，请注销再登录」；字母照常进框。
- **容器**：`an_engine_of_another_protocol_is_said`。

### HK-L36 [P1] Linux：接着光标前面的字排候选
- **前提**：能告诉输入法光标前文字的普通框。
- **操作**：空框里打 qian、lei、qiu 各一次；光标前依次是「他在银行取」「她眼睛里都是」「他很会打」时再各打一次。
- **预期**：先是「前」「类」「求」，后是「钱」「泪」「球」。
- **容器**：`the_text_before_the_cursor_ranks_the_next_word`。

### HK-L37 [P0] Linux：光标前的字只在该看的框里看，最多 64 个
- **前提**：光标前有 65 个字的普通框；密码、无痕、终端、认不出的程序的框。
- **操作**：各打 n i 空格。
- **预期**：普通框里一个词开头时告诉引擎一次，只有最后 64 个；其余的框一次也不告诉。
- **容器**：`the_text_before_the_cursor_is_told_as_a_word_is_begun_and_of_no_field_not_to_be_read`。

### HK-L38 [P0] Linux：候选窗的主题点了才换，再点换回原来的
- **前提**：fcitx5 的候选窗用着自己的主题和字体（默认主题、Noto Sans 11）。
- **操作**：在幽默里换主题、改候选字号；然后让候选窗用幽默的主题；再换一次主题和字号；最后换回去。再让候选窗用一次幽默的主题，退出 fcitx5，改候选字号，重开 fcitx5；在 fcitx5 的设置里另选一个主题，再换回去。
- **预期**：没点之前 fcitx5 的设置一个字不变，主题文件夹也没有；点了以后候选窗换成幽默的颜色和字号，字体还是 Noto Sans，之后换主题、字号跟着变；换回去以后设置和原来一样，幽默的主题文件夹没了。重开 fcitx5 后十来秒内字号跟上；自己选的那个主题留着，深色主题和字体是原来的。
- **容器**：`fcitx5s_theme_changes_where_it_is_asked_for_and_changes_back`、`fcitx5s_theme_follows_a_look_it_missed_and_one_the_user_chose_there_stays`；打开管理程序的「让候选窗用幽默的主题」是同一个请求。

### HK-L39 [P1] Linux：候选窗的颜色和手机的候选栏一致
- **前提**：Arch 镜像里没有屏幕的 sway，候选窗用幽默的主题；缩放 100%、200%。
- **操作**：依次用简蓝、橙风、清心、护眼·纸色的浅色和深色，各打 nihao；看截图。
- **预期**：底色、首选、其余候选、序号、注释的颜色是主题文件里手机候选栏的那几个，窗口圆角、有影子。
- **容器**：`look.py`、`look.py 2`。

### HK-L40 [P1] Linux：候选横排竖排，注音写在候选后面
- **前提**：普通框。
- **操作**：候选窗方向选竖排、打开候选注音，打 nihao；再选横排、关掉注音，打 nihao。
- **预期**：先是竖排，第一个候选「你好 nǐ hǎo」；后是横排，第一个候选「你好」。fcitx5 5.1.9 起注音是颜色浅一些的注释，以前的接在候选后面。
- **容器**：`the_list_stands_or_lies_and_a_reading_is_beside_its_candidate`。

### HK-L41 [P1] Linux：在候选上按右键，固定首位
- **前提**：fcitx5 5.1.24 或更新（Arch、Fedora 44），普通框，竖排。
- **操作**：打 nihao，在第二个候选上按右键，点「固定首位」；再打 nihao 空格。
- **预期**：弹出屏蔽、固定首位、往后排、为什么排在这；点了以后空格上屏的是原来第二个候选。更旧的 fcitx5 没有这个菜单，学来的词用 Shift+Delete 忘掉。
- **容器**：`look.py` 最后一段；`a_candidates_menu_is_looked_at_and_shut_and_a_line_of_it_opens_it_again`。

### HK-L42 [P1] Linux：托盘里 fcitx5 图标的菜单和「中」「英」
- **前提**：普通框，任务栏能显示托盘图标；幽默里开着拼音和五笔；fcitx5 的「临时切换输入法」里没有左 Shift（有的话 Shift 换到 fcitx5 的键盘，不归幽默）。
- **操作**：点开图标的菜单，点「繁體」，打 guojia 空格，再点一次；用 Shift 切到英文再切回来；按 Shift+空格；点「五笔」；换到别的输入法。
- **预期**：菜单里有拼音、五笔、全角、繁體、中文标点、设置…，在用的打着勾；点「繁體」后打出「國家」；切到英文图标变成「英」，切回变「中」；全角打上勾；五笔打上勾；别的输入法的菜单里没有这几行。
- **容器**：`the_menu_under_the_icon_is_the_engines`。

### HK-L43 [P1] Linux：↑ ↓ Tab 移动候选的高亮，翻页键能加一对
- **前提**：普通框，拼音。
- **操作**：打 shi，按 ↓、Tab、↑、Shift+Tab，停在第三个按空格；打 shi 按 ]；设置 → 快捷键把 **翻页键** 换成「- = [ ]」，打 shi 按 ]、[；没在打字时按 ↑ ↓ Tab。
- **预期**：高亮跟着走，空格上屏的是高亮那个；默认 ] 是「】」，换了以后翻页；没在打字时这几个键归程序。
- **容器**：`the_highlight_goes_by_the_arrows_and_tab_and_pages_by_a_pair_of_their_own`。

### HK-L44 [P1] Linux：打字时加词，带上刚打的几个字
- **前提**：普通框，拼音；设置窗口关着。
- **操作**：打 ni 空格 shi 空格，按 Ctrl+Alt+Shift+A；打一个词，在别处点一下，再打一个词，按快捷键；打一个词，点托盘菜单的「加词…」。
- **预期**：打开设置的加词页，框里是刚打的字；点过别处的只有点了以后打的。终端和用 XIM 的老程序不告诉我们点过，两边的字会连在一起，自己删掉多的。
- **容器**：`a_word_is_added_from_what_was_just_typed_and_not_over_a_click`、`the_trays_menu_adds_a_word_and_leaves_the_users_habits_out`。

### HK-L45 [P1] Linux：托盘菜单里点「不用我的输入习惯」
- **前提**：普通框；有一条自定义短语 dyz。
- **操作**：点一次，打 dyz；看菜单；再点一次，再打。
- **预期**：点了以后短语不出来，菜单这一项打着勾；再点一次短语回来。
- **容器**：`the_trays_menu_adds_a_word_and_leaves_the_users_habits_out`。

### HK-L46 [P1] Linux：右键候选做的事能撤销，「为什么排在这」能复制
- **前提**：fcitx5 5.1.24 或更新，竖排，普通框。
- **操作**：打 nihao，右键第一个候选点「屏蔽」再点「确定屏蔽」；再右键一个候选，点「撤销」。右键候选点「为什么排在这」，再点「复制给开发者」，在别的框里粘贴。
- **预期**：屏蔽后它不见了，菜单最下面有「撤销　已屏蔽…」，点了它回来；粘贴出来是那份说明。没有图形会话的引擎没有「复制给开发者」这一行；显示服务器卡住时说没复制成，正在打的字母还在。
- **容器**：`look.py` 最后一段；`what_is_taken_back_is_told_in_the_menus_line`；`a_display_that_hangs_makes_no_copy_wait_longer_than_a_key_does`；`kde.py`、`gnome.py` 的 `pasted` 一行。

### HK-L47 [P1] Linux：基础词库导入，自定义短语、快速输入的导入导出
- **前提**：拼音；`uat/fixtures` 的 `dict-words.txt`，手机导出的短语和快速输入文件。
- **操作**：在设置里依次导入，打 kemiaotangpu 和短语的编码；再各自导出。
- **预期**：词和短语打得出来；导出的文件手机能导入。
- **容器**：`dictionaries_phrases_and_quick_input_come_from_files`。

### HK-L48 [P0] Linux：安卓、Windows、macOS 的备份恢复了再导出，一行不差
- **前提**：三个系统各一份备份，其中电脑的打开过「联想下一个词」「单词提示」、改过候选窗字号。
- **操作**：设置 → 备份与恢复，依次恢复、再导出，用 `youmo-backup dump` 比。
- **预期**：除了电脑自己的项和手机的剪贴板收藏，每一行都一样。
- **容器**：`a_phones_backup_comes_in_and_goes_out_line_for_line`；`a_backup_of_windows_comes_in_and_goes_out_line_for_line`、`what_a_user_of_windows_turned_on_stays_on`，macOS 的同名。

### HK-L49 [P0] Linux：坏的文字包装不进，好的装上就能打
- **前提**：没有文字包。
- **操作**：在首页选一个改坏的、一个截断的、一张照片、一个管道文件（mkfifo），再选好的。
- **预期**：前四个都说为什么不行，什么都没变；好的装上后 nihao 空格出「你好」。
- **容器**：`a_bad_pack_is_refused_and_a_good_one_types`、`a_pipe_is_no_file`。

### HK-L50 [P0] Linux：首页说清楚为什么打不了字
- **前提**：一台没装 fcitx5 的、一台只有 Flatpak 版的、一台 KDE（Wayland）没选虚拟键盘的、一台装好的。
- **操作**：各打开设置看首页。
- **预期**：没装：说没装，给这个发行版的安装命令；Flatpak：说装不进去，给换掉的命令；X11 上缺 GTK、Qt 模块：说这些程序里可能打不了，给安装命令，仍算已启用；KDE：说去「系统设置 › 键盘 › 虚拟键盘」选 Fcitx 5，按钮能打开那一页；fcitx5 5.1.7 以前配 Plasma 6.7 说 Shift、Ctrl 可能失灵；装好的只说已启用；fcitx5 卡住不答：说没有回答，不叫人重启。
- **容器**：`each_thing_that_is_wrong_is_said_by_itself`、`kde_that_has_not_chosen_fcitx5_is_told_of_and_nothing_once_it_has`、`versions_that_do_not_go_together_are_told_of`、`nothing_is_said_where_all_is_well`。

### HK-L51 [P1] Linux：在设置里启用，把 Shift 交给幽默
- **前提**：装好 fcitx5 和 youmo-ime-fcitx5，当前输入法里没有幽默。
- **操作**：首页点 **启用**；按住 Ctrl 连按空格，换到幽默后打字（只有幽默一个时按一次就是）；快捷键页打开「单按 Shift 由幽默管」，按左 Shift；再关掉。
- **预期**：幽默加在原来那些后面，原来的不动；打开后左 Shift 切中英文、输入法不变，关掉后又由 fcitx5 切到键盘，原来左右都归它的，两个都还回去；原来只有 Shift 能开关 fcitx5 的，打开时换上的 Ctrl+空格 关掉后又没有了；Shift 设成 fcitx5 的「切换启用/禁用」时，这一项显示关着。没装 fcitx5-configtool 时点「fcitx5 设置」，说没有装。
- **容器**：`it_is_switched_on_behind_what_the_user_has`、`a_shift_is_given_over_and_back`、`each_shift_comes_back_to_where_it_was`、`a_shift_that_turns_fcitx5_on_is_not_ours`、`its_own_settings_are_said_not_to_be_installed_where_they_are_not`。

### HK-L52 [P1] Linux：设置窗口只有一个，每页都能看
- **前提**：桌面会话。
- **操作**：开着设置，再从托盘点「加词…」；逐页看；深色和浅色各一次；快速输入页导入、导出一个文件；没有显示器时从终端开一次。
- **预期**：原来那个窗口到前面，换到加词页；没有文字被截断或看不见；桌面换深浅色，窗口跟着换；文件对话框打得开、存得下；没有显示器时说一句中文，退出码 1。
- **容器**：`pages.py`（X11，浅色，每页一张图；没有显示器）；`window.py`（sway：到前面、文件对话框、深浅色）。

### HK-L53 [P1] Linux：从 fcitx5 的设置进到幽默的设置
- **前提**：装好 fcitx5-configtool（KDE 用系统设置的「输入法」页）。
- **操作**：在 fcitx5 的设置里点「幽默输入法」旁边的「配置」，点「幽默输入法设置」。
- **预期**：打开幽默的设置窗口；已经开着就换到前面。
- **容器**：`fcitx5s_own_settings_lead_to_ours`。

### HK-L54 [P0] Linux：在设置窗口里打的字不学
- **前提**：KDE、GNOME（Wayland）、sway 各一次；GNOME 上装和不装 fcitx5 的 GTK 3 模块各一次。
- **操作**：在首页「试打」里打 shishi，选第三个词，两遍；在文件对话框里也打几个字；对话框开着时到别的程序里打 shishi，关掉设置后马上再打一次。
- **预期**：在设置和对话框里打的，那个词没有提前，学习记录的文件不变；在别的程序里打的照常学。
- **容器**：`what_is_typed_in_the_settings_window_is_not_learned_whatever_the_program_is_called`；`window.py`；`gnome.py settings`。

### HK-L55 [P1] Linux：设置开着时引擎退出、更新
- **前提**：从托盘打开的设置窗口，正在加词的框里打字。
- **操作**：杀掉引擎，接着在设置里点保存；再在读一个文件时杀；再换成新版本的包。
- **预期**：窗口还在，打的字还在；保存成功（引擎自己又起来）；读文件时说引擎重新启动了、再试一次；换了版本后说刚更新过、再打开一次。引擎起不来时说原因，不会每隔几秒再起一次。
- **容器**：`an_engine_killed_while_the_settings_are_open_is_started_for_the_next_question`、`an_engine_killed_over_a_question_is_told_of_and_the_next_is_answered`、`a_settings_program_that_was_replaced_says_so_and_starts_no_engine`、`a_data_folder_that_cannot_be_is_why_no_engine_starts`；从托盘打开的窗口留得住，要有 systemd 的用户会话才看得到。

### HK-L56 [P0] Linux：两个包装上、升级、卸载、再装
- **前提**：每个系统（Debian 12、13，Ubuntu 24.04、26.04，deepin 25，Fedora，Arch）一次，有 fcitx5；Debian、Fedora、Arch 再各一次，新装的系统，没有 fcitx5，照 `docs/linux.md` 的命令联网装。
- **操作**：装 `youmo-ime` 和 `youmo-ime-fcitx5`，打开设置窗口导入文字包，打几个字、选几次第三个词；fcitx5 开着时换成新一版的两个包，接着打；换成引擎和输入法说话方式变了的一版，接着打，再只重启 fcitx5；卸载两个包；再装上。
- **预期**：缺 WebKitGTK 时装不上，包里写明要它和 GTK 3；不缺库；设置窗口打得开，导入后 nihao 空格出「你好」；照说明装的，首页不说缺模块；应用菜单里有「幽默输入法设置」；换新版后半分钟内引擎换成新的，打字照常，选过的词还在前面；说话方式变了的那版，提示「更新过」，重启 fcitx5 后 10 秒内能打中文；旧引擎不替新的设置程序做事；卸载后系统里没有留下文件和文件夹，引擎退出，学到的词还在；再装上接着用。单装 `youmo-ime` 不会带进 fcitx5。
- **容器**：`packages.py` 全部，每个系统各一遍（`linux/packaging/packages.sh check`）；照说明装的三个系统（`packages.sh told`）。

### HK-L57 [P1] Linux：没有文字包时说一次，写着去哪里下载
- **前提**：没有文字包；两个程序。
- **操作**：在一个程序里打 n i 空格，停手看 8 秒，再打；点它的另一个框再打；换另一个程序打。
- **预期**：字母照常进框；光标旁写「还没有文字包：点 fcitx5（或 IBus）的图标 › 设置…，在那里下载（GitHub 或 123 云盘）、导入」，打空格不收起，停手 8 秒自己收起；同一个程序里不再说，另一个程序里再说一次（GNOME 的 Wayland 上分不清是哪个程序，每次点进一个框说一次）。
- **容器**：`without_the_text_pack_why_is_said_once_in_each_program`。

### HK-L58 [P1] Linux：刚登录时引擎起不来，能起来以后照常打字
- **前提**：数据目录的位置放一个文件；引擎没开；点进一个框，不打字。
- **操作**：等 13 秒，看 fcitx5 图标的菜单；把那个文件换回原来的文件夹，打 nihao 空格。
- **预期**：菜单里没有点了没反应的旧几行；换回以后不用重新登录，3 秒内就能打出「你好」，菜单里的几行也回来。
- **容器**：`an_engine_that_cannot_start_yet_is_there_once_it_can_and_the_menu_has_no_lines_till_then`。

### HK-L59 [P2] Linux：X11 上只有 fcitx5 有那几个变量时，首页不说没设
- **前提**：X11；变量只写在 `~/.xprofile` 里。
- **操作**：从托盘菜单打开设置，看首页。
- **预期**：没有「这次登录没有设……环境变量」。两边都没有时才说。
- **容器**：settings.py 的 `the_variables_are_missed_where_neither_the_program_nor_fcitx5_has_them`。

### HK-L60 [P0] Linux：设置首页列出文字包的两个下载渠道
- **前提**：输入法已启用；全新安装，没有文字包；有默认浏览器。
- **操作**：
  1. 在文本编辑器里打 `n`，看没有文字包时的提示；打开设置，看首页「文字包」一行。
  2. 点 **GitHub 下载**，再点 **123 云盘下载**。
  3. 导入文字包，再看这一行，两个按钮再各点一次。
  4. 把默认浏览器卸掉（或在没有 `xdg-open` 和 portal 的系统上），再点一次 **123 云盘下载**，把窗口里的网址选中复制。
- **预期**：1 提示说在设置里下载（GitHub 或 123 云盘）、导入；首页有 **导入文字包**（强调色），下面是 **GitHub 下载** 和 **123 云盘下载**。2 默认浏览器依次打开 https://github.com/Sraw/youmo-ime/releases 和 https://4007097880.share.123pan.cn/123pan/Vmwowh-FpFth?pwd=PUiB# ，提取码已带上；设置窗口还在原来的页。3 三个按钮还在原来的位置，都能点，只是 **导入文字包** 不再是强调色。4 弹出窗口写着「浏览器没有打开」和完整网址，能选中复制，点 **知道了** 或按 `Esc` 关掉。
  4. 把能打开 https 的程序都卸掉，再点一次 **123 云盘下载**，把窗口里的网址选中复制。
- **预期**：1 提示说在设置里下载（GitHub 或 123 云盘）、导入；首页有 **导入文字包**（强调色），下面是 **GitHub 下载** 和 **123 云盘下载**。2 默认浏览器依次打开 https://github.com/Sraw/youmo-ime/releases 和 https://4007097880.share.123pan.cn/123pan/Vmwowh-FpFth?pwd=PUiB# ，提取码已带上；设置窗口还在原来的页。3 三个按钮还在原来的位置，都能点，只是 **导入文字包** 不再是强调色。4 弹出窗口写着「浏览器没有打开」和完整网址，能选中复制，点 **知道了** 才关。
- **Rust**：youmo-settings 的 `downloads::tests::the_two_pages_are_the_phones_and_nothing_else_is_opened`、`…::where_no_browser_opens_the_page_is_told_the_address`；网页部分在 `desktop/settings/test/pages.test.mjs`。
