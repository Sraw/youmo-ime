# 22 终端

区域代号 `TM`。Termux、ConnectBot 这类终端不报输入框类型，只收按键和文字（docs/faq.md 的「在终端里」）。
设备上的用例用 Termux 官方 GitHub 版（0.118.3）：在 Termux 里跑下面这段把收到的字节原样存进 `~/cap`，
再用 `adb shell run-as com.termux od -c files/home/cap` 看（Termux 的 debug 版可以 run-as）：

```sh
stty raw -echo; timeout --foreground 300 cat > ~/cap; stty sane
```

前提里的「Termux」指：B0，装了 Termux 并开过一次（装好基础包），点终端让键盘弹出，跑了上面这段。

### TM-01 [P1] 括号不成对
- **前提**：B0，在 **按键 → 按键字符和快捷键** 里把 w 的下滑设成「《」；Termux（JVM 上是不报类型、带 IME_FLAG_NO_FULLSCREEN 的框，同 Termux）。
- **操作**：下滑 w；在符号面板「英文」页点「(」。
- **预期**：收到的只有「《」「(」，没有配对的「》」「)」（终端里光标挪不进一对括号中间，后半个会留在光标后面）。
- **JVM**：`TerminalUatTest.anOpeningBracketGoesInAlone`；设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/marksAreHalfWidthAndABracketGoesInAlone`。

### TM-02 [P1] 撤销、重做不发 Ctrl+Z，复制、剪切、全选不假装做了
- **前提**：Termux。
- **操作**：点工具栏的 **撤销**、**重做**；下滑 z；下滑 c、x、a。
- **预期**：终端什么都没收到（Ctrl+Z 会把正在跑的程序挂起）；撤销、重做说「这个输入框不能撤销」，下滑 c、x、a 说「这个输入框不能选中文字」，不说「已复制」。
- **JVM**：`TerminalUatTest.undoAndRedoSendNoCtrlZ`、`TerminalUatTest.aCopySwipeSaysNothingCanBeSelected`；设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/copyCutAndSelectAllSayNothingCanBeSelected`（没有撤销、重做）。

### TM-03 [P1] 粘贴把剪贴板的字打进去
- **前提**：Termux，剪贴板里是 ``ls -la | grep "a b" && echo ~/x`y` ``。
- **操作**：打开编辑面板点 **粘贴**；下滑 v；打开剪贴板面板点这一条。
- **预期**：每次都原样收到这一串（引号、反引号、`|`、`&`、`~` 都不变）。
- **JVM**：`TerminalUatTest.pasteTypesTheClipIn`；设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/aPasteGoesInAsItIsButNotSeveralLines`。

### TM-04 [P1] 终端里什么都不学
- **前提**：Termux。
- **操作**：用拼音打几个没学过的词组并选上屏；回测试页「普通文本」框打同样的拼音。
- **预期**：终端里选过的不排前面，和没在终端里打过一样（同密码框、无痕，见 PR-07、PR-108）。
- **JVM**：`TerminalUatTest.aTerminalIsKeptFromLearning`、`CapabilityFlagsTest.aTerminalIsOneAndLearnsNothing`（Termux 的 TYPE_NULL、ConnectBot 的「没有类别、只有显示密码变体」都算终端、都不学）。JVM 只查到终端带上了「不学」的标志；不学本身是密码框那道门（PR-07、PR-108），排序不变要在设备上手工照做。
- **鸿蒙**：harness `DailyHarness/aTableWordTypedApartInAPasswordIsNotLearned`、youmo-typist `a_terminals_marks_are_half_width_by_a_toggle_of_their_own_and_nothing_is_learned`。

### TM-05 [P1] 中文标点默认半角，切换只管终端
- **前提**：Termux。
- **操作**：用拼音点 n i h a o 空格，点「，」「。」；点工具栏 ⋯ 的 **中英文标点**，再点「，」；回测试页「普通文本」框点「，」；回 Termux 点「，」。重新启动输入法（或手机），在两边各点「，」。
- **预期**：先收到「你好,.」（半角）；切过以后终端里是「，」；测试页里一直是「，」（设置没被改）；回终端还是「，」。重新启动后两边都还是「，」（0.8.1 起）。
- **JVM**：`cargo test` 的 `a_terminal_types_half_width_marks_until_turned_its_toggle_its_own_and_kept`、`a_terminals_marks_are_read_from_the_marks_file`、`the_last_to_turn_a_toggle_wins_and_the_other_toggle_stays`、app `KotlinHostTest.aTerminalsMarksAndEveryOtherFieldsAreEachAsLastTurnedAfterARestart`、`CapabilityFlagsTest.aTerminalIsOneAndLearnsNothing`；设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/marksAreHalfWidthAndABracketGoesInAlone`、youmo-typist `a_terminals_marks_are_half_width_by_a_toggle_of_their_own_and_nothing_is_learned`。

### TM-06 [P1] 各输入法在终端里打出的字节
- **前提**：Termux，另外加了双拼、五笔、笔画。
- **操作**：拼音 n i h a o 空格；双拼、五笔、笔画各打一个词；手写写一个「十」；英文打 l s 空格；符号面板「英文」页点 `` ` ~ | - \ ' " = _ > < ``；点回车、退格、空格。
- **预期**：收到的是这些字的 UTF-8、符号原样；回车是 `\r`，退格是 0x7f，空格是空格；拼音、码表的编码一直在键盘上方的小条里，终端里一个字母都没有。没有「没写进去」的提示。
- 设备上手工照做（2026-12-18 模拟器 API 36、Termux 0.118.3 实测）。
- **鸿蒙**：harness `TerminalHarness/chineseGoesInWholeAndItsLettersNeverAlsoAsTheScreenTurns`。

### TM-07 [P1] 方向键、行首行尾、空格滑动
- **前提**：Termux。
- **操作**：编辑面板点 ← ↑ → ↓、|<、>|；按住空格向左滑、再向右滑。
- **预期**：收到 `ESC[D` `ESC[A` `ESC[C` `ESC[B` `ESC[H` `ESC[F`，空格滑动每挪一格一个 `ESC[D` 或 `ESC[C`。
- 设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/theCursorsKeysAreSentOnEachItsOwn`。

### TM-08 [P1] 转屏、悬浮键盘
- **前提**：Termux。
- **操作**：点 n i 后转成横屏，接着点 h a o 空格；转回竖屏；打开悬浮键盘打一个词，再放回底部。
- **预期**：转屏时终端什么都没收到，空格后收到「你好」；横屏是分体键盘，不全屏；悬浮键盘照常打字。
- 设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/chineseGoesInWholeAndItsLettersNeverAlsoAsTheScreenTurns`。

### TM-09 [P2] ConnectBot
- **前提**：B0，装了 ConnectBot（GitHub 版 1.12.1），添加一个 `local` 主机并连上。
- **操作**：用拼音打「你好」，点「，」，点回车。
- **预期**：终端里显示「你好,」并换行；没有「没写进去」的提示。
- 设备上手工照做。

### TM-10 [P1] 多行内容不打进终端
- **前提**：Termux，剪贴板里是两行 `cd /` 和 `ls`。
- **操作**：打开编辑面板点 **粘贴**；下滑 v；打开剪贴板面板点这一条；长按它拆开、选几块上屏；点候选栏上的剪贴板提示。
- **预期**：终端什么都没收到（不然每一行当场就执行了），候选栏上的提示还在；键盘上方说「多行内容请用终端自己的粘贴（长按）」。长按终端用它自己的粘贴照常粘进来、不执行。
- **JVM**：`TerminalUatTest.linesAreNotPastedIn`、`TerminalUatTest.theBarsClipOfLinesIsNotPastedIn`；设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/aPasteGoesInAsItIsButNotSeveralLines`。

### TM-11 [P2] 终端里的语音
- **前提**：Termux，导入了语音包。
- **操作**：点麦克风说「你好」，停下。
- **预期**：说的时候字在键盘上方，不进终端；说完「你好」整个上屏，终端收到一次。
- **JVM**：`TerminalUatTest.voiceComposesNothingInATerminal`；设备上手工照做（模拟器的麦克风没有声音，没在设备上试过）。
- **鸿蒙**：harness `TerminalHarness/aTalkGoesInWholeAtItsEnd`。

### TM-12 [P1] 终端里英文不大写、不改
- **前提**：Termux。
- **操作**：切到英文，点 l s 空格，点 t e h 空格。
- **预期**：收到 `ls teh `：不大写成 Ls，不改成 the，栏上也不出单词提示（和网址、邮箱框一样）。
- **JVM**：`CapabilityFlagsTest.onlyAPasswordAUrlAnEmailOrATerminalKeepsWordHintsOut`、`cargo test` 的 `a_password_a_url_an_email_or_a_terminal_is_code`；设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/englishGoesInAsTypedWithNoWordOffered`。

### TM-13 [P1] 终端里九键英文直接打出字母
- **前提**：Termux；**英文** 的键盘选九键，**九键英文打法** 是预测（默认），**单词提示** 开着。
- **操作**：切到英文，快速点两下 5，停一下，再快速点四下 7；后台不停输出（`yes &`）时再来一遍；打 ab，点 5，半秒内点工具栏的 ←、再点 5；长按 5 选 k。
- **预期**：收到 `j`、退格、`k`，`p`、退格、`q`、退格、`r`、退格、`s`，剩下 `ks`，输出多忙都一样：一个个字母连按打出（和网址、邮箱框一样），没有码行，也不是什么都打不出来。第三步没有退格，`ab` 都在：`abkj`，光标在 j 前。长按只收到一个 `k`。
- **JVM**：`NineKeysTapUatTest.aFieldsFlagsDecideMultiTapOrSpelling`（aTerminalTakesLetters、aTerminalsLetterPressedAgainIsTheNext 两行，按键像真机一样排在后面才到）、`NineKeysTapUatTest.aTerminalsCursorMovedMeanwhileLosesNoLetter`、`NineKeysTapUatTest.aTerminalThatDoesNotAnswerIsAskedOnce`、`NineKeysTapUatTest.aTerminalThatDidNotAnswerIsForgottenWithItsField`（一个终端没回答，换到另一个照样连按换字母；步骤里不做）、`TerminalUatTest.aLetterIsNotTakenBackPastAKeySent`、Rust `a_terminals_letter_is_taken_back_where_nothing_came_after_it`；设备上手工照做。
- **鸿蒙**：harness `TerminalHarness/nineKeysLettersGoInAsTheyAreTapped`。

### TM-14 [P1] 鸿蒙：按应用认出终端
- **前提**：鸿蒙，装了 HiSH、Termony、RSSH、云枢终端、Electerm、Shell360、LeanTTY、Sshairy 里的一个。
- **操作**：在它的终端里用拼音打「你好」，点「，」；在它带提示文字的框（搜索、主机地址）里点「，」；换到备忘录点「，」。
- **预期**：终端里是「你好,」；另外两处是「，」。
- **自动**：harness `TerminalHarness/marksAreHalfWidthAndABracketGoesInAlone`；youmo-board `a_terminals_own_box_is_told_by_its_app`、youmo-engine-ohos `a_terminals_field_is_one_of_text`。真机上手工看应用报的包名对不对。
