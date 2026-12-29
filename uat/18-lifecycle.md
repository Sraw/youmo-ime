# 18 转屏、切应用、换输入框

区域代号 `LC`。这些是平时最容易出怪事的时刻：键盘状态要么保持，要么干净地重来，不能半截。

### LC-01 [P0] 打拼音时转屏
- **前提**：B0，点 n i h a o（还没上屏）。
- **操作**：把设备转成横屏；点空格。
- **预期**：转屏前框里一直是空的（拼音在候选栏上方）；转屏后框里还是空的，不留一串字母，拼音和候选还在（折叠、展开也一样，见 LS-61）。转屏后键盘不收起（Gboard 也一样），直接换成横屏分体键盘，网页框不丢焦点；最后框里是「你好」。
- **JVM**：`StuckBarUatTest.theScreenTurnedMidPinyinKeepsIt`（转屏后拼音栏、候选栏还在，引擎没重置，选候选照常上屏）；设备上照跑。
- **iOS**：BarUatHarnessTests.testTurnedWhileTyping。

### LC-01b [P1] 手势导航下打拼音时转屏
- **前提**：B0，系统导航改成手势导航（模拟器：`adb shell cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.gestural`；也可以在 Pixel Fold 模拟器合上时跑），点 n i h a o（还没上屏）。
- **操作**：把设备转成横屏；点空格。最后把导航改回三键。
- **预期**：同 LC-01：转屏后框里还是空的，键盘不收起、网页框不丢焦点（转屏后第一帧的键盘不比放得下的高：只在 JVM 上断言，设备上看截图）；最后框里是「你好」。
- **JVM**：`KeyboardScreensTest.theGuessBeforeTheMeasure`（手势导航下量得到的导航栏按 IME 的导航框高算）、`KeyboardScreensTest.theButtonsBarUnderTheKeyboard`（不低于量出的导航栏）；设备上照跑。

### LC-02 [P1] 转屏后选区还跟着
- **前提**：B0，点「长文本」框，在文本编辑面板里用 **选择** 选中几个字。
- **操作**：转成横屏；点 **复制**；转回竖屏，在「普通文本」框粘贴。
- **预期**：转屏后选区还在；粘贴出来的是选中的那几个字。

### LC-03 [P0] 打拼音时切到别的应用再回来
- **前提**：B0，点 n i（还没上屏）。
- **操作**：按系统的"最近任务"切到别的应用，再切回 Chrome，点「普通文本」框；点 h a o 空格。
- **预期**：框里没有留下「ni」；键盘上没有残留的拼音和候选；最后框里是「好」。
- **JVM**：`StuckBarUatTest.pinyinLeftForAnotherAppAndBackLeavesNothing`（收起键盘、离开输入框再回来，拼音栏、候选栏都空，再打照常出候选）；设备上照跑。
- **iOS**：BarUatHarnessTests.testLeftForAnotherAppWhileTyping。

### LC-04 [P0] 打拼音时点别的输入框
- **前提**：B0，点 n i（还没上屏）。
- **操作**：点「句子」框。
- **预期**：「普通文本」框里是空的，没有留下「ni」；「句子」框里也没有字，候选栏上方没有残留的拼音，能正常打字。
- **JVM**：`HostCasesUatTest.anotherFieldTappedWhilePinyinIsTypedLeavesNothing`（换框后原框空、拼音行空，新框照常打字）；设备上不跑。
- **iOS**：BarUatHarnessTests.testAnotherFieldWhileTyping。

### LC-05 [P1] 换到数字框再回来，键盘回到字母
- **前提**：B0。
- **操作**：点「数字」框（出数字键盘）；再点「普通文本」框。
- **预期**：「普通文本」框里是字母键盘，不是数字键盘。
- **JVM**：`LifecycleUatTest.aNumberFieldThenTextIsLettersAgain`（数字框后回普通文本框是字母键盘）；设备上不跑。

### LC-06 [P1] 在符号面板时换输入框
- **前提**：B0，点 **符** 打开符号面板（面板左下的锁没锁上，这是默认）。
- **操作**：点「句子」框。
- **预期**：键盘回到字母键盘。
- **JVM**：`LifecycleUatTest.anotherFieldFromTheSymbolsIsLetters`（符号面板没锁时换框回到字母）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testAnotherFieldAndTheKeyboardPutAway。

### LC-07 [P1] 收起再弹出，保持当前输入法
- **前提**：B0，点地球键切到英文。
- **操作**：点 ⌄ 收起键盘；再点「普通文本」框。
- **预期**：还是英文。
- **JVM**：`LifecycleUatTest.hiddenAndShownAgainIsStillTheInputMethod`（切到英文、⌄ 收起再点框弹出：没有切输入法，仍是英文字母键盘）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testAnotherFieldAndTheKeyboardPutAway。

### LC-08 [P1] 锁屏解锁
- **前提**：B0，点 n i（还没上屏）。
- **操作**：按电源键锁屏，再解锁回到 Chrome，点「普通文本」框。
- **预期**：键盘正常，能接着打字。

### LC-09 [P1] 系统深色模式来回切换时键盘在显示
- **前提**：B0，**跟随系统深色模式** 开着（默认）。
- **操作**：键盘显示时，从通知栏快捷开关（或系统设置）打开深色模式，看键盘，打 n i h a o 空格；再关掉深色模式，看键盘，打 n i h a o 空格。
- **预期**：深色模式时键盘换成"深色模式主题"，浅色时换回"浅色模式主题"；每次切换键盘都不会消失不回来，都能正常打出「你好」。
- **JVM**：`LifecycleUatTest.systemDarkModeFlippedWhileShown`（系统深浅色切换时键盘换成对应主题，照样能打字）；设备上不跑。

### LC-10 [P1] 重启引擎时键盘在显示
- **前提**：B0-设置，**⋮ → 开发者**。
- **操作**：点 **重启 Fcitx 实例** 并 **确定**；马上回测试页点「普通文本」框，打 n i h a o 空格。
- **预期**：键盘弹出；引擎准备好后打出「你好」（准备期间按的键不会造成崩溃）。

### LC-11 [P0] 应用被系统杀掉后
- **前提**：B0。
- **操作**：以 root 杀掉输入法进程（debug 包的进程名是 `io.github.sraw.youmo.debug`，发布包是 `io.github.sraw.youmo`；root 过的手机用 `adb shell su 0 sh -c 'kill -9 $(pidof io.github.sraw.youmo.debug)'`（Magisk 的 su 也接受 `su -c '…'`），模拟器上 `adb root` 后直接 `adb shell` 执行；手机没有 root 就记为 **阻塞**；系统回收内存时就是这样杀的。不要用 `am force-stop`：AOSP 在当前输入法被强行停止时会改用另一个已启用的输入法）；点「普通文本」框；打 n i h a o 空格。
- **预期**：键盘重新弹出，能打出「你好」；设置和学到的词都还在。
- **iOS**：BarUatHarnessTests.testKilledAndShownAgain。

### LC-13 [P0] 键盘上改的设置马上保存，立刻杀掉也不丢
- **前提**：B0。
- **操作**：展开工具栏点 **⋯**，点 **繁体** 切到繁體，再点 **中文标点** 关掉它；回到键盘后马上（一秒内）以 root 杀掉输入法进程（同 LC-11 的做法）；点「普通文本」框，打 g u o j i a 空格，再打 `,`；看 **⋯**。
- **预期**：键盘重新弹出；框里是「國家」和英文逗号 `,`；**⋯** 里「繁体」亮着、「中文标点」不亮。
- **iOS**：BarUatHarnessTests.testSwitchedThenKilled。

### LC-14 [P1] 打拼音时改「键盘」设置
- **前提**：B0，点 n i（还没上屏）。
- **操作**：在不收起键盘的情况下把拼音的「键盘」从全键盘改成 14 键（设备上走不到：去设置要离开输入框，离开时拼音已经清掉，所以只在 JVM 上直接改设置）；再改回全键盘，点 h a o。
- **预期**：改设置时还没选的拼音直接清掉、不上屏：框里是空的，拼音栏和候选栏都空着；之后打 h a o，拼音栏是「hao」，候选跟着出来，没有「ni」的残留。
- **JVM**：`StuckBarUatTest.aKeyboardSettingChangedMidPinyinDropsIt`；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testAnotherKeyboardUnderPinyin。
- **鸿蒙**：`KeyboardActs/anotherKeyboardPickedLeavesNothingBehind`。

### LC-15 [P1] 打拼音时换主题
- **前提**：B0，点 n i（还没上屏）。
- **操作**：键盘还在时换主题（系统深色模式跟着切也一样会重建键盘）；点 h a o。
- **预期**：同 LC-14：拼音清掉、不上屏，新主题的键盘上拼音栏和候选栏都空着；之后打的照常出候选。
- **JVM**：`StuckBarUatTest.aThemeChangedMidPinyinDropsIt`；设备上不跑（当初在 redroid 上看到：切深色模式时测试宿主自己会重建，输入框重新开始，走的是换框的路）。

### LC-16 [P1] 系统重建键盘视图时拼音还在
- **前提**：B0，点 n i（还没上屏）。
- **操作**：系统让输入法重建视图（`onCreateInputView`，没有改任何设置）。
- **预期**：新键盘上拼音栏还是「ni」，候选栏照样有候选，不是只剩拼音栏、候选栏空着。
- **JVM**：`StuckBarUatTest.aViewMadeAnewMidPinyinShowsTheEnginesState`；设备上不跑（没有办法从外面触发）。
- **iOS**：BoardsUatHarnessTests.testTheKeysDrawnAnewUnderPinyin。

### LC-17 [P1] 英文打到一半时换主题
- **前提**：B0，切到英文，点 h e（「he」带下划线在框里，还没上屏）。
- **操作**：键盘还在时换主题（JVM 上直接改，同 LC-15）；再点 x。
- **预期**：「he」照原样上屏留在框里（不删、不改正），下划线没了；之后的 x 是新的一个词，框里是「hex」，下划线只在 x 下面。
- **JVM**：`StuckBarUatTest.aThemeChangedMidEnglishWordCommitsIt`；设备上不跑（同 LC-15）。

### LC-18 [P1] 打拼音时在悬浮和停靠之间切换
- **前提**：B0，点 n i（还没上屏）。
- **操作**：拖着把手把键盘拖成悬浮，再拖回底部停靠。
- **预期**：两次键盘重建后拼音栏都还是「ni」，候选栏照样有「你好」，框里是空的；不算改设置，拼音没有被清掉。
- **JVM**：`StuckBarUatTest.floatingAndDockedMidPinyinKeepIt`（直接改悬浮开关，拖把手改的就是它）；设备上不跑。


### LC-20 [P2] 键盘一直没启动完时重启实例或换界面语言：提示可能没重启成
<!-- R25r2 F7883 -->
- **前提**：B0-设置，键盘的实例一直停在启动中（设备上很难造出：要它启动时卡住 10 秒以上，比如很慢的机器刚开机时；造不出记为阻塞）。
- **操作**：**⋮ → 开发者**，点 **重启 Fcitx 实例**，确定，等提示；再在 **界面语言** 里换一种语言，等提示。
- **预期**：两处都提示「键盘还在启动，可能没有重启成。请稍后再试」，不说「完成」（说「可能」：等不到启动完时没有重启，或者已经重启了、新的实例还在启动，两种都是这一句）；换语言时界面照常换成新的语言（输入法和设置页的名字等键盘下次启动才换）；稍后键盘启动完，再点 **重启 Fcitx 实例** 照常提示完成（LC-10）。
- **JVM**：`HostRestartTest.aHostStuckStartingIsWaitedForNoLongerThanTheWaitAndSaidNotUp`（`HostDaemon` 等不到启动完时不重启、返回 false）；`DeveloperUatTest.aRestartGivenUpOnAHostStillStartingSaysItMayNotHaveRestarted`、`AppLanguageUatTest.aLanguageChangedWhileTheHostStaysStartingSaysItMayNotHaveRestarted`（两处在它返回 false 时的那一句，测试接缝 `HostDaemon.testRestarted`）；`DeveloperUatTest.restartedTheInstanceSaysDone`（启动完了照常提示完成）。设备上造不出一直停在启动中，不跑。

## 编码行在输入框里（B-IF）

总规矩：输入法证明不了是自己写的字一个都不删；证明不了就留在框里成为普通文字。

### LC-21 [P0] 输入框里打拼音：选字、收键盘都不留编码
- **前提**：B-IF。
- **操作**：在「普通文本」框点 n i h a o，看框和键盘上方；点空格；再点 n i，收起键盘。
- **预期**：打字时框里是带下划线的「ni hao」，键盘上方没有拼音条；空格后框里是「你好」；收起键盘后框里还是「你好」，没有留下「ni」。
- **JVM**：`CodeInFieldUatTest.theCodeIsTheFieldsComposingTextTillAWordIsChosenAndGoesAsTheKeyboardDoes`；设备上照跑。

### LC-22 [P0] 选中文字后打拼音，选中的文字不丢
- **前提**：B-IF，输入测试台 `ime` 页的 `preselected` 框（「前面选中的后面」，预先选中「选中」）。
- **操作**：点 n i，看框和键盘上方；退格上滑清除；再点 n i，点框里别的位置；收起键盘。
- **预期**：打字时框里的字和选区都没变，拼音在键盘上方的小条里；清除后选区还在；点别处后、收起键盘后框里还是「前面选中的后面」。
- **JVM**：`CodeInFieldUatTest.aSelectionAsTheCodeStartsKeepsTheCodeOnTheStripAndTheSelectionWhole`；设备上照跑（点框会把选区变成光标，脚本再选一段：Android 12 及以后用 Shift+← 选两个字，更早的（Android 10 的 youmo29）没有 `input keycombination`，长按框选一个词）。

### LC-23 [P1] 输入框里打拼音时点另一个框（已知会留下）
- **前提**：B-IF，测试页打开全部的框（`fields.html`），在「普通文本」框点 n i。
- **操作**：点「句子」框，点 h a o 空格。
- **预期**：「句子」框里是「好」；「普通文本」框里可能留下「ni」成为普通文字（应用在输入法知道之前就把它定成了文字，输入法不删），框里别的字一个不少。
- **JVM**：`CodeInFieldUatTest.aConnectionTheAppClosesFirstIsSentNothingAndTheNextFieldTakesItsOwnCode`（应用先关掉连接、输入法才收到结束输入：旧框留下「ni」，什么都不发给它；新框的编码照常）。

### LC-24 [P1] 输入框里打拼音时转屏
- **前提**：B-IF，在「普通文本」框点 n i h a o。
- **操作**：转成横屏，键盘收起了就点框；点 h a o 空格；停约 1 秒再转回竖屏。
- **预期**：框里最后是「好」或者「ni hao好」（输入法自己重启输入时证明后拿走；应用重建了框就留下），不会少字、不会多出别的字母；转屏后打字正常。转屏时网页丢了焦点的那几次（键盘几乎盖满网页，API 36 模拟器上 5 次里约 3 次）：空格后框里没有「好」，键盘上方那一行写着「没写进去：好，点一下输入框」；点一下框、再点这一行，「好」进框，这一行消失（LC-36）。
- **JVM**：`CodeInFieldUatTest.theScreenTurnedTakesTheCodeAwayProvenOurs`（输入法自己的重启：拿走）；`CodeInFieldUatTest.aScreenTheAppMakesAnewHasTheCodeLeftAsTextInTheNewField`（应用重建界面，先关旧连接，新框带着旧文字开始输入：「ni」留下，之后的拼音接着进新框）；`CommitKeptUatTest.theCodeInTheFieldWhenTheFieldDropsItsWritesAfterATurnIsKeptAndWrittenByATapOnItsLine`（转屏后框收了写入却不照办：编码改到小条，上屏的字留在键盘上，点那一行写进去）。

### LC-25 [P1] 输入框里打拼音时切走再回来、切换输入法
- **前提**：B-IF，在「普通文本」框点 n i。
- **操作**：按"最近任务"切到设置再切回来，点框；点 n i，再用输入法选择器换到别的输入法再换回来。
- **预期**：框里没有多出别的字；拼音如果留下，是「ni」原样成为普通文字；回来后打字正常。

### LC-26 [P1] 应用自己重启输入的框：留下这一次的编码，之后在小条里
- **前提**：B-IF，输入测试台 `behavior` 页的 `settext_echo` 框。
- **操作**：点 n，看框；再点 n i h a o，点空格。
- **预期**：第一个 n 留在框里成为普通文字（应用重启了输入，输入法不删；重启照旧清掉引擎里这一次的编码，键盘上没有它）；再打的拼音在键盘上方的小条里，框里不再出现拼音；空格后框里是「n你好」，别的字一个不少。
- **JVM**：`CodeInFieldUatTest.anAppsOwnRestartLeavesTheCodeAsTextAndFloatsItFromThen`；设备上照跑。

### LC-27 [P1] 会改写文字的框：改过的那段留下，之后在小条里
- **前提**：B-IF，输入测试台 `behavior` 页的 `upper` 框。
- **操作**：点 n i h a o，点空格。
- **预期**：框里先出现「N」（应用改成了大写，输入法不删），之后的拼音在键盘上方的小条里；空格后框里是「N你好」。
- **JVM**：`CodeInFieldUatTest.anAppThatRewritesTheCodeHasItLeftAndFloatsTheRest`；设备上照跑。

### LC-28 [P1] 读不到光标前文字的框：拼音一直在小条里
- **前提**：B-IF，输入测试台 `behavior` 页的 `null_before` 框。
- **操作**：点 n i h a o，看框；点空格。
- **预期**：框里始终没有拼音，拼音在键盘上方的小条里；空格后框里是「你好」。
- **JVM**：`CodeInFieldUatTest.aFieldThatWillNotBeReadNeverHasTheCode`；设备上照跑。

### LC-29 [P1] 限长的框：放得下的字母留下，之后在小条里
- **前提**：B-IF，输入测试台 `ime` 页的 `max10` 框（最多 10 个字）。
- **操作**：点 n i h a o z h o n g g u o，看框和键盘上方。
- **预期**：框里是应用收下的前 10 个字符「ni hao zho」（编码照显示的样子写进框，音节间有空格；应用截掉了后面的，输入法不删，成为普通文字）；拼音「ni hao zhong guo」整个在键盘上方的小条里，接着打完、选字和「浮在键盘上方」时一样。
- **JVM**：`CodeInFieldUatTest.aFieldThatCutsTheCodeShortKeepsWhatItTookAndFloatsTheRest`；设备上照跑。

### LC-30 [P1] 应用清掉 composing 的框：拼音拿走，在小条里
- **前提**：B-IF，输入测试台 `behavior` 页的 `finish_composing` 框，再换 `finish_composing_async` 框。
- **操作**：各点 n i h a o（快打），看框和键盘上方；点空格。
- **预期**：打字时框里最多闪一下第一个字母，拼音在键盘上方的小条里；空格后框里是「你好」。`finish_composing_async` 框里最多多留一个字母（如「nni」，之后拼音在小条里，空格后「nni你好」），框里原有的字一个不少。留下的是上一次写进去的整段编码的一份：这个框每次改动都清，所以是一个字母；停顿后才清的应用（防抖）会留下停顿前打的整段（如「ABnihniha」）。应用异步去掉 composing 时 `EditText` 不报告，输入法只在上一次写入还没报告时（Android 13 起）读编辑器的 composing 区来发现（API 36 模拟器实测）。
- **JVM**：`CodeInFieldUatTest.aFieldThatClearsTheComposingTextHasTheCodeTakenAwayAndFloated`（应用清除时有报告的三种：同步清、post 清、清得比下一键晚，都不留字母；清除不报告，像设备上的 `EditText`（harness 的 `spanAloneUnreported`）：留下「nni」，和设备一致；以及报告没赶上下一键：SDK 36 读 composing 区不留、SDK 29 留一个）；设备上照跑（API 36 模拟器）。

### LC-31 [P1] 终端（TYPE_NULL）：拼音一直在小条里
- **前提**：B-IF，输入测试台 `behavior` 页的 `terminal` 框。
- **操作**：点 n i h a o，看框和键盘上方；点空格。
- **预期**：框里始终没有拼音，拼音在键盘上方的小条里；空格后框里是「你好」。
- **JVM**：`CodeInFieldUatTest.aTerminalNeverHasTheCode`；设备上照跑。

### LC-32 [P1] 不设 id 的两个框之间换框
- **前提**：B-IF，输入测试台 `behavior` 页的 `no_id_a` 框。
- **操作**：点 n i；点 `no_id_b` 框，点 h a o 空格。
- **预期**：`no_id_b` 里是「好」；`no_id_a` 里没有多出别的字，拼音如果留下是「ni」原样成为普通文字（同 LC-23）。
- **JVM**：`CodeInFieldUatTest.anotherFieldTappedLeavesTheFirstWholeAndTheNextTakesItsOwnCode`（输入法先知道换了框：拿走）；设备上照跑。

### LC-33 [P2] 网页里会改写文字的框
- **前提**：B-IF，输入测试台 `webview` 页的 `w_rewrite` 框（JS 在 input 事件里转大写）。
- **操作**：点 n i h a o，点空格。
- **预期**：同 LC-27：被改成大写的那段留下，之后拼音在键盘上方的小条里；最后框里是留下的大写字母加「你好」，别的字一个不少。

### LC-34 [P1] 发送后 setText("") 的聊天框：发出去后拼音照样进框
- **前提**：B-IF，输入测试台 `behavior` 页的 `chat_settext` 框（发送后 `setText("")`，框架自己让输入法重来：Android 10 直接重启，30 起延后，34 起 `invalidateInput`）。
- **操作**：点 n i h a o、空格，点回车（发送）；再点 n i，看框和键盘上方；点空格。
- **预期**：发送前框里是「你好」，发送后框是空的；再打的「ni」带着下划线在框里，键盘上方没有小条；空格后框里是「你」，没有上一次的字母留下。
- **JVM**：没有。这条看的是各版本框架自己让输入法重来的方式，harness 只有一种 `restart()`；发送时框里已经没有编码，编码在框里时应用重启输入见 LC-26。设备上跑（API 36 模拟器；Android 10 用 youmo29）。

### LC-35 [P1] 手写写了一半时转屏、换主题：写好的上屏，手写还开着
- **前提**：B0-手写，写「中」，停笔，不选（「中」在编码处）。
- **操作**：转屏（或换一个主题）；再写「人」。
- **预期**：「中」上屏留在框里（键盘重建时写好的上屏，DECISIONS A2）；回来后手写还开着，写的「人」是新的一个字。
- **JVM**：`HostCasesUatTest.aCharacterNotCommittedIsPutInWhenTheKeyboardGoes`（键盘走时写好的上屏）、`KeyHandwritingUatTest.theKeyboardHiddenAndShownAgainStillWrites`（键盘重建后还写得上）；设备上不跑。

### LC-36 [P1] 输入框收了字却没写进去：字留在键盘上，点一下写进去
- **前提**：B0，点「普通文本」框（B-IF 下也一样）；一个收下输入法的写入却不照办的框（网页的框在它的 WebView 丢了焦点、键盘还开着时就是这样：转屏时键盘几乎盖满网页，见 LC-24；设备上要靠转屏碰，造不出记为阻塞）。编码行三种样式都一样。
- **操作**：点 n i 空格，再点 h a o 空格，看键盘上方；点一下框，再点键盘上方那一行。
- **预期**：框里没有字时，候选上方的编码行写着「没写进去：你好，点一下输入框」（两次上屏的字按顺序都留着；很长的只显示末尾 24 个字，前面是「…」），读屏念出这一句；框恢复后点这一行，「你好」写在光标处，只写一次，这一行消失；框还没恢复时点它，字照旧留着；刚又上屏了别的字、还在等回报时点它，等那次判完再写，按打字的顺序。留着的字在这几种情况下不再留：接着打别的字并且写进去了、换到另一个输入框、键盘收起。转屏、应用在同一个框里重新开始输入（点了网页的框）时还留着。照常收字的框，不管光标回报得多晚，都不出现这一行（上屏后马上删掉、发送清空、应用清空并重新开始输入也不出现）；密码框、应用要求不记录的框、没有类型的框（终端）不检查，也不显示。有类型、收下文字就在同一次写入里清空自己（或放回提示符，如 `> `）的框（终端、远程桌面这类）也不出现这一行。留着的字最多保留最后 256 个（UTF-16 计，不把一个表情切成两半），点那一行写进去的就是这最后一段。实体键盘打的字（空格选词）也一样留着。测试页没有「收下就清空」的框，这一条和 256 个的上限只在 JVM 上断言。
- **JVM**：`CommitKeptUatTest.withTheCodeOnTheStripOrInTheBarWhatADeafFieldDroppedIsKeptTheSame`（浮动、嵌在键盘里两种编码行：两个词都留着，点那一行写进去）；`CommitKeptUatTest.aFieldThatTakesTheTextIsNeverSaidToHaveDroppedItHoweverLateItReports`（马上回报、回报晚于等待、编码在框里且回报晚：都不出现）；`CommitKeptUatTest.whatIsKeptGoesWithTheKeyboardAnotherFieldOrSomethingElseTypedAndStaysThroughATurnAndARestart`（各种放掉和留着的情况、密码框、终端：Termux 报的 TYPE_NULL 加 IME_FLAG_NO_FULLSCREEN、按字符输入时只有变体没有类别，都不检查）；`CommitKeptUatTest.aCommitMadeJustBeforeTheWaitForAnEarlierOneIsUpWaitsItsOwnTime`（前一次的定时器不判后一次，换了框也一样）；`CommitKeptUatTest.aCommitFollowedByADeletionASendOrInputStartedAnewIsNotSaidToBeLostInAFieldThatReportsLate`（回报晚的框里上屏后删掉、发送、清空重开：不出现）；`CommitKeptUatTest.theKeptLineTappedWhileAnotherCommitWaitsWritesBothInTheOrderTyped`（等待中点那一行：按顺序写进去）；`CommitKeptUatTest.theKeptLineTappedWhileACommitWaitsThatThenReportsIsStillWritten`（等待中点了，那次上屏照常回报：留着的照样写进去）；`CommitKeptUatTest.theKeptLineAskedForIsWrittenWhenTheWaitEndsHoweverItEnds`（读回来写进去了、按了退格、post 前又上屏了一次、输入已结束：都写，按打字顺序，不写进已结束的连接）；`CommitKeptUatTest.theKeptLineGoesBeforeAuxBelowWhichKeepsItsFormatting`；`CommitReadAfterKeyTest.theUpOfTheSpaceThatChoseAWordHandedBackBeforeTheFieldReportsLeavesTheCommitJudged`（实体键盘：选词空格的抬起在回报前交回，照样判、照样留）；最后 256 个的上限、不切断一个表情见 Rust `no_more_than_the_last_units_are_kept_and_no_pair_is_cut`。设备上的那一种见 LC-24。

### LC-37 [P1] 屏幕键盘开着时没有「显示屏幕键盘」按钮
- **前提**：B-IF（编码行 输入框里），只用屏幕键盘，没接实体键盘。
- **操作**：在「普通文本」框，先看整屏；点 n i h a o，空格；转成横屏再转回来；切到设置再切回来，点框，点 n i 空格。每一步看整屏，特别是左上角。
- **预期**：屏幕上（键盘外、应用的标题栏上）任何时候都没有带键盘图标的灰色小方块（「显示屏幕键盘」按钮，实体键盘打字时悬浮候选窗才有它），应用左上角的返回键照常能点。编码行在键盘上方、嵌在键盘里时也一样；一次上屏没写进框（LC-36）时也一样。
- **JVM**：`CodeInFieldUatTest.theTouchKeyboardUpShowsNoFloatingWindowAsTheCodeMovesOrACommitIsKept`（编码进框、选词后出框、上屏的字留在键盘上：悬浮窗和它的触摸窗都不出现）；设备上照跑。

### LC-38 [P1] 宿主重启时还有写入排着：学到的、固定的、往后排的、添加和屏蔽的词都在
- **前提**：B0，debug 包（拖慢写入的开关在 `RustEngineProbe` 里，`content call --uri content://<包名>.rust.engine --method slow --arg <ms>`）。
- **操作**：先用拖慢写入的开关（`--arg 8000`）让引擎的写入（压缩、备份）都晚 8 秒开始，用例结束设回 0。在「普通文本」框照 PY-34 把「汪小明」一段段选两次；在 **词库与短语** 添加「澜境花园 lan jing hua yuan」；打 s h i，长按第三个候选选 **固定首位**；打 t a，长按第一个候选选 **往后排**；打 n i h a o，长按第二个候选选 **屏蔽** 并确定。在 **用户词库 → 学习备份** 里点这次安装的自动备份选 **删除** 并确定，回「普通文本」框打 n i 空格（重新存一份自动备份，排在后台，晚 8 秒才写）。马上 **⋮ → 开发者 → 重启 Fcitx 实例** 并 **确定**，等它重启好马上点 n i，再看 **学习备份**；再重启一次，同样点 n i。每次重启后分别打 w a n g x i a o m i n g、l a n j i n g h u a y u a n、s h i、t a、n i h a o 看候选。
- **预期**：第一次重启后 **学习备份** 里有这次安装存的自动备份（重启时排着的写入等完了，没丢）。两次重启后都一样：「汪小明」「澜境花园」排第一，s h i 的第一个是固定的那个词，t a 的第一个不是往后排的那个，n i h a o 的候选里没有屏蔽的词；重启好后点的第一个 n i 两个字母都在（编码行「ni」，有候选）。`get` 的 `failed` 是 `none`。
- **注**：重启时正好有压缩或备份在跑、压 200 次的是插桩测试 `HostRestartWritesStressTest`（G8，`app/src/androidTest`，debug 包，`am instrument -e class org.fcitx.fcitx5.android.engine.HostRestartWritesStressTest`）；本用例只有这一次排着的备份，重启前脚本先读 `content query --uri content://<包名>.uat.idle` 的 `background`，不大于 0 就说明备份已经写完、这次没测到等待，判失败。release 包没有拖慢写入的开关：记为阻塞。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：拖慢写入的开关在 `RustEngineProbe` 里，正式包没有它。

### LC-39 [P1] 0.7.1 的「备份全部」恢复到这一版，学到的都在
- **前提**：v0.7.1 正式版和要测的这一版正式版，两台设备或先后装（清数据），都导入各自的文字包。
- **操作**：在 0.7.1 上照 PY-34 把「汪小明」选两次、添加「澜境花园 lan jing hua yuan」，**备份与恢复 → 备份全部** 存到下载；在这一版上 **从备份恢复** 选这份。恢复后应用重启，打 w a n g x i a o m i n g、l a n j i n g h u a y u a n。
- **预期**：恢复成功，「汪小明」「澜境花园」都排第一（0.7.1 的 Kotlin 引擎和这一版的 Rust 引擎读写同一种学习备份；反过来 0.7.1 恢复不了这一版的，见 PR-85）。这一条在发版时手工跑。

### LC-40 [P1] 引擎库没加载上：提示一次，字母原样上屏，词库各页、语音、资源包、设置搜索都说用不了
- **前提**：debug 包去掉引擎库：从打好的 debug APK 里 `zip -d <apk> 'lib/*/libyoumo_engine_ffi.so'`，用 build-tools 的 `zipalign -f -P 16 4 <apk> <对齐后的 apk>` 重新对齐（没对齐的包装不上，`apksigner` 不管对齐），再用 debug 密钥 `apksigner sign` 重签后装上（Gradle 的 `check<Variant>EngineLibs` 不让直接打出这种包）；已导入文字包和语音包。
- **操作**：打开应用，看落在哪一页；在设置首页的搜索框搜「九键」；打开 **通用输入 → 性能档位**（自动）看摘要，打开 **⋮ → 关于** 看本机处理器那一行。在「普通文本」框用拼音打 n i h a o，切五笔打几个键，切英文打 h e l l o；切手写写一笔；点麦克风；打开 **⋮ → 资源包**，导入一个文字包；打开 **用户词库** 和它下面的 **手动添加的词**、**自动学到的词**（学到的各页：屏蔽的词、固定的词等）、**学习备份**，点 **清空学到的**；**词库与短语** 页点 **导入的词**，再依次打开 **常用词**、**自定义短语**、**快速输入**、**生僻字屏蔽**；**按键 → 按键字符和快捷键** 点 q，**上滑** 选 **文字**，写「$year年」，勾 **使用变量**，点 **插入变量** 看一眼再关掉，点取消；**备份与恢复 → 备份全部** 存到下载；打开 **⋮ → 开发者**。接实体键盘（模拟器用电脑键盘）点「普通文本」框，按住光标旁的键盘图标拖一段再松手；最后打数字、符号，开剪贴板。再收起键盘、`am force-stop` 本应用、点框让键盘弹出（宿主启动时就锁住，在键盘弹出之前）。
- **预期**：打开应用直接到设置首页，不出引导；搜索框下只写「输入引擎加载失败，搜索用不了。」，没有搜索结果；性能档位的摘要是「自动：根据 CPU 性能推荐（本机：引擎加载失败）」；关于页的本机处理器只写「输入引擎加载失败，现在打不了中文。请重新安装应用。」。每个输入法第一次锁住时，键盘上方提示一次「输入引擎加载失败，现在打不了中文。请重新安装应用。」；键盘弹出前锁住的（重启后那一步）在它弹出时提示，几个输入法合成一条，之后打字不再提示；键盘不是「需要导入文字包」的门（键和栏都在），拼音、五笔、英文的字母都原样逐个上屏，英文没有联想；手写锁住；语音用不了（麦克风说要语音包：包要经引擎库读，读作没有）。**资源包** 页两个包都显示没导入，导入一个包被拒，说「输入引擎没能加载，这里现在用不了」。**用户词库** 各行的数、**手动添加的词** 的数那一行、**自动学到的词**（学到的各页：屏蔽的词、固定的词等）、**学习备份** 的保留列表都写「输入引擎没能加载，这里现在用不了」，**清空学到的**、**导入的词** 弹同一句；**常用词**、**自定义短语**、**快速输入** 各弹同一句并自动返回上一页，**生僻字屏蔽** 写「这里用不了生僻字屏蔽：读不出字的分级表」；都不显示「没有词」、不说「先解锁手机」。文字变量的预览写「现在打出：$year年」（原样，没有填进今年），插入变量的列表照样打开。**备份全部** 照样存成。开发者页有「引擎没能加载：…」一行。键盘图标不跟手指走，停在原处，不跳到角落；轻点仍叫回屏幕键盘。数字、符号、剪贴板照常，整个过程不崩溃。
- **JVM**：`EngineBridgeLoadTest.aLibraryThatDoesNotLoadHandsTheKeysBackAndIsSaidOnce`（提示一次、键交还；`aLockBeforeAnyKeyboardShowsIsSaidWhenOneDoes` 弹出前锁住的等弹出时说一次，`aLockPutRightBeforeAKeyboardShowsIsNotSaid` 弹出前已重新加载的不说）、`EngineMissingTest`（各页说哪一句）、`NoEngineWordPagesTest`（词库页、导入的词、学习备份；`thePagesOfFilesTheLibraryReadsSayWhyAndAreLeft` 常用词、自定义短语、快速输入弹一句就返回；`aFailingDoorToastsWhyOrThatItFailed` 有库没加载的一行）、`PostFcitxJobTest`、`PackStoreUnloadedTest`（包读作没有、导入拒、不抛）、`UnloadedKeyboardTest`（不是导入门，提示经 EngineBridge 说出、键交还）、`RustPackShelfPanicTest`（真库里回调抛出的异常兜成 Unreadable）、`RustFloatingTest.itsDragWithoutTheLibraryLeavesItWhereItWas`（无库时拖动不挪图标）、`RustBoardTouchTest.aScrollColumnWithoutTheLibraryTakesASecondFingerAsNoTap`、`SetupActivityTest.theGuideLeavesWhereTheEngineDidNotLoadOrFailed`（进程死后系统先重建引导页：库没加载就退出、不崩）；设备上的这一遍手工跑（要改过的 APK）。

### LC-41 [P2] 引擎打开时 panic：键盘重启一下，一个进程最多两次，之后同 LC-40
- **前提**：Rust 引擎打开时 panic（读拼音或建引擎时出错）。
- **操作**：打一个键；等键盘重启后再打；让它第三次也坏。
- **预期**：当时那一键丢掉，不提示；键盘重启一下（正在打的字、联想清掉），重启后照常打字。一个进程最多重启 2 次；之后键盘上方提示「输入引擎加载失败，现在打不了中文。请重新安装应用。」，表现同 LC-40。
- **JVM**：`EngineBridgeRemakeTest`（重启一次、正在重启时那一键只丢自己不锁输入法不提示、两次以后是 EngineUnavailable 并提示、页上的门先发现坏了也算没引擎、旧宿主的 close 不清新引擎的状态）、ffi `a_panic_opening_is_broken`；手工触发不了（要引擎打开时 panic），只在 JVM 上做。

### LC-42 [P1] iOS：拉下控制中心再回来，括号成对和网址后缀照旧
- **前提**：B0，iOS；**通用输入** 里「括号和引号成对输入，光标停在中间」开着（默认）。
- **操作**：在「普通文本」框点一下，键盘弹出；从屏幕右上角拉下控制中心，再收起（键盘一直在）；打 `(`。在网址框点一下，同样拉下控制中心再收起，看候选栏。回「普通文本」框打开表情面板，拉下控制中心再收起；回字母键盘打 `(`。在邮箱框（App 自己的，网页里的不算：调试包带 `-nativeFields YES` 启动，首页有一个 `emailField`；或别的应用里的邮箱框）打 zhang@gmail.co，回桌面，再回来补一个 m，点「普通文本」框；再点邮箱框，清空，看栏上给的地址。
- **预期**：回来后不用换框：打 `(` 出来 `()`，光标在中间；网址框的栏上照样给 `https://`、`www.`。拉下时打了一半的拼音还在，能接着打，点空格只上屏一次；回来的是另一个框时清掉，不打进那个框；密码框里打了一半的，一拉下就清掉。表情面板开着时拉下再回来：面板还在，回字母键盘后括号照样成对。记住的地址只有 zhang@gmail.com，没有 zhang@gmail.co。
- **iOS**：XCUITest testControlCentreAndBack（普通文本框：打了一半的拼音还在，点空格上屏，不用再点框就有键盘，长按 k 出「（）」、光标在中间）、`OverlayHarnessTests`（打的还在且只上屏一次、别的框不收、按着的 ⌫ 停、密码框里打了一半的清掉、正在清除的停下并说「没能全部清除」、打好的邮箱地址只记一次、打到一半的回来后不记（控制中心、切到后台再回来、键盘重开都一样）、中途变成密码框的不记、密码点小眼睛显示出来后照样不学（到换文档或键盘重开为止）、App 正在改框里的字时来也不去问框、进后台时词库放开）、testOverlayLife（控制中心和系统弹框各自的调用次序，打的还在）；网址框和表情面板手工（宿主重新激活时键盘重开这个框；模拟器上从右上角往下拉）。

### LC-43 [P1] 鸿蒙：键盘进程刚起来就点框，不闪退
- **前提**：B0，鸿蒙，数据组包（`UAT=1 PASTEBOARD=1`，用带数据组的签名）。
- **操作**：连做 5 遍：把 App 和键盘都停掉（`aa force-stop`），再打开 App，一出来就依次点邮箱框、网址框、「普通文本」框（键盘进程这时才起来，还没找到数据组的目录）；每遍停的时间长短不一。最后在「普通文本」框点 n i h a o 空格。
- **预期**：键盘每次都弹出来，一次也不闪退（`/data/log/faultlog/faultlogger/` 里没有新的 `jscrash-io.github.sraw.youmo-*`）；5 遍里至少有一遍，首先点的邮箱框栏上出现 @qq.com 这些后缀（数据目录找到后给新进程的第一个框补上）；框里是「你好」。App 页还没画出、某一遍点不到框时，那一遍算又一次尝试，不算这条阻塞。

### LC-44 [P1] 从别的输入法切回来，键盘一出来就是乱序17，不先闪 26 键
- **前提**：B0；**输入法** 里加了双拼，**双拼方案** 选「乱序17」，在输入法列表里把双拼拖到第一个（输入法重新起来时从第一个开始）。
- **操作**：在测试页的「普通文本」框用双拼；切到另一个输入法（如 Gboard），结束幽默的进程（`adb shell am kill <包名>`），切回幽默，同时录屏，逐帧看键盘出来的那几帧。
- **预期**：键盘出来的第一帧就是乱序17（HP、Sh、Zh……），空格上写「双拼」；不先出 26 键、空格上写「（不可用）」再变（修好前引擎还没报输入法时先画占位的 26 键）。引擎起来以后（`input method now`，2026-12-12 在 API 36 模拟器上从 HostDaemon start 起约 0.5 s）照旧，键盘不重画成别的样子；这期间按的键照旧等引擎起来再打。
- **JVM**：`StartInputMethodUatTest.luan17IsDrawnFromTheFirstFrame`（引擎没报之前键盘照记下的输入法和双拼方案画乱序17，引擎重放的占位不换掉它，引擎报了同一个后键盘不变）；设备上留作冒烟（录屏看第一帧）。

### LC-45 [P1] 九键：从别的输入法切回来，第一帧就是九键
- **前提**：B0-九键。
- **操作**：同 LC-44：切到别的输入法，结束幽默的进程，切回来，看键盘出来的第一帧。
- **预期**：第一帧就是九键，空格上写「拼音」，不先出 26 键。
- **JVM**：`StartInputMethodUatTest.theNineKeysAreDrawnFromTheFirstFrame`；设备上不跑（和 LC-44 同一条路，只是记下的输入法不同）。

### LC-46 [P1] 码表（五笔）：从别的输入法切回来，第一帧就是五笔的键盘
- **前提**：B0；加了五笔并拖到输入法列表的第一个。
- **操作**：同 LC-44。
- **预期**：第一帧就是五笔的键盘，空格上写「五笔」，不先出拼音或占位的 26 键；引擎报了五笔以后键盘不变。
- **JVM**：`StartInputMethodUatTest.aTablesKeysAreDrawnFromTheFirstFrame`；设备上不跑。

### LC-47 [P2] 键盘开着把手机倒过来转 180°：键盘不重建，打了一半的拼音还在
- **前提**：B0，系统开着自动旋转（含倒转），拼音 26 键。
- **操作**：先把手机转成横屏，重新点「普通文本」框；点 n i h，再把手机从横屏这一边直接转到另一边（180°）。
- **预期**：键盘不闪、不重新出来，栏上还是 ni h 和候选；logcat 里没有 `onConfigurationChanged diff=…: resized`。
- **JVM**：`FoldableUatTest.turnedOverTheKeyboardAndTheCodeStay`（反射设 `Configuration.windowConfiguration` 的旋转，只有隐藏的窗口配置位变化：视图不重建、栏上还是 ni h、引擎没收到 focus/reset）；设备上照跑，看键盘不闪。

### LC-48 [P1] 鸿蒙：聊天框发送后接着打，码行有字时回车上屏字母、不发送
- **前提**：B0，鸿蒙；输入测试台（uat/TESTBED-harmony.md）的「聊天」页。
- **操作**：在 chat_clear 打 nihao 空格、回车；打 women，回车；再回车。chat_delete（应用用 `deleteText()` 清空）、chat_area（多行框）各照做一遍。
- **预期**：第一次回车发出「你好」，框清空，键盘不收；women 那次回车把 `women` 上屏，不发送（同安卓：码行有字时回车上屏字母）；再回车发出「women」，框清空。三个框一样。（ArkUI 单行框回车默认结束编辑、收键盘，聊天应用要 `keepEditableState()`：不这样做的框发完键盘就收了，接着打的字不进任何框，这是应用的事。）

### LC-49 [P1] 鸿蒙：框失焦时码行的拼音清掉，焦点回来接着打
- **前提**：B0，鸿蒙；输入测试台「应用行为」页的 refocus 框。
- **操作**：点 refocus 框，点 n i（不上屏）；点「失焦 2 秒再聚焦」，等它回来；点 h a o 空格。
- **预期**：失焦时码行和候选清掉，框里不留 `ni`（同安卓，docs/pinyin.md）；焦点回来后键盘还在，最后框里是「好」。

### LC-50 [P1] 鸿蒙：回车是「下一项」的框，应用把焦点给下一个框，键盘留着
- **前提**：B0，鸿蒙；输入测试台「回车动作」页。
- **操作**：点 ime_next，打 nihao 空格，点回车；打 women 空格。再开一次这页，点 ime_next，打 nihao 不上屏，点回车。
- **预期**：回车记一次动作 Next（5），应用 `requestFocus` 到 ime_previous，键盘不收，「我们」进 ime_previous；码行有字时回车把 `nihao` 上屏到 ime_next、不触发动作（ArkUI 自己不挪焦点，只结束编辑：焦点去哪是应用定的）。

### LC-51 [P1] 鸿蒙：对话框和半模态弹层里的框照样打中文
- **前提**：B0，鸿蒙；输入测试台「应用行为」页。
- **操作**：点「对话框」，点里面的框，打 nihao 空格；关掉，点「半模态」，点里面的框，打 nihao 空格。
- **预期**：两个框里都是「你好」，键盘在弹层下面，不挡框。

### LC-52 [P1] 从键盘上打开 App 的页面被系统拦下：键盘上方说出来
- **前提**：B0。
- **操作**：展开工具栏点 **⋯**，依次点 **主题**、**输入法设置**、**按键**，每次回到输入框再点下一个；App 没有页面开着（从最近任务里划掉，键盘还在用）、已经有页面开着的各一次。再让系统拦下新页面（模拟器：把测试页固定在屏幕上，`am task lock <taskId>`，系统不打开、也不报错；真机：小米、OPPO、vivo 上不允许「后台弹出界面」），三个再各点一次；解除后再点 **主题**。没导入文字包时（拦着）点键盘上的「需要导入文字包」。设了锁屏密码的真机：锁屏上回复消息时点 **主题**。
- **预期**：没拦时页面照常打开，键盘上方始终什么都不说。拦下时约 1.5 秒后键盘上方提示「页面没有打开，可能被系统拦下了。可以从桌面点幽默输入法的图标打开」，6 秒左右自己消失，接着打字也不消失，点一下就收；小米、OPPO、vivo 上后面还写「或在系统设置里给它允许「后台弹出界面」」，别的手机不提权限；连着点几次只有一条。解除后又照常打开、不提示。没导入文字包时同样提示。分享剪贴板、打开系统的输入法设置不等、不提示被拦。锁屏上不打开页面，马上提示「手机解锁后才能打开页面」，输入框还在。
- **JVM**：`PageNotOpenedUatTest`（每个打开 App 页面的入口、页面打开了、已经开着、收键盘、报错各说各的、分享和系统设置、息屏、锁屏、小米的说法、没有文字包时）；判断另由 ime-core `PageOpeningTest`；设备上照跑：系统真的拦下页面。

### LC-53 [P1] 鸿蒙：系统拒绝从键盘上打开 App 的页面时，键盘上方说出来
- **前提**：B0，鸿蒙。
- **操作**：工具栏 **⋯** 里点 **主题**，系统拒绝打开；再点一次，这次系统打开了。
- **预期**：拒绝时键盘上方提示「页面没有打开，可以从桌面点幽默输入法的图标」，没有按钮，3 秒左右自己消失；打开了就不提示。
- **自动**：`harness/Typing.test.ets` 的 `aPageTheSystemRefusesIsSaidAboveTheKeys`（拒绝是测试里给的；`harmony/tools/harness.sh`）。

### LC-54 [P1] 按着键时 App 重启同一个输入框：键照打，换到别的框就不打
- **前提**：B0；**长按延迟** 选「长（0.45 秒）」，切到英文；输入测试台 `behavior` 页。
- **操作**：
  1. 点 `restart_target` 框，按住 q 不松手，另一只手马上点它下面的 `restartInput` 按钮，再松开 q，都在 0.45 秒以内（长按的字符出来了就不算，重来一遍）。
  2. 再按住 q，另一只手马上点别的输入框，再松开 q。
  3. 回到 `restart_target` 框打二十来个字母，按住 ⌫，删着的时候另一只手点 `restartInput`，再等一下松手。
- **预期**：1：q 打出一次，不丢也不重。2：两个框里都没有多出 q。3：点了按钮以后还接着删，松手才停。
- **JVM**：`FieldRestartTouchUatTest.aKeyHeldIsTypedAfterItsFieldsRestartAndNotInAnotherField`（1、2）、`FieldRestartTouchUatTest.aBackspaceHeldGoesOnDeletingAfterItsFieldsRestartAndStopsOnItsLift`（3）；笔画筛选、九键上等着的点按见 KB-101、T9-101。
- **鸿蒙**：`harness/Field.test.ets` 的 `aKeyHeldGoesOnInItsFieldStartedAgainAndInNoOther`、`aLetterHeldIsTypedOnceItsFieldStartedAgain`、`whatIsHalfWrittenStaysInItsFieldStartedAgain`；鸿蒙不给框的编号，同一个框按应用、窗口、声明和框里的字、光标认，拿不准就当成别的框。

### LC-60 [P1] 鸿蒙：输入框收了字却没写进去，字留在键盘上，点一下写进去
- **前提**：B0，鸿蒙；一个收下写入却不照办的框（系统浏览器里转屏时的网页框最容易碰到，造不出记为阻塞）。
- **操作**：打两个词上屏，看键盘上方；点一下框，再点键盘上方那一行。另在普通框、微信、备忘录、浏览器里连着快打几句，发送几次。
- **预期**：框里没有字时，编码行写着「没写进去：……，点一下输入框」（两个词按顺序都在）；框恢复后点它，写在光标处，只写一次，这一行消失；还没恢复时点它，字照旧留着。框只是慢：字晚到了，这一行自己消失，不会多一份。候选、手写、剪贴板、快速输入、符号、表情上屏的都一样。换到别的框、收起键盘后不再留；密码框里不检查（鸿蒙认不出无痕的框，那里照样检查）。照常收字的框、发送后清空的框里不出现这一行；快打的字全进去了、转眼又发送（键盘的发送键、应用自己的发送按钮、实体键盘的回车都试）、挪光标或删字的也不出现，之后点什么都不会多出一份。应用卡住读不出时点那一行，不写也不排队，等它能读了再点才写一次。
- **自动**：`harness/Typing.test.ets` 的 `whatAFieldDoesNotTakeIsKeptAndPutInOnce`、`aThrowThatWentInIsNotOfferedAfterMoreIsTyped`、`aBoxSentByItsOwnButtonOffersNothing`、`twoPiecesTakenLateGoOneAtATime`、`aFieldThatCannotBeReadIsGivenNoCopies`、`aFieldHeldUpThatTakesItLateHasItOnce`、`whatIsKeptGoesWithItsFieldAndIsNoneInAPassword`（`harmony/tools/harness.sh`）；规则见 Rust `unwritten::tests`。

### LC-68 [P1] iOS、鸿蒙：打着拼音时从 ⋯ 换键盘，拼音清掉、不进输入框
- **前提**：iPhone 或鸿蒙，拼音 26 键，光标在空的框里。
- **操作**：
  1. 打 ni，点 **⋯ → 切键盘**，点打着勾的 **全键盘**；
  2. 再点 **⋯ → 切键盘 → 九键**；
  3. 在九键上点 6、4，再换回 **全键盘**；
  4. 打 ni，换成 **18 键**，再换回来；
  5. 打开快速输入打 zq，换成 **九键**；
  6. 换回 **全键盘**，打 nihao，点空格。
- **预期**：第 1 步 ni 还在编码行。第 2–5 步每次换完，编码行、候选栏都空着，框里没有字母（安卓是同一条规矩，见 LC-14）。最后框里是「你好」。
- **iOS**：TypingHarnessTests.testAnotherKeyboardPickedOverTypedText、testPanelButtonsOverTypedText。
- **鸿蒙**：`KeyboardActs/anotherKeyboardPickedLeavesNothingBehind`（英文打了一半的词留在框里）。

### LC-80 [P0] 鸿蒙：打拼音时转屏
- **前提**：鸿蒙，B0；点 n i h a o，还没上屏。
- **操作**：转成横屏，看键盘；点空格；转回竖屏，打 women 空格。
- **预期**：转前转后框里都是空的，拼音和候选还在，键盘没收起；横屏的键盘分成左右两半（见 LS-01）；空格后是「你好」，转回来接着打出「你好我们」。

### LC-81 [P0] 鸿蒙：键盘被系统杀掉后，学到的词、键盘上刚改的设置都还在
- **前提**：鸿蒙，B0。
- **操作**：shi 的第三个候选连选三次；停掉 App 和键盘（`aa force-stop`），再点框，打 shi 看候选，打 nihao 空格；**⋯** 里点成繁体、英文标点，一秒内再停掉；点框，打 guojia 空格、逗号，看 **⋯**。
- **预期**：两次键盘都重新弹出；选过的字还排在前面；「你好」；刚改的也存下了：框里「國家,」（英文逗号），**⋯** 里还是繁体、英文标点。
