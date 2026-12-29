# 11 快速输入、Unicode 输入

区域代号 `QU`。

### QU-01 [P0] 长按"符"进入快速输入
- **前提**：B0。
- **操作**：长按 **符**。
- **预期**：候选栏上显示"快速输入："，等着打关键词。手机是英文、App 的 **界面语言** 选了简体中文时也一样（Android 12 及以下另走一条路）。
- **JVM**：`AppLanguageUatTest.whatTheAppSaysOutsideAPageIsInTheLanguagePicked`（Android 10：英文手机选中文）、`BarUatTest.holdingTheSymbolsKeyOpensQuickInput`（真宿主：长按「符」出快速输入的提示）和 `HostReplayUatTest.theQuickInputPromptIsInTheDevicesLanguage`（栏上是「快速输入: 」）；设备上留作冒烟（真引擎的快速输入模式）。

### QU-02 [P1] [共用] 情绪词出颜文字
- **前提**：B0，长按 **符** 进入快速输入。
- **操作**：点 y a w n，点空格。
- **预期**：打字时候选里是颜文字（例如 (￣□￣)）；空格后框里是第一个颜文字。
- **JVM**：`HostCasesUatTest.aMoodWordGivesKaomoji`（yawn 第一个是颜文字，空格上屏它）；设备上不跑。

### QU-03 [P1] [共用] :表情名: 出 emoji
- **前提**：B0，进入快速输入。
- **操作**：打 `:smile:`（冒号从长按 x 键或符号面板以外的键角打出：x 的键角是 `:`，向上滑 x），点空格。
- **预期**：框里是「😄」。
- **JVM**：`HostCasesUatTest.anEmojiByItsName`（:smile: 空格得「😄」）；设备上不跑。

### QU-04 [P1] [共用] \LaTeX 名出符号
- **前提**：B0，进入快速输入。
- **操作**：打 `\alpha`（`\` 是 m 的键角，打中文时显示为「、」，在快速输入里打出的是 `\`），看候选。
- **预期**：候选里有「α」。
- **JVM**：`HostCasesUatTest.aLatexNameGivesItsSymbol`（\alpha 候选有「α」）；设备上不跑。

### QU-05 [P1] 退格删到头退出快速输入
- **前提**：B0，进入快速输入，打了 y a。
- **操作**：点 ⌫ 三次。
- **预期**：删光后退出快速输入，栏上回到工具栏；接着打 n i 是普通拼音。
- **JVM**：`HostCasesUatTest.backspacingQuickInputEmptyLeavesIt`（退格三下后栏上没有快速输入提示，ni 是普通拼音）；设备上不跑。

### QU-06 [P1] 长按 123 进入 Unicode 输入，按名字找字符
- **前提**：B0。
- **操作**：长按 **123**；点 d e g r e e。清空，切到英文再做一遍。
- **预期**：栏上显示"Unicode："，打字前候选区是空的；打完候选里有「°」。点它，框里是「°」。英文下也一样：打的字母只在栏上，点候选以前框里什么都没有。
- **JVM**：`HostCasesUatTest.unicodeByName`（栏上「Unicode」，degree 候选有「°」，点它上屏）；设备上不跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testUnicode（长按 123，打 smile，点第一个候选上屏）、`TypingHarnessTests.testClearOverUnicodeFromEnglish`（从英文长按 123：字母只在栏上，框里什么都没有）。

### QU-07 [P1] 十六进制编码
- **前提**：B0，长按 **123** 进入 Unicode 输入。
- **操作**：打 `U+4F60`（U 用 ⇧ 加 u，+ 是 d 的键角），看候选。
- **预期**：候选里有「你」，旁边的名字是「中日韩统一表意文字-4F60」（不是「…-%X」）。
- **JVM**：`HostCasesUatTest.unicodeByHexCode`（U+4F60 候选有「你」）；名字由 Rust 的 `the_apps_character_names_with_printfs_marks_name_a_character_by_its_code`（ffi，用安卓的 zh-CN 字串）和 typist 的 `unicode_input_finds_a_character_by_its_code_where_there_is_the_data`（iOS、鸿蒙共用的字串）断言；设备上不跑。

### QU-08 [P1] 快速输入不给英文单词
- **前提**：B0，长按 **符** 进入快速输入。
- **操作**：点 h e l l，看候选。
- **预期**：栏上显示"快速输入"；候选里没有 hello、hell 这类英文单词（只有颜文字、emoji 或没有候选）。`:smile:` 和 `\alpha` 照旧见 QU-03、QU-04。
- **JVM**：`PinyinUatTest.quickInputOffersNoEnglishWords`（栏上是快速输入，hell 没有英文单词）；设备上不跑。

### QU-09 [P1] [共用] 14 键上的 Unicode 编码
- **前提**：B0-14键，长按 **123** 进入 Unicode 输入。
- **操作**：打 `4E2D`（14 键没有 ⇧，角标里也没有 +；Unicode 输入不带 `U+` 也认得出编码）：向上划 UI 出 4，点 ER 的左半出 e，向上划 ER 出 2，点 DF 的左半出 d；看候选，点「中」。
- **预期**：候选里有「中」，点了框里是「中」；编码里和框里都没有私用区的字（键盘内部的码）。
- **JVM**：`Keys14UatTest.unicodeOnTheFourteenKeysTakesTheCodeFromCornersAndHalves`（4E2D 出中、上屏，编码里没有私用区字符）；设备上不跑。

### QU-10 [P1] 快速输入列出自己的条目
- **前提**：设置 → 词库与短语 → 快速输入里存了 `gh` → 一个网址、`addr` → 两行地址。
- **操作**：长按「符」，什么都不打；点 addr；再长按「符」。
- **预期**：栏上依次是两条的开头（多行的带 ⏎），最后是「＋添加」，没有高亮；点了整段两行原样上屏；再进时 addr 排第一。
- **JVM**：`QuickPhraseUatTest.nothingTypedListsMineInOrderOfUseThenAdd`。

### QU-11 [P1] [共用] 九键 / 14 键按键找关键词
- **前提**：同 QU-10，B0-九键。
- **操作**：长按「符」，打 4、4。
- **预期**：编码显示 44，候选里先是 gh 的网址，再是内置的 hi 的颜文字；空格上屏网址。改了九键字母后按新字母找。
- **JVM**：`QuickPhraseUatTest.theNineAndTheFourteenKeysFindAKeyByItsLetters`。

### QU-12 [P2] 九键长按「符」进快速输入；手写开着时快速输入里照打
- **前提**：同 QU-10；九键用 B0-九键，手写用 B0-手写，注音九键用 B0-注音九键，大千用 B0-注音全键盘，注音两种先在 **按键 → 按键字符和快捷键** 里给一个键设上「快速输入」快捷键。
- **操作**：九键上长按「符」；手写开着时长按「符」进快速输入，点几个字母，退出后写「人」；注音九键、大千上从快捷键（或勾上的工具栏「快速输入」按钮）进快速输入。
- **预期**：进快速输入；手写开着时快速输入里字母不变淡、点了就打，退出后接着写；注音九键、大千时换成全键盘，退出后回到原来的键盘；快速输入时换了输入法，和平时换输入法一样，退出后是新输入法的键盘。
- **JVM**：`NineSceneGesturesTest.eachKeyIsWiredAsCommitted`、`KeyHandwritingUatTest.outOfQuickInputTheLettersAreWrittenOnAgain`；注音两种键盘 `QuickPhraseKeyboardUatTest.theZhuyinKeyboardsLendTheirPlaceToTheFullKeyboard`。

### QU-13 [P1] 密码框里不记顺序
- **前提**：同 QU-10，测试页的「密码」框。
- **操作**：密码框里长按「符」，点第二条。
- **预期**：上屏；下次进来顺序没变。
- **JVM**：`QuickPhraseUatTest.inAPasswordFieldTheOrderIsNotKept`。
- **iOS**：显示出来的密码框：QuickInputHarnessTests 的 testQuickInputAndUnicodeInAPassword。

### QU-14 [P1] [共用] 借手机时不列自己的条目
- **前提**：开「借手机」。
- **操作**：长按「符」，再打 gh。
- **预期**：什么都不打时栏空；打 gh 没有候选；打 hi 有内置的颜文字。
- **JVM**：`QuickPhraseUatTest.withTheHabitsOffNoneOfMineIsShown`。

### QU-15 [P2] 设置页加、改、删、导入导出
- **前提**：同 QU-10，**设置 → 词库与短语 → 快速输入**。
- **操作**：快速输入页里加一条、改它、点开它按「删除」再撤销；再加一条 `zz`，让页面上有三条，点开中间那条按「删除」，再撤销；导出再导入；再导入测试页 `fixtures/fields.html`（不是 `.mb`，一条也读不出；先 `adb push uat/fixtures/fields.html /sdcard/Download/` 放进手机「下载」），再导入一个自己写的 `.mb`，里面两行跳过：一行关键词是 31 个字母（如 `abcdefghijklmnopqrstuvwxyzabcde 内容`），一行关键词后面跟着 31 个汉字（如 `ab` 加 31 个「长」再空格、内容：汉字起的部分读成注释，超过 30 个字）。（关键词里的普通空格做不出无效行：第一个普通空格就是关键词和内容的分界，`a b 内容` 读成关键词 `a`、内容 `b 内容`；关键词里的中文或全角空格也不是：从它起读成注释。）编辑框里关键词打一个汉字。
- **预期**：每一步键盘上马上看得到；重复的拒绝（关键词只差大小写也算）；撤销的那条回到原来的位置（中间那条撤销后仍在中间，长按「符」看栏上也在原来的位置，不跑到末尾）；导入报加了几条、跳过几条重复的（和几条超过 5000 字的）；导入 `fields.html` 立刻提示「这个文件里没有快速输入：每行是关键词、空格、内容」，列表不变；那两行跳过，提示里另说「另跳过 2 条没有关键词或关键词、注释太长的（关键词最多 30 个字符，注释最多 30 个字）」；编辑框里关键词打了汉字，框下马上提示关键词只能是英文字母、数字和符号，点确定不存；自带表的开关关了不弹回，能再打开。导入最多加到 5000 条：列表快满时导入，只加到 5000 条（文件里靠前的先进），提示后面另写「另有 N 条没导入：导入最多加到 5000 条」，不说「不是 .mb 文件」；以前就超过 5000 条的列表不删，只是导入不再加；在编辑框里手动加不受这个限制。
- **JVM**：`QuickPhraseManagerTest`（六项，上限见 `anImportFillsTheListToItsLimitAndCountsTheRest`（满 5000 条后在编辑框里手动加的照常加上）；撤销放回原位并带回使用时间见 `aDeletionUndoneIsPutBackWhereItWasWithItsTimeOfUse`）；`QuickPhraseSettingsUatTest.anEntryAddedChangedFoundAndDeleted`、`aBuiltInTableTurnedOffStaysOffAndTurnsOnAgain`、`theImportToastCountsEveryLineSkipped`（含只超上限时的提示）；关键词只许 ASCII `aKeyIsAsciiANoteAndAFolderAreSavedAndFolderChipsSortThePage`；文件正忙时开关连拨两次不先显示第一次 `aSwitchTurnedTwiceWhileTheFilesAreBusyNeverShowsTheFirstTurn`。

### QU-16 [P0] 条目跟着备份走
- **前提**：同 QU-10，另在快速输入页关掉一张自带表；长按「符」点一次 addr，让它排到 gh 前面（快速输入页不能拖动排序，顺序就是用的先后）。
- **操作**：备份全部，清数据后从备份恢复。
- **预期**：条目、顺序、关掉的内置表都回来。
- **JVM**：`UserDataManagerTest.quickInputsEntriesOrderAndSwitchesRoundTripThroughABackup`。

### QU-20 [P0] 恢复 0.5.1 以前的备份：先警告，自己加的条目没了，关掉的自带表重新打开
- **前提**：要一份 v0.5.0 正式版做的 **备份全部**（装 v0.5.0、点 **备份全部**，再覆盖安装要测的这一版）；同 QU-10 加好 `gh`，在快速输入页关掉一张自带表。
- **操作**：**备份与恢复 → 从备份恢复**，选那份 0.5.0 的备份，读确认框，确认；等应用重启；打开 **设置 → 词库与短语 → 快速输入**；长按「符」。
- **预期**：确认框里写着"0.5.1 以前的备份没有快速输入，自己加的条目会没了，关掉的自带表会重新打开"；重启后快速输入页和键盘上都没有 `gh`，关掉的那张自带表又开着；其余照 PR-10。这一条在发版时手动跑（模拟器脚本没有 0.5.0 的包，做不出这份备份）。

### QU-17 [P2] 候选长按的卡片
- **前提**：同 QU-10，另加一条 `zz`，三条按用的先后是 gh、addr、zz（依次长按「符」点 zz、addr、gh）。
- **操作**：快速输入里长按自己的一条，依次试「复制」「上屏」「编辑」「删除」，删了再点「撤销」；长按一条自带的。再长按「符」，长按中间的 addr 点「删除」再点「撤销」，看栏，再到快速输入页看。最后在快速输入页再加几条，让什么都不打时栏上的条目够两页、右边那页至少两条；长按「符」，翻到右边那页，长按这一页上的一条点「删除」。再到快速输入页删几条，让右边那页除「＋添加」外只剩一条；长按「符」，翻到右边那页，长按那唯一的一条点「删除」。最后加六条按键都是 k 的，长按「符」打 k，翻到右边那页（只有一条），长按它点「删除」。
- **预期**：自己的有上屏、复制、编辑、删除，复制的是整段；删了同一菜单里出「已删除」「撤销」，候选栏马上少了这条，撤销后回来；自带的只有上屏、复制。addr 撤销后回到原来的位置：栏上仍是 gh、addr、zz，快速输入页也是这个顺序（不跑到末尾）。在右边那页（还剩别的条目）删了一条后栏仍停在那一页，不跳回第一页；什么都不打时删了右边那页唯一的一条，栏仍在那一页，只剩「＋添加」；打了 k 时删了右边那页唯一的一条，栏退到前一页（现在的最后一页），亮着这一页的最后一条。
- **JVM**：`QuickPhraseKeyboardUatTest.aCandidatesCardCommitsCopiesEditsDeletesAndUndoes`；列表马上刷新 Rust `refreshed_after_a_reload_the_list_is_the_new_books`（停在哪一页、亮哪一条：Rust `refreshed_after_a_deletion_the_list_stays_on_its_page_or_its_new_last`）；撤销放回原位并带回使用时间 `QuickPhraseManagerTest.aDeletionUndoneIsPutBackWhereItWasWithItsTimeOfUse`。

### QU-18 [P2] 剪贴板「存为快速输入」
- **前提**：同 QU-10；剪贴板里有一条普通文字、一条超过 5000 字的（在测试页「普通文本」框里粘贴或打出超过 5000 字的一段，全选后复制）、一条标为敏感的（放法同 PR-08 的前提）。
- **操作**：剪贴板里长按一条普通的，选「存为快速输入」；再长按一条超过 5000 字的、一条密码。
- **预期**：普通的打开快速输入页的编辑框，内容已填好；超长的提示存不成、不打开页面；密码那条没有这一项。
- **JVM**：`QuickPhraseKeyboardUatTest.theClipboardSavesAnEntryAsQuickInputButNotAPasswordNorOneTooLong`。

### QU-19 [P2] 编辑框不丢字、不截字
- **前提**：同 QU-10，快速输入页点 **添加** 打开编辑框。
- **操作**：编辑框里打几个字后转屏（或切深色）；再按返回；粘一段超过 5000 字的内容点确定。
- **预期**：转屏后编辑框还在、字还在；按返回先问要不要放弃；超长的提示「内容最多 5000 字」，不截掉、不保存。
- **JVM**：`QuickPhraseSettingsUatTest.theEditorAndWhatWasTypedOutliveTheActivityMadeAnew`、`aContentTooLongIsToldAtOkAndNeverCut`、`theKeyboardAskingAgainOverAChangedEditorAsksFirst`。

### QU-21 [P2] 编辑框改了没存时，键盘又要打开快速输入页：先问
- **前提**：同 QU-10，快速输入页点 **添加**，在编辑框里打几个字，不点确定，回到测试页（编辑框留在后台）；剪贴板里有一条普通文字。
- **操作**：剪贴板里长按那条，选「存为快速输入」；在问话里选继续编辑；再回测试页做一次，这次选「放弃」。
- **预期**：两次都先问「放弃这次的修改？」；选继续编辑时编辑框还是原来打的字；选放弃时打开的编辑框内容是剪贴板那条。
- **JVM**：`QuickPhraseSettingsUatTest.theKeyboardAskingAgainOverAChangedEditorAsksFirst`；编辑框还没恢复出来时键盘就来问，等它显示出来再问 `theKeyboardAskingBeforeARestoredEditorIsShownAsksOverItOnceItIs`；应用进程被杀后恢复的编辑框见 QU-24。

### QU-24 [P2] 编辑框改了没存、应用进程被杀后，键盘又要打开快速输入页：也先问
- **前提**：同 QU-21 的前提（编辑框里打了几个字没点确定，回到测试页）；剪贴板里有一条普通文字。
- **操作**：先在系统里切到别的输入法（设置页和键盘在同一个进程，当前输入法的进程 `am kill` 杀不掉），再 `adb shell am kill <包名>` 杀掉在后台的应用进程（或打开开发者选项「不保留活动」代替这一步）；切回本输入法；剪贴板里长按那条，选「存为快速输入」；在问话里选继续编辑。
- **预期**：恢复出来的编辑框照样先问「放弃这次的修改？」，不直接换成剪贴板那条；选继续编辑后编辑框里还是原来打的字。
- **JVM**：没有（进程被杀后系统恢复界面要真设备）；模拟器或真机上手工跑。

### QU-22 [P2] 实体键盘：快速输入什么都不打时空格上屏亮着的条目，没亮就打空格
- **前提**：同 QU-10，B0-实体。
- **操作**：按 **Super + `** 进快速输入，什么都不打，按 Tab 让第一条亮起，记下它是哪条，按空格；再按 **Super + `**，直接按空格。设备上不跑 Super + `：Android 不把 Win / ⌘ 组合键交给输入法（HK-37）；设备上让软键盘显示着，长按「符」进快速输入，其余照上面用实体键盘按；第二次先点小窗上的键盘图标让屏幕键盘回来（HK-03），再长按「符」。
- **预期**：Tab 后栏上第一条亮起（跑过 QU-10 等用例后第一条不一定是 gh，按用的先后排）；第一次框里多了亮着的那条的内容；第二次退出快速输入，框里多一个空格。
- **JVM**：`QuickPhraseUatTest.aSpaceWithNothingTypedTakesTheEntryLitElseIsASpace`。

### QU-23 [P2] [共用] 繁体输出时自己加的条目原样上屏
- **前提**：同 QU-10，另加一条 `fp` → 「发票」；状态面板切到 **繁体**。
- **操作**：长按「符」，打 f p，看候选，点它。
- **预期**：候选显示「发票」（不是「發票」），上屏的也是「发票」；自己的条目不学、不联想。内置表里出中文的条目照常转成繁体（现在的内置表没有这样的条目，只在 JVM 上查）。
- **JVM**：`QuickPhraseUatTest.underTraditionalOutputMineGoesInAsItIs`。

### QU-25 [P1] 快速输入的注释：同一个关键词的几条靠注释区分
- **前提**：B0；快速输入的条目是旧版写的 `#wz百度 www.baidu.com`、`#wz新浪 www.sina.com.cn`（设备上直接放进 `mine.mb`，等于从 0.5.x 升级上来）。
- **操作**：长按「符」，什么都不打，看候选栏，点栏右边的展开；点 www.sina.com.cn 那条。在设置页里另加一条：关键词 `gh`、注释「代码」、内容 https://github.com；长按「符」打 `gh`。
- **预期**：候选是 www.baidu.com、www.sina.com.cn 两条（带注释的候选宽，栏上可能只放得下第一条，展开看全），旁边的小字分别是「百度」「新浪」（不是 `#wz百度`）；点了框里是 www.sina.com.cn。打 `#wz` 两条都列出、旁边是注释；打 `gh` 那条旁边是「代码」。注释不参与查找：打「百」什么也找不到。没写注释的条目旁边照旧是关键词。
- **JVM**：`QuickPhraseSettingsUatTest.aKeyIsAsciiANoteAndAFolderAreSavedAndFolderChipsSortThePage`（编辑框存注释）、栏上第一个候选在什么都不打（没有空格会上屏的那个）时也不截 `HorizontalCandidateViewAdapterTest.theBarsFirstIsWholeWhenNoneIsWhatSpaceCommits`；设备上冒烟（旧文件读成注释、栏上显示、点了上屏）。

### QU-26 [P2] 快速输入的目录：分类管理，不影响打字
- **前提**：同 QU-10，**设置 → 词库与短语 → 快速输入**。
- **操作**：点目录条上的「＋目录」建「网址」；在「网址」里点 ＋ 加 `#wz` 注释「百度」→ www.baidu.com；点「未分类」「全部」；点开这条在编辑框里点「目录：网址」改成未分类；再建一个空目录；点「网址」，长按它改名，先试「空的」「全部」「未分类」「待补关键词」，再改成「站点」；在「站点」里删一条再撤销；再长按「删除目录」；导出看文件。长按「符」看栏上。
- **预期**：新建的目录马上被选中，在它里面加的条目就放进它；点哪个目录只列它里面的，「全部」里每行右边小字写目录名；改名成已有的目录名或「全部」「未分类」「待补关键词」时框下提示、不改；改名后条目跟着走，页面仍停在改了名的「站点」上（它是选中的那个），不跳回「全部」；目录里删了再撤销，回到原来的目录；删目录前确认框说里面几条移到「未分类」，删后条目都在、目录没了；空目录也留着（导出文件里有 `【目录】名字` 一行）。键盘上的顺序和查找跟目录无关（照旧按用过的先后），挪目录不丢使用顺序。
- **JVM**：`QuickPhraseManagerTest.foldersAreMadeRenamedAndDeletedWithNoEntryLostAndAMoveKeepsItsTime`、`QuickPhraseSettingsUatTest.aKeyIsAsciiANoteAndAFolderAreSavedAndFolderChipsSortThePage`、正在看的目录改名后仍停在它上 `QuickPhraseSettingsUatTest.aFolderRenamedWhileShownStaysShown`、`QuickPhraseFilesTest.version2RoundTripsNotesFoldersEmptyFoldersAndKeylessOnes`、`version2ReadsCrLfLinesABomAndBarsOrFolderMarksInsideContent`；撤销放回已删掉的目录（目录重建）`QuickPhraseManagerTest.aDeletionUndoneAfterItsFolderWentPutsItBackIntoTheFolderMadeAgain`；改名撞名、叫「全部」「未分类」、目录里删了再撤销、键盘上拿着挪目录前的条目点「编辑」`QuickPhraseSettingsUatTest.aFolderNameTakenIsToldAndADeletionUndoneAndAKeyboardsEditKeepTheFolder`；设备上不跑。

### QU-27 [P0] 升级、旧备份、旧 `.mb`：关键词里的中文转成注释，转不出关键词的列出待补
- **前提**：0.5.x 存过 `#wz百度 www.baidu.com`、`#wz新浪 www.sina.com.cn`、`地址 北京市海淀区`（关键词开头就是中文），用过其中几条。
- **操作**：装新版覆盖升级（或在新版里恢复 0.5.x 的备份，或导入 0.5.x 导出的 / 电脑上 fcitx5 的 `.mb`）；打开快速输入页；点「待补关键词」，点开「地址」那条补关键词 `dz`；导出。
- **预期**：`#wz百度` 变成关键词 `#wz`、注释「百度」，`#wz新浪` 同理，一条不少；用过的先后不变。`地址` 那条还在：关键词空、注释「地址」，页面上方提示「有 1 条没有关键词……」，目录条里有「待补关键词 (1)」，行上写「（没有关键词）」；键盘上什么都不打时照样列出、点了上屏，按关键词找不到。补上 `dz` 后提示和「待补关键词」消失。导入时提示另说「其中 N 条没有英文关键词……」。文件在下一次改动时写成新格式（第一行 `#youmo-quickphrase-v2`），电脑上的 fcitx5 照样读得懂（关键词 `#wz｜百度`）。装回 0.5.x 改过一条再升级回来，注释不会多出 `｜`。
- **JVM**：`QuickPhraseFilesTest.aFileOfBeforeHasItsKeysSplitFromTheFirstCharacterNotAsciiOnAndNoneLost`、`QuickPhraseManagerTest.filesOfBeforeAreReadConvertedAndWrittenAnewAtTheNextChange`、`QuickPhraseManagerTest.anImportOfBeforeOrAComputersIsConvertedIntoItsFoldersKeylessOnesCounted`、`QuickPhraseSettingsUatTest.aFileOfBeforeIsConvertedAndItsKeylessOnesAreListedToBeGivenAKey`、`UserDataManagerTest.quickInputOfABackupOfBeforeIsReadConvertedAndOneOfNowKeepsItsFolders`；装回 0.5.x 改过再升级回来不多出 `｜` 见 Rust `a_file_of_now_a_build_before_wrote_again_reads_as_it_was_meant_not_with_bars_piled_up`；0.5.x 的关键词就是一个 `｜` 的条目留着、注释是「｜」见 Rust `a_key_that_was_a_bar_alone_is_kept_as_its_note_and_one_with_neither_is_no_entry`；5000 字上限和重复见 Rust `version2_keeps_the_content_limit_and_each_entry_once`；设备上的读法见 QU-25。

### QU-28 [P2] [共用] 笔画键盘的 0 在快速输入和 Unicode 里打出 0
- **前提**：B0-笔画（见 [10-tables.md](10-tables.md#笔画)）。
- **操作**：长按 **符** 进入快速输入，点右列的 **0**；退出后长按 **123** 进入 Unicode 输入，点 **0**。
- **预期**：两处都和九键的 0 一样：0 进入正在打的编码（栏上「快速输入：0」「Unicode：0」），不是什么都不打。
- **JVM**：`QuickPhraseUatTest.strokesZeroIsZeroInQuickInputAndUnicode`；设备上不跑。

### QU-29 [P0] 鸿蒙：在 App 里加快速输入，键盘上挑了上屏
- **前提**：B0，鸿蒙。
- **操作**：App 的 **设置 → 快速输入**，点 **＋**，关键词 `dz`，内容 `addr-1`，确定；再加一条 `ml`、`mail-2`。回到「多行」框，点栏上的 **› → ⋯ → 快速输入**，什么都不打看候选；打 d，点 `addr-1`；再点 **快速输入** 看顺序；点 **＋添加**。回 **设置 → 快速输入**，点第一条，注释写 `note3`，确定；重新进这页，点第一条，再点 **删除**。
- **预期**：什么都不打时两条都在，后加的 `mail-2` 在前；打 d 只剩关键词 d 开头的，`addr-1` 在最前，点了上屏，框里只有它；再打开时刚用过的 `addr-1` 在最前；**＋添加** 打开 App 的「新加快速输入」。重新进来注释还是 `note3`；删除后只剩一条。

### QU-30 [P1] 鸿蒙：快速输入里数字键盘的数字进关键词，不把没挑的短语上屏
- **前提**：B0，鸿蒙；快速输入里有 `dz`（内容 `addr-1`）和 `dz9`（内容 `work-9`）。
- **操作**：在「多行」框点 **› → ⋯ → 快速输入**，打 d z，点 **123**，点 **9**；点 `work-9`。点数字键盘的返回键，再点 **快速输入**，打 d z，点 **123**，点左列的 **-**。
- **预期**：点 9 后框里还是空的，码行是 dz9，候选里有 `work-9`；点了只上屏 `work-9`。点 - 后框里还是只有 `work-9`，码行是 dz-。（候选够多时数字是挑第几个，和安卓一样。）

### QU-301 [P1] 鸿蒙：长按 123 进入 Unicode 输入，长按「符」打开快速输入
- **前提**：B0，鸿蒙；快速输入里有 `dz`（内容 `addr-1`）。
- **操作**：在「多行」框长按 **123**，打 degree，点「°」；长按 **符**，打 d z，点 `addr-1`。
- **预期**：长按 123 不打开数字键盘，进了 Unicode 输入，打 degree 后候选里有「°」，点了上屏；长按「符」进快速输入，候选里有 `addr-1`，点了上屏，框里是「°addr-1」。

### QU-31 [P1] 快速输入显示成列表：键盘的位置一条条列出，点一条上屏，← 回到键盘打关键词
- **前提**：B0；快速输入里有 `#wz`（注释「百度」，内容 `www.baidu.com`）和 `#wz`（注释「新浪」，内容 `www.sina.com.cn`）；**设置 → 词库与短语 → 快速输入** 最下面「显示」里打开「列表」。
- **操作**：在「普通文本」框长按「符」，看键盘（截图）；点「新浪」那一行。再长按「符」，点栏左边的 **←**，打 # w z，看栏；点 `www.baidu.com`。到设置里关掉「列表」，再长按「符」。
- **预期**：打开列表后进快速输入，键盘的位置是一条条的列表（像剪贴板面板），栏上写「快速输入」；每行上面一行小字是注释（百度、新浪），下面是内容；最后一行是「＋添加」。点「新浪」那行上屏 `www.sina.com.cn`，回到键盘。点 ← 后回到键盘，列表不再弹出，打 #wz 候选照常在栏上，点了上屏。关掉后长按「符」照旧是候选栏，键盘还在。设置跟着备份走（备份恢复后还是打开的）。
- **JVM**：`QuickPhraseKeyboardUatTest.shownAsAListThePhrasesAreRowsInPlaceOfTheKeysATapCommits`（图 `list`） 和 `quick_list` 的测试（Rust）；设备上冒烟。
- **iOS**：`PanelsUITests.testQuickInput` 末尾（App 的快速输入页打开「列表」`quickList`，进快速输入后有 `quick-list-0`，点了上屏）。
- **鸿蒙**：手工照做（设置 → 快速输入 最下面「列表」；面板里每行 id `quick-list-<序号>`，栏上「返回」`quick-list-back`）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### QU-32 [P0] Unicode 打开时不列剪贴板
- **前提**：B0；在「长文本」框里复制「公园」（剪贴板里最新的一条是它）。
- **操作**：打开输入测试台 `types` 页，分别点普通框 `text`、密码框 `pw_text`、无痕框 `no_learning`，每个框里长按 **123** 打开 Unicode 输入，看栏上和候选区，再点 ⌫ 退出。
- **预期**：三种框里（鸿蒙的密码框、无痕框见下）栏上都是「Unicode：打英文名（arrow）或编码（2192）找字符」，候选区是空的，看不到「公」「园」（0.7.2 安卓上会把剪贴板里的字逐个列出来，密码框、无痕框也列）。
- **JVM**：Rust host 的 `search_opens_with_nothing_listed`、ffi 的 `unicode_input_opens_with_nothing_listed_then_finds_what_is_typed`、typist 的 `unicode_input_finds_a_character_by_its_code_where_there_is_the_data`（iOS、鸿蒙）；剪贴板这条线（`RsModuleInputs.clipboard`、`set_clipboard`、`KotlinHost` 的剪贴板监听）已整条删掉，没有东西能把剪贴板交给 Unicode；设备上照跑。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `PanelsHarness.unicodeOpenListsNothingOfTheClipboard`（普通框）。密码框由系统的键盘管，不经过幽默；无痕的框鸿蒙不告诉输入法，和普通框一样。

### QU-33 [P1] 从数字键盘、符号面板进快速输入：换到字母键盘打关键词
- **前提**：同 QU-10（有 `gh`）；26 键用 B0，九键用 B0-九键，注音九键用 B0-注音九键；工具栏上勾上「快速输入」按钮。
- **操作**：在「普通文本」框点 **123**，长按数字键盘的 **符**（或点工具栏的「快速输入」），看键盘，打 g h；点 **123**，点 **9**；退格删到头退出快速输入，看键盘；点 **返回**，再长按 **符** 进快速输入、退格退出。再点 **123**，长按 **符** 进快速输入，这次不点 123，打 g h 后退格删到头退出，看键盘。从符号面板点工具栏的「快速输入」再做一次。注音九键上只做第一步、点 **返回** 那一步和不点 123 那一步。另在快速输入页打开「列表」，从数字键盘进快速输入，点栏左边的 **←**。
- **预期**：进快速输入后键盘换成当前输入法的字母键盘（26 键是全键盘，九键是九键，注音九键是全键盘），打 g h 找到 gh 的网址；快速输入里点 123 换回数字键盘，点 9 进关键词（栏上 gh9；候选有那么多时数字是挑第几个，点 1 就上屏了第一条）；退出后键盘不动（还是数字键盘）。从字母键盘进的退出后留在字母键盘（注音九键回到注音九键）。从数字键盘进、没点 123 就退出的，留在进来时换上的字母键盘，不回数字键盘（注音九键回到注音九键）；从符号面板进的一样。列表打开时点 ← 回到字母键盘，不是数字键盘。
- **JVM**：`QuickPhraseKeyboardUatTest.fromTheNumberKeyboardQuickInputShowsTheLetters`（26 键、九键、注音九键）、`fromTheNumberKeyboardTheListGoesBackToTheLetters`、`fromAPanelQuickInputShowsTheLetters`（符号面板、表情面板）；设备上冒烟。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testQuickInputFromTheNumberBoardShowsTheLetters（26 键、九键：长按数字键盘的符）、testQuickInputFromTheSymbolsAndItsListGoBackToTheLetters（QuickInputHarnessTests）；注音九键手工照做。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness.quickInputOverThePadShowsTheLetters（数字键盘、符号面板、九键的数字键盘）。

### QU-34 [P1] 快速输入显示成列表：条目在几个目录里时按目录看
- **前提**：B0；快速输入页打开「列表」；条目：`dz`（注释「家里地址」，没放目录）、`hy`（注释「会议」，目录「工作」）、`hh`（注释「哈哈」，目录「聊天」）、`kh`（注释「客户」，目录「工作」），照这个顺序加。
- **操作**：长按「符」，看列表上方；点「工作」，看哪个是选中的样子，点回「全部」再看；点「工作」，再点「会议」那一行；再长按「符」，看选中的是哪个；点「工作」后点「＋添加」，看打开的编辑框，返回。长按「符」，点「工作」，不选条目，直接转成横屏再转回来；到快速输入页关掉「列表」，长按「符」，点栏上的「＋添加」，看编辑框，返回，再打开「列表」。把四条都挪进「工作」后再进一次。
- **预期**：列表上方一排「全部」「未分类」「工作」「聊天」，选中的是「全部」，列出全部四条和「＋添加」；点「工作」后只有「工作」是选中的样子，「全部」不再是，点回「全部」反过来；「工作」里只有「会议」「客户」和「＋添加」（中间隔着的「哈哈」不在）；点「会议」上屏它的内容；再进来又是「全部」。在「工作」里点「＋添加」打开 App 的编辑框，目录已选「工作」（iPhone 上直接存进「工作」，见 QU-331）；转过屏以后从栏上点的「＋添加」，编辑框没有选目录。都在一个目录里时没有这一排。打关键词、候选栏的顺序不变。
- **JVM**：`QuickPhraseKeyboardUatTest.aListOfEntriesInFoldersShowsOneFolderAtATime`（图 `folders`）；Rust `quick_inputs_open_list_is_viewed_by_the_folders_its_entries_are_in`、`quick_inputs_list_in_one_folder_has_none_to_view_it_by`；转屏后不记着目录 `QuickPhraseFolderTest.theViewReplacedUnderAFoldersListForgetsTheFolder`；设备上冒烟。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testTheListIsSeenByFolders、testAListInOneFolderHasNoTabs（QuickInputHarnessTests；`quick-tab-<序号>`，0 是「全部」）；转屏手工照做。
- **鸿蒙**：手工照做（`quick-tab-<序号>`，0 是「全部」），选中的样子每点一次都看：以前点了别的目录「全部」还画成选中。

### QU-330 [P1] iOS：快速输入的列表往下滑，每条都有注释
- **前提**：B0，iOS；快速输入页打开「列表」，存了一百多条，有的写了注释有的没写。
- **操作**：长按「符」，滑到最下面，一路看每行的小字；有目录时点一个目录再看一遍。
- **预期**：每条都有小字：写了注释的是注释，没写的是关键词；不只是前面几条有。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testNotesAllTheWayDown（QuickInputHarnessTests）。

### QU-331 [P1] iOS：「＋添加」存选中的字，没选中就存刚复制的
- **前提**：B0，iOS，开了允许完全访问。
- **操作**：在备忘录里选中一段两行的字，进快速输入点「＋添加」，点提示旁的「撤销」；取消选中，复制别的一段，再点「＋添加」；同一段再点一次；从密码管理器复制一个密码再点；选中上千字再点；清空剪贴板再点；系统问允许粘贴时先不点，再进快速输入，点允许，再点「撤销」；复制超过 1 MB 的字再点；在列表的一个目录里点。关掉允许完全访问再点一次。
- **预期**：存的是选中的原文（换行也在），提示「已存为快速输入：」加开头几个字，撤销后没有这条，框里的字不变；没选中时存刚复制的，系统问允许粘贴时点允许；重复的说「快速输入里已经有这一条」，密码说「敏感内容不存成快速输入」，网页密码框点眼睛显示出来后也这样说，太长的选区说读不全没存，没东西时说先选中或复制；开着的列表里马上有这条，撤销后没了；太大的和系统没允许的，和点「粘贴」说的一样；目录里点的进那个目录。App 的快速输入页「待补关键词」里有它，注释是「键盘上存的」。没开完全访问时说「没开「允许完全访问」，键盘存不了快速输入：在 App 里添加」，什么都没变。
- **iOS**：harness 测试 testAddSavesTheSelectionOrTheCopy、testAddSaysWhatAPasteSays、testAPasswordShownIsNotSaved、testTheListIsSeenByFolders（QuickInputHarnessTests）、testQuickPhrasesSayWhy（FullAccessHarnessTests）；Rust `youmo-kept` 的 `a_text_is_saved_once_and_not_a_secret_or_too_long`；系统的询问真机手工看。

### QU-332 [P1] iOS：长按自己的快速输入能删，删了能撤销
- **前提**：B0，iOS，存了两条快速输入（一条有注释）；开了允许完全访问。
- **操作**：进快速输入，长按一条，看菜单，点「编辑」；再长按点「删除」，看候选和 App 里；3 秒内点「撤销」；再长按点「上屏」；长按「＋添加」。打开「列表」再做一遍。关掉允许完全访问再删一次。
- **预期**：菜单是「上屏」「复制」「编辑」「删除」；编辑提示到 App 里做；删除后马上不在了，提示「已删除」，撤销后回到原处，注释还在；这期间 App 里加的别的条目不丢；「＋添加」没有菜单。没开完全访问时说「没开「允许完全访问」，键盘改不了快速输入：在 App 里删」，条目还在。
- **iOS**：harness 测试 testAnEntryHeldIsDeletedAndPutBack（QuickInputHarnessTests）、testQuickPhrasesSayWhy（FullAccessHarnessTests）。

### QU-302 [P1] 快速输入里点编码行是移光标，不会退出
- **前提**：B0，拼音全键盘，编码行在候选栏上方。
- **操作**：长按「符」进快速输入，打 `gz`；点编码行上 g 和 z 中间，打 `a`。再长按编码行左右滑一下松手。安卓上在输入测试台 `behavior` 页的终端框（`terminal`）里再做一遍：以前的错只在终端框和 iPhone、鸿蒙上有，普通框里看不出来。
- **预期**：点了以后还在快速输入，打 `a` 后编码行是 `gaz`，候选跟着变；长按滑动只移光标，字母都在，没有退出。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testATapOnTheCodeRowMovesTheCursor（QuickInputHarnessTests）。
- **鸿蒙**：手工照做，普通框就行。
- **Rust**：`temp_mode_taps.rs` 的 `a_tap_in_quick_inputs_code_moves_its_cursor_in_any_field`、`host_tests.rs` 的 `a_tap_on_quick_inputs_code_row_moves_its_cursor`；设备上手工跑。

### QU-310 [P1] 鸿蒙：展开候选、快速输入列表里候选旁的小字都在，列表长按有菜单
- **前提**：B0，鸿蒙；**快速输入** 里有 20 条以上，其中两条关键词都是 `#wz`、注释「百度」「新浪」。
- **操作**：1. 进快速输入打 `#wz`，点 ⌄ 展开。2. 换五笔 98，打 `g`，点 ⌄ 展开往下翻。3. 打开快速输入的 **列表**，进快速输入，翻到第 17 条以后；长按一条，点 **编辑**；再长按一条自己的，点 **删除**，再 **撤销**。
- **预期**：1. 展开后两条旁边仍写着「百度」「新浪」。2. 每个候选后面有还要打的编码，长的一整格不叠到旁边。3. 每一条上面都有注释或关键词；长按出菜单（上屏、复制、编辑、删除），和长按候选一样；**编辑** 打开 App 的快速输入页，已经填好这一条；删掉的能撤销（键盘上方「已删除」旁边的 **撤销**，3 秒）。
- **自动**：小字按位置给见 Rust `quick_inputs_notes_are_told_past_the_bars_candidates`；菜单的删除和撤销见 `Boards.test.ets` 的 `quickInputsMenuDeletesAnEntryAndUndoesIt`；画出来的和编辑页在设备上看。

### QU-320 [P0] 鸿蒙：导入旧 `.mb`，关键词里的中文转成注释，转不出关键词的列出待补
- **前提**：鸿蒙，B0；「下载」里有 `.mb`：`#wz百度 www.baidu.com`、`#wz新浪 www.sina.com.cn`、`地址 北京市海淀区`。
- **操作**：**快速输入 → 导入** 选它；键盘上打开快速输入，什么都不打看候选；回页上点「待补关键词 (1)」，点那一条补 `dz`；键盘上快速输入打 dz。
- **预期**：目录条上面写着「有 1 条没有关键词……」；三条都在，关键词 `#wz`、注释「百度」「新浪」，另一条写「（没有关键词）」、注释「地址」；什么都不打时键盘上也列出它；补上后「待补关键词」和上面那句没了，打 dz 第一个是「北京市海淀区」。

### QU-58 [P1] [共用] 快速输入和 Unicode 输入不会同时开着
- **前提**：B0；**长按数字键** 设为 Unicode 输入。
- **操作**：点工具栏的快速输入，不打字，再长按 123 打开 Unicode 输入，打 degree，点「°」；反过来先开 Unicode 输入，再点快速输入，打 dz 选「北京市海淀区」。
- **预期**：后开的一个接管，前一个关掉：打的字、候选和栏上写的是同一个；上屏后回到普通打字，没有另一个还开着。
- **JVM**：`cargo test`：`host/tests/host_core.rs` 的 `quick_input_and_unicode_end_each_other`。

### QU-321 [P2] 快速输入：使用时间没写下，短语照样算存好
- **前提**：存储刚好写不下使用时间的文件。
- **操作**：加一条短语。
- **预期**：提示已存，列表里有它。
- **JVM**：`QuickPhraseManagerTest.aPhraseIsSavedThoughWhenItWasUsedIsNot`；设备上不跑。
- **鸿蒙**：harness `BoardsHarness/aPhraseIsSavedThoughWhenItWasUsedIsNot`。

### QU-340 [P1] 用变量的短语和快速输入：怎么选都打出那一刻的值
- **前提**：B0；自定义短语 `sj` = `$fullhour:$minute:$second`，勾 **使用变量**，排第 1；快速输入 `hy` 内容 `$month月$day日 周会` 勾上，`mb` 内容 `$month` 不勾。
- **操作**：拼音打 `sj`，过几秒按空格；再打一次，过几秒点候选；再打一次，过几秒按句号。然后 **重复上屏**、**撤销**。快速输入里选 `hy` 和 `mb`。
- **预期**：每次打出的都是按下那一刻的时分秒，不是刚列出来时的；重复上屏打的、撤销退掉的就是上次真正打出的那串字。`hy` 打出今天的日期，`mb` 打出 `$month`。长按 `hy` 点 **复制**，粘出来的也是日期，不是 `$month月$day日`。
- **JVM**：`cargo test`：`a_candidate_of_variables_says_and_types_the_moments_value_however_it_is_picked`、`a_phrase_of_variables_is_typed_and_told_as_at_the_pick`、`a_tables_phrase_of_variables_is_typed_as_at_the_pick`；`QuickPhraseKeyboardUatTest.aPhraseOfVariablesIsCopiedAsItIsNow`。
- **鸿蒙**：harness `VariablesHarness/aPickOfVariablesTypesThatMoments`。
- **iOS**：harness 测试 testACandidateKeepsItsRoomAndTypesTheMoments、testAHeldPhraseIsCopiedAsItIsThen。

### QU-341 [P1] 候选栏、快速输入列表里的时间在原位走
- **前提**：QU-340 的短语和条目；快速输入开着「列表」。
- **操作**：打 `sj` 不选，看候选几秒；展开候选再看；点它旁边的候选。打开快速输入的列表，看 `hy` 那一行。
- **预期**：只有那一格的字在变，格子的宽度、旁边候选的位置、次序都不变，点旁边的打出旁边的；列表里写今天的日期，没勾的写 `$month`。
- **JVM**：`VariablesKeptCurrentUatTest.aCandidateTurnsInItsPlace`；Rust `quick_inputs_entry_of_variables_is_listed_and_typed_as_now_and_one_without_the_tick_as_it_is`。
- **鸿蒙**：harness `VariablesHarness/quickInputKeepsItsTickAndFillsIn`。
- **iOS**：harness 测试 testACandidateKeepsItsRoomAndTypesTheMoments、testTheListsRowsTurn。

### QU-342 [P1] 注音、笔画、乱序17 上打开快速输入：换成 26 键打关键词
- **前提**：同 QU-10（有 `gh`）；拼音的键盘分别选注音九键、注音大千；再切到笔画；再切到双拼的乱序17。
- **操作**：每一种键盘上打开快速输入，打 g h，看候选；退格删到头退出，看键盘；再打开快速输入，不打字，换一个输入框，看键盘。
- **预期**：打开后键盘是 26 个字母，打 g h 找到 gh 的网址；退出后、换框后都是原来那种键盘。
- **JVM**：`KeyboardWindowTest.quickInputShowsTheFullKeyboardInPlaceOfOnesWithoutLetters`；Rust `quick_input_is_typed_on_letters`。
- **鸿蒙**：harness `BoardsHarness/quickInputOnKeysWithNoLettersShowsTheTwentySix`。
- **iOS**：harness 测试 testQuickInputOnKeysWithNoLettersShowsTheTwentySix（QuickInputHarnessTests）。
