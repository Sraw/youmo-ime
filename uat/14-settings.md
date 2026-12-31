# 14 设置

区域代号 `ST`。

## 首页

### ST-01 [P0] 首页入口
- **前提**：B0-设置。
- **操作**：看首页。
- **预期**：没有分组标题，一排入口依次是：输入法、通用输入、词库与短语、外观、按键、语音输入、声音与振动、剪贴板与表情、实体键盘、备份与恢复、资源包、界面语言，每项下面一句说明。右上角有 🔍、?、⋮。
- **JVM**：`SettingsUatTest.theHomePage`（十二项和说明、菜单的四项；图）；设备上不跑。
- **iOS**：首页是 输入法、通用输入、词库与短语、外观、布局、按键、声音与振动、剪贴板与表情、备份与恢复、关于：testHomePage。

### ST-02 [P0] 搜索设置并跳过去
- **前提**：B0-设置。
- **操作**：点 🔍，输入「模糊音」，点结果。
- **预期**：结果里有"模糊音"（在"通用输入"下）；点了直接打开通用输入并定位到模糊音那一项。
- **JVM**：`SettingsMenuUatTest.searchingFindsFuzzyPinyinAndGoesThere`（搜「模糊音」结果在通用输入下，点了打开通用输入）；设备上不跑。
- **iOS、鸿蒙**：🔍 在 iPhone App 首页、鸿蒙 **设置** 页的右上角；返回后搜的字和结果都在，不弹键盘。iOS：`testSettingsSearch`；鸿蒙：`SearchHarness/aResultIsTappedLitAndBackAmongTheResults`。

### ST-03 [P1] 使用说明
- **前提**：B0-设置，手机能上网。
- **操作**：点 **?**。
- **预期**：用浏览器打开 GitHub 上的使用说明。
- **JVM**：`SettingsMenuUatTest.helpOpensTheManual`（点 ? 用浏览器打开 GitHub 上的使用说明）；设备上不跑。

## 通用输入

### ST-32 [P1] 输入法页和实体键盘页保存时不改通用输入的设置
- **前提**：B0-设置；**输入法** 里加了双拼。**通用输入** 里勾选 **模糊音** 的 z↔zh，把 **性能档位** 设成低档。
- **操作**：打开 **输入法 → 双拼**，把 **双拼方案** 改成「自然码」；返回，打开 **实体键盘**，把 **每页候选数** 设成 5；返回，打开 **通用输入**；再回测试页打 z o n g g u o。
- **预期**：**双拼方案** 是自然码；通用输入里 z↔zh 仍勾着，性能档位仍是低档（摘要是「低档：只按词频和搭配，最省电」，后面不带本机的档）；打字时候选里有「中国」。
- **JVM**：`SettingsUatTest.anInputMethodsPageAndTheHardwareKeyboardsSavedLeaveTheSharedOptions`（双拼页改方案、实体键盘页每页 5 个，各自存进宿主的 EngineOptions 后方案仍是自然码、z↔zh 仍勾着、档位仍是低档，通用输入页照此显示）、`PinyinUatTest.fuzzyZZh`（:lib:ime-eval:uatTest，真数据：z↔zh 时 zongguo 有「中国」）；设备上不跑。

### ST-253 [P1] 拆字是通用输入里的一个开关，拼音页、双拼页上没有
- **前提**：B0-设置；**输入法** 里加了双拼。
- **操作**：打开 **通用输入**，在"拼音（全拼、双拼、九键）"组里找 **拆字**；打开 **输入法 → 拼音**、**输入法 → 双拼** 各看一遍；在设置首页搜「部件」「生僻字」「U 键」。
- **预期**：**拆字** 在 **中英混输** 下面，默认开，说明写着全键盘全拼按 u、双拼按 ⇧U、九键 14 键 18 键和乱序17 长按带 U 的键选 U，关掉后双拼 U 后的笔画查字也关，最后一行"不适用：注音九键、注音全键盘"；拼音页没有"输入"那一节，两页都没有 **拆字**；三个搜索词都找到通用输入的 **拆字**。
- **JVM**：app `InputMethodSettingsTest.chaiziIsOneSharedSwitchNoUseToZhuyinAlone`（只在通用输入、挨着中英混输、注音不适用）、`InputMethodSettingsTest.theSharedOptionsAreOnTheSharedPageAlone`、`InputMethodSettingsScreenTest.aPageSavesOnlyWhatItShows`、`SettingsUatTest.everyInputMethodsPageAndTheSharedOnes`；设备上不跑。

### ST-254 [P1] 以前在拼音页关掉的拆字，升级后通用输入里仍是关的
- **前提**：0.6.3 里在 **输入法 → 拼音** 关掉了 **拆字**；覆盖装这一版（或恢复那时的备份）。
- **操作**：打开 **通用输入** 看 **拆字**；打开，回测试页打 u n i u n i u n i u；再看 **输入法 → 拼音**、**双拼**。
- **预期**：**拆字** 是关的（存的地方没变，沿用旧值）；打开后 uniuniuniu 出「犇」；拼音页、双拼页上都没有拆字。0.7.0 测试包里双拼页那个单独的开关不再读，下次保存时去掉。
- **JVM**：app `SettingsUatTest.chaiziTurnedOffOnThePinyinPageBeforeStaysOffOnTheSharedPage`；ime-core `EngineOptionsTest.chaiziIsOneSwitchAndTheOldShuangpinOneIsDropped`；设备上不跑。

### ST-33 [P2] 设置页巡检
<!-- learning: U-80 U-93 U-106 U-86 U-28 D7 -->
- **前提**：B0-设置；在 **输入法 → 英文** 里把 **键盘** 选成「九键」；在 **输入法** 里添加双拼、5 个码表（五笔、二笔、仓颉、自然码、五笔拼音）和笔画，各一次。
- **操作**：挨个页面从上往下看：**词库与短语**；**词库与短语 → 用户词库**（点进 **学习备份**，返回点进 **英文词库**；再从 **输入法 → 英文** 的设置点进 **英文词库**）；**通用输入**（点开 **模糊音** 看完取消）；**输入法** 里拼音、英文、双拼、五笔、二笔、仓颉、自然码、五笔拼音、笔画各自那一行右边的齿轮（拼音页点最上面一行）；**实体键盘**；最后回到设置首页。
- **预期**：
  - **词库与短语**：最上面一句说明候选怎么排（"用户词库的词排得靠前，选得越多越靠前；……"）；分组依次是"用户词库"（一行"用户词库"）、"基础词库"（一行"内置词库"，说明"常用词和近几年的新词，随应用更新 · 只读"）、"导入"（"导入词库"）、"短语"（"自定义短语"）；没有"新词"分组。
  - **用户词库**：页顶两个开关 **用我的输入习惯**（开）、**自动备份**（开）；页里有 **清空学到的**、**学习备份**（点进去是 **从备份恢复**、**另存一份到看得见的文件夹**、**退回恢复前**）、**英文词库**（和 **输入法 → 英文 → 英文词库** 是同一页）、**导出**。
  - **通用输入**：三个分组依次是"所有输入法""中文输入法""拼音（全拼、双拼、九键）"；**表情候选** 和"中文输入法"组里的 **自带的日期时间** 的说明写着手写写的字没有（没有"不适用"那一句），**在键上划** 下面显示选了哪个（默认"关"）和「不适用：笔画。」，选了笔画/声调筛选时 **筛选灵敏度** 和 **只从没有下滑命令的键起笔** 的说明最后也是这一句；"所有输入法"后面是"手写"一组（**停笔多久算写完一个字**）；**性能档位** 的摘要第一行是「自动：根据 CPU 性能推荐（本机：…）」（括号里是本机定成的档，不写原因），点开四项依次是自动、低档、中档、高档，自动选着，只有自动一项写本机的档，低中高三项后面不带括号；**纠错** 下面显示开着的几样（默认"错拼和按偏的键"），点开是四个勾选框（ST-599），没有"不适用"那一句；"中文输入法"一节里没有"不适用：英文"；"拼音（全拼、双拼、九键）"组里有 **中英混输**（开），紧接着是 **拆字**（开，说明最后是"不适用：注音九键、注音全键盘"）；**模糊音** 的勾选框里 u↔v 下面一整行是"不适用：拼音 · 九键、双拼 · 九键"，但仍能勾选（全拼、双拼用得上）。
  - **拼音**：最上面一行是"通用输入设置"（点它进 **通用输入**），下面是"键盘"等拼音自己的选项，没有"输入"那一节；没有"拆字""中英混输"（在通用输入里）、"每页候选数""联想下一个词""性能档位""纠错""模糊音"。
  - **英文**：最上面一行是"通用输入设置"，下面是"键盘"（九键）和一栏"九键"（"九键英文打法""连按选字母""按键字母"；九键的长按在 **按键 → 按键字符和快捷键** 的九键里），再是英文自己的其余选项；九键英文打法的说明最后是"总是连按"，说明里没有"密码"。
  - **双拼**：有"方案"、"编码行显示双拼按键"（关），没有"拆字""中英混输"（在通用输入里，和全拼共用）；方案选乱序17 时没有"键盘"一行。
  - **5 个码表**：都没有 **调频**、**恢复码表顺序**，没有"最长造多少字的词""造出的词何时记住"；五笔页最上面一行是"通用输入设置"，"打满码只有一个字时直接上屏"开、紧接着"再按接不上的键时顶第一个上屏"开、"显示编码提示"开；仓颉的"显示编码提示"关。
  - **笔画**：最上面一行是"通用输入设置"，下面什么都没有：没有 **调频**，没有"键盘"一行。
  - **实体键盘**：有"显示候选窗口"（根据输入设备而定）、"实体键盘快捷键"（开）、"候选词列表方向"（自动）、"浮动候选窗字号"（20 sp），最后是"每页候选数"（7，说明里写着所有输入法都用）。
  - 首页的入口仍是 11 项（加上界面语言共 12 项），拆字没有新增入口。
- **JVM**：`SettingsUatTest.pagesFromTopToBottom`（用户词库两个开关和四项入口、实体键盘前四项，图）、`SettingsUatTest.everyInputMethodsPageAndTheSharedOnes`（各页的选项来自宿主的 EngineOptions：词库与短语的说明和四组、学习备份三项、通用输入三组和各项的「不适用」、模糊音 u↔v 那一行、拼音/九键/双拼（没有拆字）/5 个码表（没有调频）/笔画（只有通用输入设置一行）各自的项和开关、实体键盘最后是每页 7 个）、`InputMethodSettingsScreenTest.noKeyboardRowUnderLuan17AndTheChosenOneBackAfter`（乱序17 没有键盘一行）、`SettingsUatTest.theHomePage`（首页十一项加界面语言）、`DeviceSummaryTest.theLevelSaysWhatAutoIsHere`（性能档位四项的字：只有自动写「（本机：中）」，低中高三项不带括号）；设备上不跑。

### ST-34 [P1] [共用] 通用输入的开关对码表也生效
- **前提**：B0-五笔（**输入法** 里添加"五笔"，切到五笔），另外在 **通用输入** 里关掉 **联想下一个词**，回测试页点「普通文本」框。
- **操作**：点 k h l g，点空格上屏「中国」，看候选栏。
- **预期**：栏上没有联想词（与 TBL-16 相反）。
- **JVM**：`TablesUatTest.predictionOffHoldsForTablesToo`（:lib:ime-eval:uatTest，真数据）（联想关掉后五笔 khlg 空格上屏「中国」，没有联想）；设备上不跑。

### ST-134 [P1] 筛选灵敏度：高、中、低（按键高算）
- **前提**：B0-设置，**通用输入** 的 **在键上划** 选 **笔画/声调筛选**。
- **操作**：看 **在键上划** 下面几行；把 **筛选灵敏度** 设成「高」，回测试页打 hao，按住 g 往右划约 0.48 个键高（竖屏默认高度约 24dp）抬起；再设成「低」，打 hao，同样划一次。在 **输入法 → 拼音** 把 **键盘** 选成「九键」，点 9 2 6 4 后在 5 上同样往右划（九键键高些，划约 0.48 个九键键高），「高」「低」各一次。
- **预期**：**在键上划** 下面是 **筛选灵敏度**（默认「中」），三档写着「高（0.32 个键高）」「中（0.48 个键高）」「低（0.8 个键高）」，说明写着按按下的那个键的高度算，最后是「不适用：笔画。」。「高」时那一划是一笔横（编码行多一个 `一`）；「低」时和点一下 g 一样（编码行 `haog`），没有笔画。九键上一样（「低」时和点一下 5 一样）。改了不用重开键盘，下一次按下就按新的算。
- **JVM**：`StrokeUatTest.theSensitivityIsReadAtEachTouch`（全键盘 g、九键 5 上 0.48 个键高的横：高是一笔，低和点按发的键一样）；三档 × 三种键高和 16–64dp 夹住见 Rust `stroke_lift.rs`、`key_touches/tests.rs`；安卓设备上不跑。
- **iOS、鸿蒙**：手工照做（灵敏度在共用的 Rust 触摸里，两边还没有 harness 测试）。

### ST-135 [P1] 笔画设置什么时候出现；首页至少几个单字的选项
- **前提**：B0-设置，**在键上划** 是「关」、**辅助码** 是「关」（都是默认），没有键的滑动设成笔画。
- **操作**：打开 **通用输入**，看 **在键上划** 下面；把 **在键上划** 改成 **笔画/声调筛选**，再看；点开 **首页至少几个单字**；再把 **在键上划** 改回「关」。然后照 ST-120 把九键 3 的上滑设成「笔画：撇」，回到 **通用输入** 看。
- **预期**：「关」时没有 **筛选灵敏度**、**只从没有下滑命令的键起笔**（**首页至少几个单字** 和 **笔画筛选方式** 一直在：展开候选底栏的筛选也按它们，见 ST-352）。选 **笔画/声调筛选** 后立刻出现这两行，紧跟在 **在键上划** 后面，依次是灵敏度、只从没有下滑命令的键起笔，下面是首页至少几个单字；**首页至少几个单字** 的选项是「关」和 1–5，默认 2，说明是「画笔画或打辅助码后，紧跟在第一个候选后面放几个单字」。改回「关」两行立刻消失。有键的滑动设成笔画、或选滑行输入时，这两行都没有。
- **JVM**：`InputMethodSettingsScreenTest.theStrokeRowsAreThereWhileStrokesAreDrawn`（在键上划改来改去时灵敏度跟着显示和隐藏，单字和笔画筛选方式一直在；灵敏度三档、默认中，单字 0–5、0 写「关」、默认 2；滑动设成笔画时没有灵敏度）、`InputMethodSettingsTest.theSharedOptionsAreOnTheSharedPageAlone`（两行紧跟在键上划后面）；设备上不跑。

## 外观

### ST-582 [P1] 模糊音和精确的一起排：在哪、什么时候有
- **前提**：B0-设置，**模糊音** 一项都没勾。
- **操作**：打开 **通用输入**，看 **模糊音** 下面；勾上 in ↔ ing 再看；打开 **模糊音和精确的一起排**；取消勾选 in ↔ ing 再看，再勾上。
- **预期**：没勾时没有 **模糊音和精确的一起排**；勾了就出现在 **模糊音** 下面，默认关。取消勾选又没有了；再勾上时还是开着的。
- **JVM**：`SettingsUatTest.fuzzyRankedWithTheExactIsThereWhileAPairIsOn`；默认值和哪些平台有见 Rust `settings` 的 schema；设备上不跑。
- **iOS**：`SettingValuesTests.testFuzzyEvenIsShownWhileAPairIsOn`。**鸿蒙**：脚本在模拟器上跑。

### ST-599 [P1] 纠错的四个开关，各开各的
- **前提**：B0-设置，**纠错** 没动过。
- **操作**：打开 **通用输入**，看「拼音（全拼、双拼、九键）」组的 **纠错**；点开它，一个一个勾上再取消；勾上 **漏按的键** 和 **按反的键**，备份，恢复默认，再从备份恢复。再恢复默认，用 0.8.0 的备份恢复一次。
- **预期**：默认下面写「错拼和按偏的键」；点开有 **错拼和按偏的键**（开）、**连按了两下的键**、**漏按的键**、**按反的键**（都关），每个名字下面一行说明，没有别的话。勾一个只变这一个，**纠错** 下面跟着列出开着的，都没开写「未开启」。备份恢复后开着的和备份时一样；0.8.0 的备份里没有后三个，恢复不动它们，仍是关的，第一个照备份。
- **JVM**：`SettingsUatTest.eachCorrectionIsTickedByItself`、Rust `each_correction_is_its_own_switch`、`a_backup_of_an_older_version_leaves_the_new_corrections_off`；默认值见 Rust `settings` 的 schema；安卓真机上弹出的勾选框看 ST-96。
- **iOS**：`SettingValuesTests.testEachCorrectionIsASwitchOfItsOwn`。**鸿蒙**：脚本在模拟器上跑，备份见 `Backup.test.ets`。

### ST-353 [P1] 只从没有下滑命令的键起笔、打字时不触发编辑类滑动：在哪、默认、备份
- **前提**：B0-设置。
- **操作**：打开 **通用输入**，看 **在键上划** 下面；改成 **笔画/声调筛选** 再看；改成 **滑行输入** 再看。打开 **按键**，看 **长按和滑动** 那一组。把 **只从没有下滑命令的键起笔** 打开、**打字时不触发编辑类滑动** 关掉，**筛选灵敏度** 设成「低」，备份；恢复默认后再从备份恢复，回去看三项。
- **预期**：选了 **笔画/声调筛选** 才出现 **只从没有下滑命令的键起笔**（默认关），紧跟在 **筛选灵敏度** 后面，说明写着 a、c、x、v、z、y 这类设了下滑命令的键上不画笔画；「关」和滑行输入时没有。**按键 → 长按和滑动** 里 **滑动图标位置** 下面一直有 **打字时不触发编辑类滑动**（默认开），说明写着有拼音时哪些滑动不触发，开了笔画/声调筛选时当笔画。恢复备份后三项都回到备份时的值（低、开、关）。
- **JVM**：`InputMethodSettingsTest.theSharedOptionsAreOnTheSharedPageAlone`（只从没有下滑命令的键起笔紧跟灵敏度）；按键页的组见 `KeysSettingsGroupsTest`，备份带上见 Rust `settings` 的 schema（`carried`）；设备上跑一遍看位置。
- **iOS、鸿蒙**：手工照做（各自 App 的设置页；鸿蒙的 **打字时不触发编辑类滑动** 在 **按键** 里）。

### ST-354 [P1] 按键字符和快捷键：开着左滑、右滑时字符键多出两张卡片
- **前提**：B0-设置；**按键 → 滑动方向** 勾上 **右**。
- **操作**：打开 **按键字符和快捷键**，看全键盘页上的说明；点 q，看卡片；右滑选 **文字** 填「你好」，**确定**；看 q 的键；点 ↶；点 **功能键**，点空格；**在键上划** 选滑行输入、**滑动方向** 再勾 **左**，回来点 q；左右都关掉再点 q；多选 q，**设为长按首选**、**设为空** 各看一眼问的方向。
- **预期**：说明写「点一个键，改它长按弹出的字符，和上滑、下滑、右滑做什么。」；q 的对话框有 **长按菜单**、**上滑**、**下滑**、**右滑** 四张卡片（右滑默认是空），没有左滑；存了以后 q 带框，读作「…右滑 你好」，键右边中间画「你好」；撤销后回到默认。空格（功能键）只有上滑、下滑。滑行输入时左滑、右滑卡片标题写「（已关闭）」，卡片里写「在键上划选了滑行输入时不能左右滑」，设的内容保留；左右都关时只剩上滑、下滑两张，设的左右照旧存着。设为长按首选只问上滑、下滑；设为空问上滑、下滑、全部（四个方向）。iOS、鸿蒙同样（各自的按键字符和快捷键页）。
- **JVM**：`PopupOverridesFragmentTest$Dialog.aCharacterKeysRightSwipeIsACardWhileOn`、`PopupOverridesFragmentTest$Dialog.underGlideTheSidesCardsSayWhyTheyAreOff`、`PopupOverridesFragmentTest$Dialog.settingAllEmptyTakesTheSidesToo`、`KeyCapsTest.aCapDrawsItsRightSwipeAtItsPlaceWhileOn`；设备上不跑。

### ST-355 [P1] 备份：四个方向跟着走，0.7.2 的备份恢复后左右关着
- **前提**：B0-设置；一份 0.7.2 的备份（上滑关、上滑图标位置左上、下滑图标位置底部；没有左右）。
- **操作**：**滑动方向** 勾上 **左**、**右**，**滑动图标位置** 左滑选顶部、右滑选右下；恢复 0.7.2 的备份，看 **滑动方向**、**滑动图标位置**；再把四个方向都打开、改几个位置，**备份全部**，恢复默认后从这份备份恢复，再看。
- **预期**：0.7.2 的备份恢复后 **滑动方向** 是「下滑」（左右关，上滑照备份关着），上滑左上、下滑底部，左滑、右滑回到默认的左侧、右侧；这一版的备份恢复后四个开关和四个位置都和备份时一样。
- **JVM**：`BackupUatTest.aBackupBringsTheFourWaysAnOlderOneLeavesTheSidesOff`（这一版的备份和 0.7.1 格式的 zip 两种）；Rust `settings`（新值、旧 App 只跳过一项）；设备上不跑。

### ST-05 [P0] 换主题，预览和键盘都变
- **前提**：B0-设置，**外观**，系统是浅色模式；先把 **跟随系统深色模式** 关掉。
- **操作**：进 **主题**，点一个深色主题；回测试页看键盘。
- **预期**：上方预览马上变成深色；键盘也是深色。
- **JVM**：`SettingsUatTest.aDarkThemeTurnsPreviewAndKeyboardDark`（主题列表点 Pixel 深色，预览的图，之后的键盘背景是深色）；设备上不跑。

### ST-09 [P1] 主题：导入、导出、删除、再导入
- **前提**：B0-设置，"下载"里有一个用一张图片（橙蓝竖条）做主题图的主题文件 `.theme`（脚本推 `web/theme-maker/test/testdata/from-app.theme` 换上这张图，再把它复制一份改名 `uat-zip.zip`）；**外观 → 大小与样式** 里先把 **跟随系统深色模式** 关掉（开着时点主题设的是浅色、深色两个槽，见 ST-36；这里用关着时的普通主题）。
- **操作**：**主题 → 新增主题**，先选 `uat-zip.zip`，看提示和主题列表；再导入，选这个 `.theme`（3.0 主题，不问，直接导入）；在主题列表里点它，回测试页看键盘。回来长按它，选 **导出**，存到"下载"；再长按它，选 **删除**，确定，回测试页看键盘。再 **新增主题**，选刚导出的文件，确认框里点 **取消**，看主题列表；再选它一次，确认框里点 **导入**；在主题列表里点它；回测试页看键盘。（同名主题换了字体和图再导入是 ST-68，手工跑。）
- **预期**：选 `.zip` 时提示只能导入主题文件（.theme），主题列表不多出主题；选 3.0 的 `.theme` 不弹确认框，导入的主题出现在主题列表最前面，选用后键盘背景是那张图片；导出得到 `<主题名>.theme`；删除后主题列表里没有它，键盘回到默认主题（跟随系统深色模式关着时的默认，和加主题前一样）；选导出的文件（4.0 包）弹出「导入主题 <主题名>？」确认框（预览图、作者、版本、许可，有要注意的地方时列出），点 **取消** 后主题列表不变、什么都不留；点 **导入** 后主题列表里又有这个主题，选用后键盘背景是那张图片。
- **iOS**：`TypingUITests.testThemes`（导入带背景图的主题，确认框说不显示背景图；键盘画它；换 机械键帽；删掉正用着的，键盘回到默认主题）、`testTwoThemes`（一次打开两个主题，第一个取消，第二个照样问）、`testThemeThatCrashed`（键盘连着两次在画主题时退出，就用默认主题，App 说一次，主题还在，能再选）、`test5LevelsHeavy`、`testShowingsHeavy`（收得下的最重的主题，连弹 30 次、转一次横屏，内存过门槛）、`ThemesTests`（字体读不了、图太多太大的不收）。

### ST-68 [P1] 主题：用着时导入同名、换了字体和图的主题
- **前提**：B0-设置，**外观 → 大小与样式** 里 **跟随系统深色模式** 关掉；"下载"里有两个同名主题文件，都从 `web/theme-maker/test/testdata/from-app.theme` 做（解开改写再把文件放在 zip 顶层打包，同 TB-32）：第一个原样；第二个换一张不同的 `from-app-src.png`（和 `from-app-portrait.png`、`from-app-landscape.png`），再放进一个衬线字体文件：从模拟器取 `adb pull /system/fonts/NotoSerif-Regular.ttf`（系统字体是无衬线，看得出不同），json 里 `text.keyFont` 设成 `NotoSerif-Regular.ttf`（原来是 `null`）。
- **操作**：**主题 → 新增主题** 导入第一个，在主题列表里点它，回测试页看键盘；再 **新增主题** 导入第二个（这个主题正用着），回测试页看键盘。
- **预期**：主题列表里仍只有这一项，键盘马上换成新字体和新图片（不留旧的字体度量），键上的字没有被切掉或错位。
- 真机或模拟器上手工跑（要另做两个主题文件、看字体），不在自动跑里。

### ST-77 [P1] 3.0 主题回车键自带图片、不显示字、按下是纯色：能导入，按住只变色不显示字
- **前提**：B0-设置，**跟随系统深色模式** 关掉；一个 3.0 主题文件（从 `web/theme-maker/test/testdata/from-app.theme` 改）：回车键用自己的图片、不显示字，按下时没有自己的按下样式，按下的样子是一种纯颜色。
- **操作**：导入并选用，回测试页按住回车键看，松开。
- **预期**：导入成功，不提示「必需键看不见」之类的拒绝；平时回车键只显示图片不显示字；按住时变成按下的颜色，仍不显示字（新画法里按键的字按平时的样子定，按下不另算）；松开恢复图片。
- 真机或模拟器上手工跑（要另做一个 3.0 主题文件），不在自动跑里；转换结果由 `LookTheme` 的测试查。

### ST-75 [P1] 主题：用着的单版本主题包导入同名的两版本包，仍选着它
- **前提**：B0-设置，**外观 → 大小与样式** 里 **跟随系统深色模式** 关掉；在制作页做一个名为 `mine` 的单版本（浅色）主题包，导入并选用；再在制作页给 `mine` 加上深色版本（同名，两个版本）保存成 `mine.theme`，放进"下载"。
- **操作**：**主题 → 新增主题** 导入两版本的 `mine.theme`（确认框点 **导入**），看主题列表；回测试页看键盘；再看 **外观 → 主题** 里哪一个标着使用中。
- **预期**：主题列表里 `mine` 只有一张卡，带两个版本；键盘仍是 `mine` 的浅色版本，没有退回默认主题；`mine` 仍标为使用中。
- 真机或模拟器上手工跑（要在制作页做两个包），不在自动跑里。

### ST-83 [P1] 主题：带浅深两版的主题包，跟随开着时跟系统换，关着时用卡片上显示的那一版
- **前提**：B0-设置；"下载"里有一个浅深两版的 4.0 主题包（`variants="light dark"`，如 `web/theme-maker/examples/gradient` 的「晚霞」，`min-app` 不高于本包版本）；系统浅色模式。
- **操作**：**跟随系统深色模式** 开着（默认），**主题 → 新增主题** 导入它（确认框点 **导入**），在主题列表点它；回测试页看键盘；系统切到深色模式，再看键盘；回 **外观**，把 **跟随系统深色模式** 关掉，系统切回浅色，在主题列表把它的卡片点成 **深**，再点卡片，看键盘；系统切深色、再切浅色，各看一次键盘；再把 **跟随系统深色模式** 打开、点它，系统切深色、浅色各看一次。
- **操作（iPhone）**：卡片上没有 **浅**/**深**。关掉跟随、系统浅色后，点它的卡片，在开关下面的 **版本** 里选 **深色**，看键盘和卡片；再点一次这张卡片，看 **版本**；系统切深色、再切浅色，各看一次键盘；打开跟随、点它，再各看一次。
- **预期**：跟随开着时点它不弹「配置」框，直接选上（浅色、深色两个主题都变成它）；浅色时键盘是它的浅色版，系统切深色后是它的深色版（不是内置深色主题）；关掉跟随、选了深色版后，系统浅色、深色时键盘都是它的深色版，卡片也停在 **深**，和内置的两版主题（如 Material）一样；重新打开跟随、点它后又跟着系统换。iPhone 上 **版本** 这一行左边写着「版本」，选了 **深色** 后卡片也画成深色版，再点卡片 **版本** 仍是 **深色**。从 0.8.0 升级上来、关着跟随正用着它的，不重新点就照旧跟着系统换，iPhone 的 **版本** 里两个都没选中，点哪个就固定用哪个；恢复 0.8.0 的备份也一样。只有一版的主题包跟随开着时点它也直接选上，浅色、深色两个主题都设成它（ST-36）。
- **JVM**：`ThemePackListingTest.aPackOfBothVersionsIsShownInTheVersionChosenAsABuiltInPair`、`ThemeShownTest`；点卡片和系统切换在设备上跑。

### ST-741 [P1] 鸿蒙：导入的两版主题点成「深」再选用，用的就是深色版
- **前提**：鸿蒙；系统浅色模式；**外观 → 跟随系统深色模式** 关掉；一个浅深两版的主题文件（`web/theme-maker/examples/gradient`，名字改成 `uat-two`）。
- **操作**：**主题 → 新增主题** 导入它，点它卡片上的 **浅** 换成 **深**，再点卡片，看卡片和键盘；打开 **跟随系统深色模式**，再点这张卡片，看键盘；把应用转成深色模式，看卡片。
- **预期**：选上后卡片停在 **深**，键盘是它的深色版；打开跟随再点它后，系统浅色时键盘是浅色版，深色模式时卡片显示 **深**。

### ST-84 [P1] 主题：导入和内置主题同名的 0.5 主题，改名存下
- **前提**：B0-设置；"下载"里有一个 3.0 主题文件 `monokai.theme`（从 `web/theme-maker/test/testdata/from-app.theme` 改：json 里 `name` 改成 `monokai`）。
- **操作**：**主题 → 新增主题** 导入它；再导入一次；把它的 `name` 改成 `奶油`（0.6.0 内置主题包「奶油」的名字）再导入一次。
- **预期**：不报「主题名称与内置主题冲突」；提示「“monokai”和别的主题重名，已存为“monokai-1”」，列表最前面多出 `monokai-1`；第二次存为 `monokai-2`；`奶油` 存为 `奶油-1`，内置的「奶油」照旧；内置主题列表不受影响（0.6.0 起没有内置的 Monokai，`monokai` 这个名字仍算内置的）。和内置主题同名的 4.0 主题包仍被拒绝。
- **JVM**：`ThemePackImportTest.aTheme30OfABuiltInsNameIsSavedUnderAnother`（含 0.5 旧名 PixelDark、和包的版本名同名）、`ThemeNameClashTest.aThemeNamedAsABuiltInPackClashesAsABuiltInThemeDoes`（内置主题包的名字和内置主题一样算冲突，同名的 3.0 主题也移名）、`ThemeImportedNoticeTest.eachThingAnImportSaysIsInOneToast`（3.0 之前的主题既迁移又改名时，「已迁移」和「已存为…」合在一个提示里，谁也不盖住谁）；提示在设备上看。已知缺口：设备上没有名字被占的 3.0 之前的主题夹具，迁移加改名的合并提示只在 JVM 上看。主题包的布局没有全部放进列表时的提示见 ST-72。

### ST-85 [P1] 主题包的 min-app：测试版收 0.6.0 的包
- **前提**：B0-设置；"下载"里有一个 `<meta min-app="0.6.0"/>` 的主题包和一个 `min-app="99.0.0"` 的。
- **操作**：在版本名是 `0.6.0-beta1` 的包（打了 `v0.6.0-beta1` 标签构建的）上导入两个；（开发包，版本名带 `-<提交数>-g<哈希>` 的，也各导一次。）
- **预期**：`0.6.0-beta1` 收 0.6.0 的包，拒绝 99.0.0 的（「这个主题需要本输入法 99.0.0 或更新的版本」）；开发包两个都收（开发包不查 `min-app`）。
- **JVM**：`ThemePackMinAppTest`（正式版、测试版、开发包怎么比）、build-logic `ProjectExtensionsTest.theVersionAtItsTagIsTheBareNumber`（`v0.6.0-beta1` 标签的版本名）；设备上要打标签的包，发测试版时跑。

### ST-101 [P1] 主题：导入别的输入法的皮肤（百度 .bds），坏的皮肤说清原因
- **前提**：B0-设置，**外观 → 大小与样式** 里 **跟随系统深色模式** 关掉；"下载"里有脚本现做的百度皮肤 `uat-skin.bds`（不放第三方皮肤：面板是蓝色，字母键是橙色的图，名字「UAT 皮肤」，作者 `uat`）和一个坏的 `uat-bad.ssf`（开头是搜狗加密皮肤的 `Skin` 头，后面是乱码）。
- **操作**：**主题 → 新增主题** 选 `uat-skin.bds`，看确认框，点 **导入**；在主题列表里点它，回测试页看键盘，按住空格和一个字母看键；**大小与样式** 的 **键盘高度** 选 **紧凑** 再看，再改回 **标准**。**新增主题** 选脚本用同样的文件另打的 `uat-skin-mac.zip`（像 macOS 访达压缩一个文件夹那样：文件都在一个顶层文件夹里，带 `__MACOSX/` 和 `._` 开头的项），看到确认框后按返回。再 **新增主题** 选 `uat-bad.ssf`。
- **预期**：选 `.bds` 弹出「导入主题 UAT 皮肤？」确认框，作者是 `uat`，下面列出「从别的输入法的皮肤转换而来。以下没有转过来：」和「按键的位置和大小」；导入后主题列表最前面是它，选用后键盘上是橙色的键、蓝色的底（候选栏也是面板的蓝色），橙色键面上没有细线（键面图是九宫格拼起来的，拼缝处不透出底下的蓝色；按住的键也一样，脚本从 g 和按住的退格的键中心向上下左右走到键缝，查 1–2 px 宽、从键面色偏向底色的细线；z 按住时有气泡盖着键面，不量）；按住的空格和字母键变暗（皮肤没有按下的样子时也有按下的颜色，设备上看截图；脚本截按住 z 的图（截图约一秒，z 的长按气泡可能也弹出），空格手动看：按住空格久了会进语音）；紧凑时上下键缝比标准时窄（缩到约四成，至少留 1 dp），左右键缝不变。选 `uat-skin-mac.zip` 同样弹出「导入主题 UAT 皮肤？」确认框。访达打包的单个 FlorisBoard `.flex`（`__MACOSX/._x.flex` 不算第二个）只由 JVM 查：ime-core `a_zip_of_one_flex_made_by_finder_is_unpacked_like_any_other`。选 `uat-bad.ssf` 弹出「这个搜狗皮肤读不出来（文件可能不完整或是新的格式）」，主题列表不变（加密的搜狗皮肤能导入，见 ST-203）。（仅 JVM）皮肤和内置主题同名（「奶油」）：名字自动变成「奶油（皮肤）」再导入，再导入一次替换自己；`.theme` 文件照旧提示重名、不导入。
- 另：环境变量 `UAT_SKINS=<目录>` 指向一批真皮肤（`.bds`、`.bdi`、`.ssf`、同文的 `.yaml`、FlorisBoard 的 `.flex`、装着它们的 `.zip`，不进仓库）时，每个都导入一次：收下的选用后截 26 键、九键、符号面板三张图，再删掉；拒绝的截下提示。图要人看，脚本只查导入成没成。
- **JVM**：故意做坏的皮肤由 Rust `hostile_skins.rs` 查：`pictures_past_what_a_look_may_hold_are_refused_as_too_big`（按键和背景的图片加起来太大，拒绝、说解压后太大）、`aliases_built_on_each_other_go_no_deeper_than_what_is_written_out` 和 `references_put_together_past_what_yaml_reads_are_refused`（同文主题一层套一层，不闪退）、`every_case_converts_as_held`（两个都是深色背景的 FlorisBoard 主题，写着不是夜间的当浅色版）、`every_case_converts_as_held`（写了字体名、包里没有字体文件的记进说明）；同样的坏文件给 Rust 转换器的是 `hostile_skins.rs`；设备上不跑。同名的皮肤：`ThemeSkinImportTest.aSkinNamedAsABuiltInThemeIsToldApart`、`themes/tests/import.rs` 的 `a_skin_of_a_built_ins_name_is_told_apart_and_a_theme_of_it_refused`。
- **iOS**：`youmo-themes` 的 `tests/import.rs`（同一份 Rust 转换，同文的转成主题，坏的、不支持的说清原因）、`ThemesTests.testTheSkinCodec`。

### ST-35 [P1] App 里不做主题：新增主题导入或去网页制作，长按看信息、导出或删除
- **前提**：B0-设置，**外观 → 大小与样式** 里先把 **跟随系统深色模式** 关掉；有一个自己的主题（导入的）。
- **操作**：**主题 → 新增主题**，看打开了什么，返回；长按自己的主题，看菜单；选 **删除**，确定。再长按一个内置主题、一个动态取色主题。
- **预期**：点新增主题出一个菜单：**导入主题文件** 打开系统的文件选择；**在网页上制作**（下面一行「做好后回到这里导入」）用浏览器打开主题制作页 https://sraw.github.io/youmo-ime/theme-maker/。主题上没有编辑按钮；长按自己的主题出 **信息**、**导出**、**删除**（信息对话框写着作者、版本、许可和主题格式），删除先问一次，删掉后列表里没有它，正用着的话换回默认主题。长按内置主题没有反应；长按动态取色主题直接导出（它此刻颜色的固定副本，带着它的按键样式）。
- **JVM**：`SettingsMenuUatTest.themesAreImportedAndOnesOwnExportedOrDeletedFromALongPress`（新增主题出两项的菜单，导入主题文件打开文件选择，长按出信息、导出、删除，删除后列表和设置里都没有它、换回默认）；`ThemeAddMenuTest`（菜单两项、在网页上制作打开浏览器的 Intent）；`MonetKeyStyleTest`（动态取色主题的按键样式重启后还在、换主题再换回还在、导出的副本带着它）；设备上 ST-09 走一遍导出、删除。

### ST-36 [P1] 跟随系统深色模式开着时点主题
- **前提**：B0-设置，**跟随系统深色模式** 开着（默认），系统是浅色模式。
- **操作**：**外观 → 主题**，点 Pixel 的卡片（显示浅色版）；再点只有深色一版的 AMOLED 黑，回测试页看键盘；看 **浅色模式主题**、**深色模式主题** 两项。
- **预期**：不弹提示，点了就选上。点 Pixel 后浅色模式主题是 Pixel 浅色、深色模式主题是 Pixel 深色；点 AMOLED 黑后两项都是它，系统浅色时键盘也是 AMOLED 黑。只有一版的主题卡片右上角显示灰一些的「无浅色」（AMOLED 黑、墨灰、霓虹赛博）或「无深色」（国风·天青、奶油、多巴胺），点它没反应。iPhone 上再关掉 **跟随系统深色模式**：键盘留在当时显示的那个主题。
- **JVM**：`SettingsMenuUatTest.followingTheSystemAThemeTappedTakesBothSlots`、`ThemeSlotsTest`；「无深色/无浅色」在设备上看（ST-103 的截图）。

### ST-10 [P1] 键盘高度
- **前提**：B0-设置，**外观 → 大小与样式**。
- **操作**：**键盘高度** 依次选"矮""很高"，每次回测试页看。
- **预期**：预览和键盘的高度跟着变；"很高"明显比"矮"高。横屏时按每行高度：常见手机三键导航"矮"每行约 41 dp，"很高"约 52 dp（再高被给应用留的 120 dp 压住）。
- **JVM**：`SettingsEffectUatTest.keyboardHeightFollowsTheSetting`（很高比矮高出三成以上）；设备上不跑。

### ST-141 [P2] 主题预览按横屏的新高度画
- **前提**：B0-设置，常见手机，再在折叠屏展开（`wm size 1767x2208` + `wm density 420`）下各一次。
- **操作**：横屏打开 **外观**，看主题预览；回测试页点「普通文本」框比一比；三键和手势导航各一次。
- **预期**：预览里键区和键盘上的一样高（手机标准 4 × 48 dp，折叠屏 4 × 56 dp），手势导航下压矮时预览也一样压矮，不比键盘高。
- **JVM**：`KeyboardAreaTest.theRoomPredictedLeavesTheStatusBarAndTheInputMethodsBarOut`（预览用的可用高度：去掉状态栏和输入法的导航条）；预览和键盘的比对在设备上手工做（`manual:`，没有设备脚本）。

### ST-143 [P1] 已装的主题包在升级后第一次启动时 ⇧ 变分词，之后导入的不变
- **前提**：B0-设置，模拟器、debug 包，**跟随系统深色模式** 关；「下载」里有 `uat-shift060.theme`、`uat-shift060b.theme`（内置 Nord 改名，带 `uat/fixtures/theme-shift060/qwerty.xml`：0.6.0 内置的 26 键原文，⇧ 写 `when="!table"`，没有分词键；脚本 `push_shift060_pack` 打包）。
- **操作**：导入 `uat-shift060`（确认框里 **一起导入** 去掉勾）并选用，测试页打 `xi` 看 ⇧ 那格。`adb shell run-as <包名> rm no_backup/theme-separator-added no_backup/theme-layouts-listed`、`am force-stop <包名>`（等于从 0.6.0 升级后第一次启动），看 **外观 → 布局**，再打 `xi`，点那格，再打 `an`，看编码行；换五笔打一个码、换英文打 `he`，看那格。再导入 `uat-shift060b`（**一起导入** 勾着），**外观 → 布局** 点「uat-shift060b · 旧 26 键」→ **用在…** 勾 **拼音**、点 **确定**（0.6.3 起主题带的布局要这样打开才进拼音的 **键盘**，勾上就换成它），打 `xi`。导出 `uat-shift060`，解开看 `layouts/qwerty.xml`。
- **预期**：导入后打字时那格是「分词」：0.6.1 起主题带的 26 键不再顶替（061-custom-layout §11），画的是自带的。重启后包里的 26 键先改上分词，再放进 外观 → 布局（「uat-shift060 · 旧 26 键」），拼音、英文、码表换成用它（ST-175）；打字时那格是「分词」，编码 `xi'an`；五笔、英文时是 ⇧。后导入的 `uat-shift060b` 放进列表的那块照包里写的，没有分词键，拼音选它打字时那格仍是 ⇧，点了字母变大写。导出的文件里 ⇧ 是 `when="!table !composing"`，紧跟一行分词键（`when="composing !table"`），其余和原文一字不差。
- **JVM**：`ThemeSeparatorMigrationTest`（改完的那块转成自己的布局时带着分词、改一次、`theme.xml` 时间不变、之后导入的不改、新装直接记下、存储不可写时不做、一个包出错其余照改、中途被杀下次接着改、启动中途出 Error 只多跑一次、不是 UTF-8 的不改、BOM 保留、连 BOM 改完超限的不改、App 不用的文件不改、导出带着改后的）；Rust `pack_separator.rs`（0.6.0 的 26 键改完等于现在内置的、条件穷举、照抄的属性、各种写法、行条件、两个 ⇧（按键条件和按行条件）、包自己片段里的 ⇧ 不改、不改的情况、改完的检查）；设备上脚本 `st143` 查导入后、重启后、之后导入的三处和 `xi'an`，**五笔、英文时是 ⇧ 和导出那步手工看**（脚本不查）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：「升级后第一次启动」靠 `run-as` 删掉启动标记文件，正式包不让。

### ST-51 [P1] 键盘高度：紧凑
- **前提**：B0-设置，**外观 → 大小与样式**；**按键 → 按键字符和快捷键** 里把 q 的下滑设成文字「你好」。
- **操作**：**键盘高度** 先选"矮"，回测试页看；再选"紧凑"，看预览，再回测试页看全键盘、九键、14 键、五笔，横屏也看；**按键 → 滑动图标位置** 的上滑选"底部"再看；再选回"标准"。
- **预期**：列表里"紧凑"在最前。选"矮"键盘只变矮、不重新生成；选"紧凑"预览和键盘都变矮，键上的字小一号，小字照样在 **滑动图标位置** 里上滑选的地方（默认右上；"底部"不放字母下面，改在右上、右下、左上、左下里第一个下滑图标没占的角；"不显示"仍然没有），快捷键照样画在左上角（下滑的默认）、小一号：q 右上 1、左上缩小的「你好」，下滑打出「你好」；退格右上清除、左上恢复（各在上滑、下滑的位置）。字没有被切掉，也不和键角的图标叠在一起（注音全键盘的 ㄌ 和剪刀图标分开）。悬浮时字取悬浮和紧凑中小的那个，悬浮、单手的窄键上字母和两角的标记也不叠（d 和 +、x 和剪刀），字母不挪、同一行在同一条基线上，让开的是标记（挪进角里、必要时缩小，图标不小于约 7 dp），还不够时字母整体略小一点；按 Shift 看大写也一样，字母大小一致；横屏也一样变矮、字小一号。键上下之间的缝比标准高度时窄（内置主题 3 dp 一边，和左右的一样宽），键比只是变矮时高一点（ST-95）。选回"标准"一切复原。
- **JVM**：`CompactKeyboardUatTest`（字 0.9、底部在右上、右下、左上、左下里第一个空角（小字、快捷键一样）且都画出来、快捷键也画在左上、退格两个都画、只在进出紧凑时重新生成、预览跟着变、悬浮取小且每个字母和小字不相交、字母不动同行同基线同大小、小字挪进角里再缩小、大写时字母统一缩小，单手同样；横屏）；`ZhuyinShortcutsUatTest`（大千标准高度：符号一个都不挪，碰到符号的图标让进角里）；`AutoScaleTextViewTest`（`inkBounds` 与实际画出的像素差 2 px 内）；Rust `key_mark_yield.rs`（字怎样让开角上的东西，字母键的小字怎样让开字母）；`KeyCapsTest`（设置里的键：小字在上滑图标位置选的角，底部在紧凑时取右上、右下、左上、左下里第一个空角）；`CompactKeyboardScreenshotTest`（每种键盘竖屏、横屏的截图，注音再加 360×740 小屏，全键盘加悬浮、单手（各加 Shift 大写）、深色、横屏分体）；设备上不跑。

### ST-11 [P1] 两侧边距、底部边距
- **前提**：B0-设置，**大小与样式**。
- **操作**：**键盘两侧边距** 选"宽"，**键盘底部边距** 选"自己调"、竖屏调到 70；回测试页看。
- **预期**：键盘左右和下面多出空白，键变窄、整体上移。
- **JVM**：`SettingsEffectUatTest.sideAndBottomMarginsNarrowAndLiftTheKeys`（两侧边距宽时键变窄，底部边距自己调到 70 时键离底边 70 dp）；设备上不跑。

### ST-39 [P1] 底部边距：贴底
- **前提**：B0-设置，**大小与样式**；系统导航栏（手势条或三键）在。
- **操作**：**键盘底部边距** 选"贴底"，看本页预览键盘下方；回测试页看；再选回"跟随主题"，看预览。
- **预期**："贴底"时键盘不再给导航栏留位置，整体下移导航栏那么高（三键导航时最下一排键被导航栏盖住，是这一项的代价）；本页预览键盘下方也少了导航栏那么高的空白；选回"跟随主题"后键盘回到原位，预览下方的空白回来。预览下方的空白和测试页里键盘下方的一样高（三键、手势条、手势条隐藏）。
- **JVM**：`KeyboardAreaTest.thePreviewLeavesTheRoomTheKeyboardsOwnWindowWasTold`、`aBarReportedBeforeTheNavigationChangedIsNoGuide`；`ImeRoomViewTest.theKeyboardTellsTheSettingsPageOfTheBarUnderIt`（预览用键盘窗口最近一次收到的导航栏高度，导航方式变了就不再用）。

### ST-402 [P1] 底部边距：自己调
- **前提**：B0-设置，**大小与样式**；系统导航栏在。
- **操作**：**键盘底部边距** 选"自己调"：先不动滑块看两个数；竖屏拖到 80，看预览，点取消；再进来拖到 80，点确定；回测试页看，横过来看，再转回来；键盘开着时在系统设置里换导航方式（三键、手势），回来看；单手、分体、悬浮各看一次；再进"自己调"点 **默认**。
- **预期**：列表是 跟随主题 / 贴底 / 自己调，下面一行写着最下一排不好按时选它。滑块从现在的位置开始（三键时竖屏约 48）；拖动时预览跟着动；取消后什么都没变；一条都没拖就点确定，横竖键盘都不动；确定后竖屏的键离屏幕底边 80 dp，没拖过的横屏还在原处；横着打开这个对话框能上下滚、两条滑块都够得着；平板和展开的折叠屏上写着竖着、横着都用「横屏」那条；换导航方式后距离不变；键下面是键盘自己的背景或主题图，没有按钮；悬浮时不受影响。默认回到跟随主题。鸿蒙、iPhone：没有 贴底，没有确认框，两条滑块在这一行下面，拖的时候上方的预览跟着动，松手才存；键不会低过系统自己那一行。
- **JVM**：`BottomPaddingPreferenceTest.theSlidersStartAtTodaysPlaceAndWriteOnlyOnOk`、`nothingMovedNothingMoves`、`theWayUpWhoseSliderWasNotMovedStaysWhereItIs`、`turnedTheLandscapeSliderStartsWhereTheKeysAre`、`onAWideScreenTheDialogSaysWhichSliderActs`、`theDialogScrollsAndEachSliderSaysWhichItIsAndWhere`；`KeyboardAreaTest.theSlidersStartWhereTheKeysAre`、`onAWideScreenEachSliderStartsAtItsOwnNumber`、`theSliderOfTheOtherWayUpStartsOverTheBarSeenThere`、`aDraggedSliderShowsInThePreviewAndIsNotKept`；`ImeRoomViewTest.fromTheEdgeTheKeysStayWhereTheyAreWhateverTheBar`（全键盘、单手，导航栏 48、24、0 dp）；`ThemePrefsTest.theBottomPaddingIsFlushOrTheUsersOwnDistance`；board `keyboard_sizes`。

### ST-403 [P1] 底部边距：以前选的无、少、多
- **前提**：装 0.7.3，**键盘底部边距** 选"多"，量键盘位置。
- **操作**：覆盖安装这一版，看键盘和设置；再选"贴底"。没改过这一项的手机也覆盖安装一次。
- **预期**：键盘位置和升级前一样；设置里写"以前选的：多"。选了"贴底"后列表里不再有它。没改过的是"跟随主题"，键盘不动。这一版的备份恢复到 0.7.3：自己调的位置一样，设置里显示成最近的一档。
- **JVM**：`ImeRoomViewTest.whatOlderVersionsStoredStaysWhereItWas`；`BottomPaddingPreferenceTest.anOldStepIsNamedTillAnotherIsPicked`。

### ST-562 [P2] iOS：恢复安卓备份后，没拖过滑块的那个方向底部边距照旧
- **前提**：B0，iOS；安卓（三键导航）上选用一个自己带底部边距的主题（`keyboard` 的样式里写 `bottom-padding="20dp"`，主题制作页也能改），**键盘底部边距** 选「自己调」，只拖横屏那条，竖屏没动，记下竖屏时键比导航栏高多少，导出备份。
- **操作**：在 iPhone 上恢复这份备份，竖着、横着各看一次键盘底边；再在 **大小与样式** 里把底部边距选成别的一档，再看。
- **预期**：竖着时键比系统那一行高出的和安卓上比导航栏高的一样多，不是贴着；横着时离屏幕底边和安卓拖的一样；选了别的档以后按那一档。
- **自动**：Rust `the_users_sizes_over_the_themes`（ffi-ios `sizes_door`）；恢复那一步手工。

### ST-12 [P1] 按键边框、间距、圆角跟着主题
- **前提**：B0-设置；"下载"里有两个主题文件，都从仓库的测试主题做：解开 `web/theme-maker/test/testdata/from-app.theme`，把 `from-app.json` 里的 `name` 和所有文件名里的 `from-app` 都换成新名字（json 里对文件的引用一起换；两个主题有同名文件时后导入的被拒），json 也改成 `<新名字>.json`，按下面改字段，再把这些文件放在 zip 顶层打包成 `<新名字>.theme`（例如 `python3 -c` 里用 `zipfile` 读改写，和 `uat/scripts/14-settings.py` 的 `push_theme` 一样）。`flat.theme`：`keys.blocks` 改成 `false`；`loose-square.theme`：`keys.blocks` 留 `true`，`keys.gap` 四项都改成 24（最大），`keys.radiusDp` 改成 0。
- **操作**：**主题 → 新增主题** 导入这两个，先后选用，回测试页看键盘；再看 **大小与样式 → 按键样式**。
- **预期**：平铺的主题键是平铺的；宽松直角的键之间缝隙比默认大、键没有圆角。**按键样式** 里是 **按键边框**、**横向间距**、**纵向间距**、**按键圆角** 四项（默认都是「跟随主题」）和一行说明，跟随主题时键的样子是主题的（见 ST-58）；**滑动图标位置** 不在这里（在 **按键**，见 ST-13）。
- **JVM**：`SettingsEffectUatTest.keyBorderSpacingAndCorners`（平铺、宽松直角的主题的图，宽松时键间距变大）；设备上不跑。

### ST-52 [P1] 主题怎么画：每个键盘、每种模式（THEME-LOOK-02、03）
- **前提**：B0-设置，**主题** 里导入两个主题文件，都从仓库的测试主题做：解开 `web/theme-maker/test/testdata/from-app.theme`，把 `from-app.json` 里的 `name` 和所有文件名里的 `from-app` 都换成新名字（json 里对文件的引用一起换；两个主题有同名文件时后导入的被拒），json 也改成 `<新名字>.json`，按下面改字段，再把这些文件放在 zip 顶层打包成 `<新名字>.theme`（例如 `python3 -c` 里用 `zipfile` 读改写，和 `uat/scripts/14-settings.py` 的 `push_theme` 一样）。`frosted.theme`：不改字段（它有主题图，字母键是模糊的主题图，就是毛玻璃）；`per-key.theme`：在 `keys.overrides` 里给每个字母键（`qwerty/a` … `qwerty/z`，注音全键盘的 q 位（覆盖键名 `zhuyin/q`，from-app 里原有的 `qwerty/q` 那一项被这里的换掉）也一个）各加一项 `{"fill":{"type":"image","file":"<图>","insets":[0,0,0,0],"pxPerDp":3},"pressed":null,"label":"show"}`，每个键一张自己的 PNG 放进 zip，其中一个用九宫格图（`insets` 不为 0）。
- **操作**：用毛玻璃主题，回测试页看全键盘；切单手、悬浮、横屏分体再看；换每个字母一张图的主题，看全键盘、九键、14 键、18 键、注音九键、注音全键盘、数字、符号；按住退格。
- **预期**：键里透出的是它自己位置上的那块图（单手、悬浮、分体也一样，和键盘底的图对得上），模糊、亮度跟主题；栏也是那块图。每个字母是自己的图，九宫格图拉伸时四个角不变形；注音全键盘的 ㄆ（q 位）是自己的图，别的键盘的 q 位不受影响；按住退格是主题里定的那个颜色。切键盘时图在几帧内换上，之前先是那类键的颜色。
- **JVM**：`ThemeLookScreenshotTest`（5 个样例主题浅深 × 8 种键盘 × 竖屏 / 单手 / 悬浮 / 横屏分体，选一部分当金样；加 `-PthemeShots=<目录>` 全部存下）；`ThemeAssetsTest`（每个键盘只解它用到的图、同一文件一次、超 24 MB 丢最久没用的；换成没图的主题时旧图全放掉；主题图按用到的每种模糊预先解；缩略图在后台按小尺寸解一次）；设备上不跑。

### ST-54 [P1] 导入主题：更新版本的格式、缺文件的被拒，2.1 的照常导入
- **前提**：B0-设置；"下载"里放三个主题文件，都从 `web/theme-maker/test/testdata/` 来：`from-app-2.1.theme` 原样；`newer.theme` 是 `from-app.theme` 解开后把 `from-app.json` 里的 `"version":"3.0"` 改成 `"version":"9.0"`、改名 `newer.json` 再打包；`missing.theme` 是 `from-app.theme` 删掉 `from-app-portrait.png` 后再打包。
- **操作**：**主题 → 新增主题** 依次导入 `newer.theme`、`missing.theme`、`from-app-2.1.theme`，每次看提示和主题列表。
- **预期**：`newer.theme` 提示「这个主题是更新版本的幽默输入法做的（主题格式 9.0），更新输入法后才能用」，`missing.theme` 提示「主题缺少它用到的文件：from-app-portrait.png」，两次主题列表都不多出主题；`from-app-2.1.theme` 导入成功，列表里多一个「old」，选用后键盘照常画出它的图。
- **JVM**：`ThemeFilesManagerTest.aThemeOfALaterFormatIsSkippedAndLeftAsItIs`（更新格式的导入被拒，提示用户看得懂的那句）、`aThemeWithAFileMissingIsRefusedAndNotListed`（缺文件的被拒、不列出）、`whatThisAppAndOneBefore30ExportedIsImported`（这一版和 3.0 以前导出的主题文件都导入）；选择器太多、一个元素的属性太多、场景和状态乘起来太多的 `theme.xml` 由 Rust `a_theme_of_more_selectors_than_any_has_is_refused`、`an_element_of_more_attributes_than_any_has_is_refused`、`many_selectors_in_many_scenes_and_states_are_refused_before_they_are_asked` 查，都是马上拒绝；设备上不跑。

### ST-55 [P2] 已装的主题缺了图片或字体：不列出，提示一次
- **前提**：B0-设置；"下载"里放 `web/theme-maker/test/testdata/from-app.theme`，**主题 → 新增主题** 导入它（列表里多一个主题）。
- **操作**：以 root 删掉应用目录里这个主题的 `from-app-portrait.png`（`adb root` 后 `adb shell rm /data/data/<包名>/files/host-theme/from-app-portrait.png`）；强停应用（`am force-stop`）；打开 **外观 → 主题**；退出再进一次。
- **预期**：主题列表里没有这个主题；应用启动后第一次读主题时（进主题页，或先弹出了键盘就在那时）提示一次「你的某个主题缺了图片或字体文件（被删掉，或恢复的备份里没有），这个主题不再列出。重新导入它就能再用。」；再进不再提示；别的主题照常列出。
- **JVM**：`ThemeFilesManagerTest.aThemeWhosePictureOrFontIsGoneIsNotListedAndTheUserIsToldItIsGone`；设备上不跑。

### ST-56 [P2] 主题制作网页：和内置主题同名的不让保存
- **不在 0.5.x 跑**：主题制作网页 0.6.0 起提供（0.5.x 的 App 和用户文档不链到它）；只在电脑浏览器上手工跑。
- **前提**：电脑浏览器打开 `web/theme-maker/build/index.html`（`./gradlew :lib:keyboard-scene:youmoEngine` 后跑 `node web/theme-maker/tools/assemble.mjs --engine` 组装出来，或用 Pages 站点上的制作页），从一个内置主题新建（新建出来的名字是 `<内置主题>-mine`，不和内置主题同名）。
- **操作**：打开 **更多 › 名字和作者** 页，看 **名称** 旁的说明；把名称改成 `MaterialDark`，点 **文件 › 保存 .theme**；再改成 `奶油`（App 内置的主题包），再保存；再把名称改成 `MaterialDark-mine`，再保存。最后从有深浅两版的内置主题（如 Material）新建一个，名称改成 `奶油`，保存。
- **预期**：名称旁写「也是文件名；和 App 内置主题同名的 App 不收；和自己导入过的同名会覆盖它」；名为 `MaterialDark` 时「问题」里有错误「主题名 "MaterialDark" 是 App 内置主题的名字，App 不会收；换一个名字」，不能保存、不下载文件；名为 `奶油` 时（单版和两版的都一样）同样报错、不下载；改名成 `MaterialDark-mine` 后照常保存下载 `MaterialDark-mine.theme`。
- **JVM**：没有；保存前的检查由 `web/theme-maker/test/names-and-files.test.mjs`（`node --test`）查，页面拿到的内置名字（含内置主题包的名字）和 App 的一致由 `ThemeMakerFormatTest.thePagesFormatIsTheApps` 查，这一条在电脑浏览器上手工跑。

### ST-76 [P2] 主题制作网页：特效图片太大、theme.xml 太大不让保存
- **不在 0.5.x 跑**：只在电脑浏览器上手工跑。
- **前提**：一个从制作页保存的 `.theme`，解开后在 `theme.xml` 里让一个按键特效的图片指向放进包里的一张 300×300 的 PNG，重新打包（`theme.xml` 在 zip 顶层）；再做一个 `theme.xml` 超过 1 MB 的（例如加一大段注释）。
- **操作**：电脑浏览器打开 `web/theme-maker/build/index.html`（`./gradlew :lib:keyboard-scene:youmoEngine` 后跑 `node web/theme-maker/tools/assemble.mjs --engine` 组装出来，或用 Pages 站点上的制作页），打开第一个文件，点 **文件 › 保存 .theme**；再打开第二个，保存。
- **预期**：第一个「问题」里有错误「<图片名> 太大：300×300，特效图片最多 256」，第二个有「theme.xml 有 <字节数> 字节，App 最多收 <上限> 字节」；都不能保存、不下载文件（App 导入也会拒收它们）。
- **JVM**：没有；规则由 `web/theme-maker/test/names-and-files.test.mjs`（`node --test`）查，这一条在电脑浏览器上手工跑。

### ST-57 [P2] 分屏时主题页的毛玻璃预览和键盘同时画出来
- **前提**：B0-设置；选用一个毛玻璃（背景模糊）的主题。
- **操作**：分屏：上半屏开 **外观 → 主题**，下半屏开测试页，点「普通文本」框弹出键盘；看两边约一秒；在键盘上连打十几个字母，同时看主题页的预览。
- **预期**：约一秒内主题页的毛玻璃预览和键盘的毛玻璃背景都画出来（不是只出一边、也不是一直空着）；打字时两边都不闪、不反复重画。
- **JVM**：没有（两处不同宽度同时要毛玻璃图，要真窗口）；真机或模拟器上手工跑。

### ST-13 [P1] 滑动图标位置：上滑
- **前提**：B0-设置，**按键**（**滑动方向**、**滑动图标位置** 两行挨着）。
- **操作**：**滑动图标位置** 的上滑选"不显示"；回测试页看字母键；再选"底部"。
- **预期**："不显示"时键角没有小字（上滑照样能打），快捷键图标照画；"底部"时竖屏小字在字母下方（键盘高度是紧凑时在右上，下滑图标在右上时右下，见 ST-51）。其他选项和两项的关系见 KB-66。
- **JVM**：`SettingsEffectUatTest.swipeUpPositionNoneThenBottom`（无时没有角标但上划照样打 2，底部时角标在字母下方）；设备上不跑。

### ST-140 [P1] 大小与样式：竖屏键盘样式、横屏键盘样式
- **前提**：B0-设置，手机竖拿。
- **操作**：打开 **外观 → 大小与样式**，看样式那几项；两项都选"普通"看 **分体时其他面板**；**横屏键盘样式** 先选"分体"再选"悬浮"，再看；看上面的主题预览。
- **预期**：有 **竖屏键盘样式**、**横屏键盘样式** 两项（各是普通、分体、悬浮、单手四选一），没有原来的分体键盘、单手模式、悬浮键盘三项。没设过时横屏那项显示这台手机横过来实际用的（屏宽 ≥ 600 dp 是分体），只打开页面不会把它存成固定的样式。两项都普通时"分体时其他面板"是灰的；横屏悬浮、拖回底部是分体时可用。主题预览按这块屏的样式画：分体时分体，悬浮时整块、不缩。鸿蒙的两项在 **外观** 页 **分体和悬浮** 一段；iPhone 的在 **大小与样式** 的 **分体和单手** 一段，有普通、分体、单手，没有悬浮；从安卓带来的悬浮显示它下面的样式，不改掉。
- **JVM**：`KeyboardStyleSettingsUatTest.theTwoStylesInPlaceOfTheThree`（两项在、三项不在；都普通时分体时其他面板不可用，横屏分体上的悬浮可用，只写横屏两项）、`KeyboardStyleSettingsUatTest.notSetShowsTheTurnedScreensOwn`（没设过时横屏显示分体、竖屏普通，打开页面不存任何样式，选了照存）、`KeyboardStyleSettingsUatTest.aStyleChangedFromTheKeyboardShowsAtOnce`（页面开着时键盘上切悬浮，横屏那项马上显示悬浮）；预览分体见 LS-10；设备上不跑。

## 按键

### ST-14 [P1] 关掉按键弹出
- **前提**：B0-设置，**按键** 关掉 **按键时弹出显示字符**。
- **操作**：回测试页按住 a 键。
- **预期**：手指上方不弹出放大的字符。
- **JVM**：`SettingsEffectUatTest.noPopupOnKeyPress`（关掉后按住 a 不弹放大的 a）；设备上不跑。

### ST-15 [P1] 上滑长按首选、下滑快捷键（默认），再把两个都关掉
- **前提**：B0-设置，**按键 → 滑动方向** 里 **上滑**、**下滑** 都勾着（默认）。
- **操作**：回测试页在 w 键上向上滑；再向下滑。回设置在 **滑动方向** 里把 **上滑**、**下滑** 都去掉，回测试页在 w 键上向上滑过一个键高以上（滑到候选栏上），再向下滑过一个键高以上；框里写 `abc`，光标在末尾，在 ⌫ 上向上滑出键外再滑回 ⌫ 上抬起；再在 ⌫ 上向上滑出键外抬起。
- **预期**：上滑打出「2」（w 的长按首选）；下滑是 w 的快捷键，w 没有快捷键，当作点了 w。关了之后上下滑出超过一个键远都什么也不打（不出 2，也不出 w：打字的键滑出一个键以上就是取消这次按键；不到一个键远照样打出 w，见 KB-140）。退格也不滑：滑出再滑回抬起算点了一下，删掉 `c`，框里是 `ab`；滑出键外抬起什么也不做，不清除，没有「已清除」提示。
- **JVM**：`SettingsEffectUatTest.swipeUpThenDisabled`（上滑打 2，下滑算点 w；关后上下滑出超过一个键什么也不发）；设备上不跑。

### ST-16 [P1] 长按延迟
- **前提**：B0-设置，**长按延迟** 选"长（0.45 秒）"。
- **操作**：回测试页按住 q 约 0.3 秒松开；再按住约 0.6 秒。
- **预期**：0.3 秒的算点，打出 q；0.6 秒的弹出长按字符。
- **JVM**：`SettingsEffectUatTest.aLongerLongPressDelay`（长延迟时 0.3 秒算点打 q，0.6 秒弹出长按字符）；设备上不跑。

### ST-17 [P1] 空格长按切输入法
- **前提**：B0-设置，**长按空格** 选"轮换输入法"。
- **操作**：回测试页长按空格。再到 **输入法** 里只留英文一个，回测试页长按空格。
- **预期**：切到英文（空格键上的名字变了）。只启用了一个输入法时不切换，弹出「您想添加更多输入法吗？」，和点语言键一样。
- **JVM**：`SettingsEffectUatTest.holdingTheSpaceGoesToTheNextInputMethod`（轮换输入法时长按空格让引擎换到下一个输入法）、`SpaceLongPressNextImTest.holdingTheSpaceWithOneInputMethodAsksToAddMore`（只启用英文时长按空格弹出添加输入法的对话框，不调 `enumerateIme`）；设备上不跑。
- **鸿蒙**：`KeyboardActs/aHeldSpaceGoesToTheNextInputMethod`。
- **iOS**：`BoardsHarnessTests/testAHeldSpaceDoesWhatIsChosen`；只有一个输入法时弹出「没有输入法可供切换」的框，和点地球键一样。

### ST-18 [P1] 关掉空格滑动移光标
- **前提**：B0-设置，关掉 **滑动空格移动光标**；点「长文本」框，光标在末尾。
- **操作**：在空格上向左滑。
- **预期**：光标不动（松手时可能打出一个空格）。
- **JVM**：`SettingsEffectUatTest.spaceSwipeOffLeavesTheCursor`（关掉后空格左滑不发 Left）；设备上不跑。

### ST-19 [P1] 关掉括号成对
- **前提**：B0-设置，**通用输入** 里关掉 **括号和引号成对输入，光标停在中间**。
- **操作**：回测试页长按 k 选「（」。
- **预期**：框里只有「（」。
- **JVM**：`SettingsEffectUatTest.bracketsUnpairedWhenOff`（关掉成对后长按 k 选括号只有一个括号）；设备上不跑。

### ST-660 [P1] 长按空格：在当前输入法和第一个输入法之间切换
- **前提**：B0-设置，输入法按顺序启用拼音、英文、五笔，**长按空格** 选"在当前输入法和第一个输入法之间切换"。
- **操作**：切到五笔，长按空格三次。再到 **输入法** 里只留一个，长按空格。
- **预期**：依次是拼音、五笔、拼音，不经过英文，不打出空格。只有一个时什么都不发生，也不弹东西。
- **JVM**：`SpaceLongPressNextImTest.holdingTheSpaceTakesTurnsWithTheFirst`；设备上不跑。
- **Rust**：youmo-typist `the_first_and_the_one_left_for_it_take_turns`。
- **鸿蒙**：`KeyboardActs/aHeldSpaceTakesTurnsWithTheFirst`。
- **iOS**：`BoardsHarnessTests/testAHeldSpaceDoesWhatIsChosen`。

### ST-661 [P1] 长按空格：显示输入法选择对话框
- **前提**：B0-设置，**长按空格** 选"显示输入法选择对话框"。
- **操作**：长按空格；点一个别的输入法。
- **预期**：弹出和长按地球键一样的「选择输入法」框；点了换过去，不打出空格。
- **JVM**：`SpaceLongPressNextImTest.holdingTheSpaceShowsThePicker`；设备上不跑。
- **鸿蒙**：`KeyboardActs/aHeldSpaceShowsThePicker`。
- **iOS**：`BoardsHarnessTests/testAHeldSpaceDoesWhatIsChosen`。

### ST-662 [P1] 鸿蒙：空格上的麦克风角标
- **前提**：鸿蒙，导入了语音包，**长按空格** 是"语音输入"（默认）。
- **操作**：看空格；点密码框再看；**长按空格** 改成别的再看；**设置 → 语音输入 → 怎么开始说话** 点进去。
- **预期**：空格上有麦克风角标；密码框里、没有语音包时、长按空格是别的时没有。怎么开始说话打开 **按键**，滚到最下面的 **长按空格**。
- **鸿蒙**：`KeyboardActs/theSpaceShowsItsMicrophoneWhereAHoldTalks`。

### ST-20 [P1] 隐藏地球键
- **前提**：B0-设置，关掉 **显示语言切换键**。
- **操作**：回测试页看底排。
- **预期**：底排没有地球键，空格变宽。
- **JVM**：`SettingsEffectUatTest.noLanguageKeyAWiderSpace`（关掉后底排没有地球键，空格变宽）；设备上不跑。
- **鸿蒙**：`BoardsHarness/noLanguageKeyAWiderSpaceOnEveryKeyboard`。
- **iOS**：`BoardsHarnessTests/testNoLanguageKeyAWiderSpaceOnEveryKeyboard`；键盘下面没有系统那一排的机型（带 Home 键）上关掉也还在：`testTheLanguageKeyStaysWhereThePhoneHasNoOther`。

### ST-21 [P1] 按键字符：设为首选
- **前提**：B0-设置，**按键 → 按键字符和快捷键**。
- **操作**：点 q 键，在列表里把 `Q` **设为首选**；回测试页看 q 键的键角，向上滑 q。
- **预期**：q 的键角显示 Q；上滑打出「Q」。
- **JVM**：`SettingsEffectUatTest.aCharacterMadeFirstIsTheCornerAndTheSwipe`（Q 设为首选后 q 的角标是 Q，上滑打 Q）；设备上不跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testUserKeyLists（`key_lists` 里 q 的首选设成 ★：上滑打 ★；w 关掉：没有首选，上滑当点按打 w）；角标见 Rust `key_slots::the_users_lists_draw_their_firsts`。

### ST-22 [P1] 按键字符：添加、恢复默认
- **前提**：B0-设置，**按键 → 按键字符和快捷键**。
- **操作**：点 a 键，**添加字符** `α β ⒜`；回测试页长按 a 看；再回来点 a 键，点长按菜单里的 β 看；最后点 **恢复此键默认**。（β 的 **左移**、**删除** 是 ST-70，手工跑。）（仅 JVM）拼音键盘改成「14 键」，对 q 添加 `⒜`，回测试页长按 QW 选 ⒜；双拼键盘改成「九键」，**按键字符和快捷键 → 九键** 页对 2 添加 `⒉`，长按 2 选 ⒉。（仅 JVM）再点 q 键，在添加框里单独输入一个键盘内部码（如 U+F8C1）点确定：设备上手工输不进私用区字符，这一步只由 JVM 测试做。
- **预期**：长按 a 时弹出里有 α、β 和 ⒜（⒜ 这类带圈、带括号的字母数字是普通文字，可以设）；点 β 后它有一圈主题主色的轮廓，和首位那一项的颜色不同。恢复默认后没有了。14 键上的 ⒜、九键双拼上的 ⒉ 作为文字上屏，拼音行是空的（不当成按键码读）。单独一个内部码：输入框下提示「U+F8C1 是键盘内部用的按键码，不能设成按键字符。」，确定不起作用、对话框不关，什么也没存。（仅 JVM）一次加的里面有超过 16 个字符的（`zhangsan1990@gmail.com`）：不加，提示每项最多 16 个字；勾上「使用变量」的不受这条限制。
- **JVM**：`SettingsEffectUatTest.charactersAddedThenTheDefaultBack`（加了 α β ⒜ 后长按 a 有它们，恢复默认后没有）；`KotlinHostKeyboardTest.aCircledLetterLongPressedOnTheFourteenKeysIsTypedAsText`、`KotlinHostKeyboardTest.aParenthesisedDigitLongPressedOnShuangpinsNineKeysIsTypedAsText`（14 键长按 ⒜、九键双拼长按 ⒉：原样上屏，没有拼音）；`PopupOverridesFragmentTest$Dialog.aKeyCodeAloneIsRefusedAndTheDialogStays`（内部码单独输入：报错、对话框不关、设置不变）；`KeyCapsTest.theEnginesCapFadesItsWordsAloneAndOutlinesItsFace`（选中的一项有主色轮廓，单独时和叠在标记的轮廓上时都是）；设备上不跑。超过 16 个字符：`board/tests/key_lists.rs` 的 `an_item_too_long_is_said_and_not_added`、`PopupOverridesFragmentTest`。鸿蒙页面上的话：`KeySwipes.test.ets`。

### ST-70 [P1] 按键字符：选中的一项左移、删除
- **前提**：B0-设置，**按键 → 按键字符和快捷键**。
- **操作**：点 a 键，**添加字符** `α β ⒜`；点列表里的 β，用 **左移**，再点 **删除**；最后点 **恢复此键默认**。
- **预期**：点 β 后它有一圈系统主色的轮廓；左移后 β 和它左边那个字换了位置，轮廓跟着 β 走（β 已经在一行最左边时 **左移** 是灰的，改用 **右移**）；删除删掉的是选中的 β（α、⒜ 还在）。恢复默认后加的都没有了。
- 真机或模拟器上手工跑（左移、删除选中项没有 JVM 测试），不在自动跑里。

## 其他

### ST-25 [P1] 界面语言
- **前提**：B0-设置。
- **操作**：点 **界面语言** 看列表；选 English；看设置页；回测试页看空格键和工具栏；再改回"跟随系统"。在 youmo29（Android 10，系统语言中文）或 Android 10–12 的中文手机上再做一遍：选 English 后打开 **Voice input**（语音输入），看 **Voice pack**（语音包）那一行；英文手机上选 简体中文，再选「跟随系统」，转一次屏。
- **预期**：列表只有 跟随系统、简体中文、繁體中文、English 四项（没有 Deutsch、日本語 等别的语言）；设置页变成英文，键盘上的文字（空格键上的输入法名等）也是英文；打出来的字不受影响（打 nihao 还是「你好」）。Android 10–12 的中文手机上选 English 后，**Voice pack** 那一行也是英文（如「Current: basic voice (X-ASR)」或「No voice pack: import one in Resource packs」），不是中文。英文手机上选「跟随系统」后，设置页当场变回英文，不用退出再进；转屏后还是英文。Android 10–12 上选着 English 时恢复一份选了 简体中文 的备份，重新打开后设置页和键盘都是简体中文，列表里勾的也是它，再点 English 当场变英文。
- **JVM**：`AppLanguageUatTest.aRestoredLanguageIsThePagesTooFromTheNextStart`、`AppLanguageUatTest.theApplicationIsInTheLanguagePickedBeforeAppcompatIsTold`（都是 Android 12 及以下）、`SettingsMenuUatTest.theLanguagesOfferedAreFour`（列表只有四项，选 English 后应用语言是英文）、`AppLanguageUatTest.englishPickedTheKeyboardsOwnWordsAreEnglish`（中文手机上应用选了 English，键盘自己的字变成英文；Android 12 及以下的路径，13 起 Robolectric 没有应用语言的 LocaleManager）；打出来的字和界面语言无关（引擎不读它）；设备上不跑这条用例的脚本。Android 10–12 上应用语言只到 activity 的 resources、到不了 application 的，Robolectric 分不出来，所以 **语音输入** 页 **语音包** 那一行跟着应用语言走由 androidTest `VoiceSettingsLanguageDeviceTest.thePackRowIsInTheAppsLanguage` 在 youmo29（Android 10）上断言（中文手机上应用选 English，那一行是英文）；这一步也在 youmo29 上手工看一遍（`manual:`），其余设备上不跑。

### ST-26 [P1] 禁用动画
- **前提**：B0-设置，**外观 → 大小与样式** 最下面打开 **禁用动画**。
- **操作**：回测试页点工具栏最左边的 **›** 展开工具栏，再点它收起；再展开工具栏点剪贴板图标打开剪贴板面板，点左上角 **←** 回到键盘；在「长文本」框复制「公园」，看「已复制」怎么出来（先在没禁用动画时看一次作对照）。脚本录工具栏和面板时把动画时长缩放临时设为 5（每段过渡的帧多到数得清），录完设回 1。再关掉 **禁用动画**，在系统开发者选项里把 **动画程序时长缩放** 设为关（`settings put global animator_duration_scale 0`），重复展开工具栏和复制；做完设回 1。
- **预期**：工具栏的按钮直接出现和消失，没有滑入滑出的过渡（没禁用时是滑进来的）；剪贴板面板和键盘之间也是直接换过去，没有过渡动画；复制后「已复制」直接在原位、不透明出现（没有滑入淡入；没禁用时有）。系统移除动画时一样。
- **JVM**：提示那一条在 `UndoChipTest.withAnimationsOffItIsInPlaceAndOpaqueAtOnce`（禁用动画时一出来就在原位、不透明；开着时还在路上）；设备上只截图看（录屏分不出：提示的第一帧已经到了约四分之三）。工具栏和剪贴板面板在设备上按录屏的过渡帧判。

### ST-28 [P1] 通用输入里没有「中文标点」页
- **前提**：B0-设置，**通用输入**。
- **操作**：看各组的条目。
- **预期**：三组（所有输入法、中文输入法、拼音）照旧，没有「中文标点」这一项（0.6.1 删了这页，中文标点用自带的表）。
- **JVM**：`SettingsUatTest.everyInputMethodsPageAndTheSharedOnes`（通用输入的三组、没有标点那一项）；设备上不跑。

### ST-145 [P1] 从 0.6.0 升级：改过的中文标点表删掉，用自带的
- **前提**：0.6.0 装着，**通用输入 → 中文标点** 把 `,` 改成「、」；加一条自定义短语 `dz` →「北京市海淀区」。装 0.6.1 覆盖升级。
- **操作**：回测试页点底排的 **，**；打 d z；强停应用，再在 0.6.1 里打一次 **，**。
- **预期**：打出「，」（自带的），不是「、」；`dz` 照旧出「北京市海淀区」（只删标点表，别的不动）；强停后仍是「，」。只在第一次启动删一次。
- **JVM**：`HostConfigDirTest.anEditedPunctuationTableIsDeletedOnceOnTheUpgrade`（第一次启动删掉 `punctuation/punc.mb.zh_CN`、短语还在、之后读到的是自带表；第二次启动不再删）+ `.withTheDataNotWritableThePunctuationResetWaits`（升级那次外部存储不在：表不动、不记做过，下次有数据的启动再删）+ `.aTableNotDeletedIsTriedAgainAtTheNextStart`（删不掉：不记做过，下次启动再试）；ime-core `ConfigHomeTest`（删表出错也照样定下目录，别的读者等它做完才拿到目录）；设备上手工（要 0.6.0 的包）。

### ST-29 [P1] 开发者：实时日志、编辑器信息
- **前提**：B0-设置，**⋮ → 开发者**。
- **操作**：点 **实时日志**；返回，打开 **编辑器信息 (EditorInfo) 检查器** 开关；去测试页点「网址」框，展开工具栏点 **…**，点状态面板上方的 ⓘ（编辑器信息）。
- **预期**：日志页有滚动的日志并能导出；导出的日志开头有「Packs & Voice」一段（装了哪些资源包、语音用基础还是增强、语音的几项设置、处理器特性），没有路径和说过的话；检查器开着时 **…** 面板里多一个 ⓘ 按钮，点开列出当前输入框的信息，inputType 里有 TYPE_TEXT_VARIATION_URI。
- **JVM**：`DeveloperUatTest.theLiveLogOpensAndTheInspectorSwitchesOn`（点实时日志打开日志页，开关存下）、`DeveloperUatTest.theInspectorInTheStatusAreaListsTheFieldsInputType`（检查器开着时状态面板有 ⓘ，点开列出 TYPE_TEXT_VARIATION_URI）、`DeviceInfoTest`（日志开头的「Packs & Voice」：资源包、引擎、设置、处理器特性各一行，读不出的一项写 unreadable，别的照写）；设备上留作冒烟（日志页读的是真 logcat，滚动和导出只在设备上有）。

- **鸿蒙**：在 **关于 → 开发者**。日志是 App 和键盘自己记的（鸿蒙不让应用读系统日志），页上能 **清空**、**导出**；开着 **编辑器信息检查器** 去点首页「网址」框再回来，页上列出 inputPattern「URI (6)」。日志里没有框所在的应用名和提示文字：`harmony/entry/src/test/FieldInfo.test.ets`、youmo-engine-ohos 的 `journal` 测试、harness 的 `FieldHarness.theLogHasTheFieldAndNothingTyped`；页面手工看。

- **iPhone**：在 **关于 → 开发者**。日志同鸿蒙，是 App 和键盘自己记的；键盘的那些要有完全访问。检查器开着时键盘的 **⋯** 面板里多一个 ⓘ，点开列出 keyboardType「URL (3)」：`JournalTests`、`FieldTests`、harness `BoardsHarnessTests/testTheFieldInspector`，页面 `testDeveloperPage`。

### ST-31 [P1] 关于
- **前提**：B0-设置，**⋮ → 关于**。
- **操作**：看页面；点"第三方库许可证"。
- **预期**：有版本号、提交时间、内置数据的版本、本机处理器、源代码、隐私政策、许可；许可证页列出第三方库，其中有手写识别模型几行：「…用 Make Me a Hanzi 的笔画（来自文鼎字体）和开源字体训练」、「…Make Me a Hanzi 没有的字用 AnimCJK 的笔画（来自文鼎字体）」，和 OFL-1.1 下的三款训练字体 全字库正楷体、霞鹜臻楷 Slab GB、朱雀仿宋（`app/licenses/credits.json`）。
- **JVM**：`SettingsMenuUatTest.aboutListsVersionsSourceAndLicenses`（有版本号、提交、编译时间、内置数据、本机处理器、源代码、隐私政策、许可，许可证页打得开）；设备上不跑。

- **鸿蒙**：「构建 Git 哈希」点了打开那次提交的页面；手工看。

### ST-199 [P1] 关于页的「本机处理器」和性能档位的自动一致，重启后不变
- **前提**：B0-设置（新装，性能档位没改过）。
- **操作**：打开 **⋮ → 关于**，记下 **本机处理器** 一行；打开 **通用输入**，看 **性能档位** 的摘要；`adb shell am force-stop <包名>` 后再打开这两页。
- **预期**：本机处理器写着「X档 · N 核（M 大）· 有/无 dotprod · 内核 …」（各核一样快时没有「（M 大）」，检测时有核离线、因此定为中档时末尾写「检测时 K 核离线」，读不到处理器信息时是「中档 · … · 读不到处理器信息」，连核数也读不到时没有「N 核」）；性能档位摘要是「自动：根据 CPU 性能推荐（本机：X）」，两处的 X 相同（读不到处理器信息时也是「（本机：中）」，原因只在关于页写）；重启后两行都不变。「内核 …」是引擎用的那个（引擎造好以前按性能档案；Rust 引擎只在性能档案选了 SDOT 而自测还没过时自己按处理器报的选，选出的也一样）。logcat 里有一行 `device: auto=… source=probed`（第一次）或 `source=stored`（之后）。
- **JVM**：`DeviceSummaryTest`（6T 的画像：「中档 · 8 核（4 大）· 无 dotprod · 内核 MLAL」，摘要「自动：根据 CPU 性能推荐（本机：中）」；读不到 MIDR 的画像：「中档 · 8 核（4 大）· 无 dotprod · 内核 MLAL · 读不到处理器信息」，摘要同样是「自动：根据 CPU 性能推荐（本机：中）」）；模拟器上手工做。

- **鸿蒙**：**关于** 的 **本机处理器** 由 youmo-engine-ohos 的 `device_door` 测试断言；手工看重启后不变。

## 拼音的键盘

### ST-40 [P1] 拼音页的「键盘」
- **前提**：B0-设置。
- **操作**：**输入法 → 拼音** 看「键盘」；**通用输入** 看「拆字」「错拼和按偏的键」「中英混输」；回到拼音页把「键盘」改成「14 键」，回测试页点「普通文本」框。
- **预期**：「键盘」默认是「全键盘」，说明写着实体键盘仍按全拼打。「拆字」在通用输入里，说明的「不适用」只有注音两种（14 键长按 UI 选 U 也能拆字，PY-177；「中英混输」见 ST-198）；「错拼和按偏的键」的说明里没有拼音 14 键、双拼 14 键（都按落点纠；11-16 起注音九键也纠，这一项没有「不适用」了）。回到框里马上就是 14 键，不用重启。
- **JVM**：`SettingsUatTest.pinyinsKeyboardOnItsPageAndTheSharedOptionsSayingFourteenKeys`（默认全键盘、说明写实体键盘、拆字和中英混输的说明里不适用的都是注音两种、纠错的说明里没有拼音 14 键和双拼 14 键，改成 14 键存下）、`KeyboardChoiceUatTest.theFourteenKeysChosenAreThereAtTheNextFocus`（下一次聚焦就是 14 键，编码行 32dp）；设备上不跑。

### ST-198 [P1] 「中英混输」在通用输入里，全拼、双拼和九键、14 键、18 键都适用
- **前提**：B0-设置。
- **操作**：**通用输入** 看「中英混输」的说明。
- **预期**：说明里写着全拼和双拼都能打、九键、14 键、18 键上也能打；最后一行是「不适用：拼音 · 注音九键、拼音 · 注音全键盘。」，没有拼音九键、14 键、18 键和双拼九键；开关没有隐藏。
- **JVM**：`SettingsUatTest.pinyinsKeyboardOnItsPageAndTheSharedOptionsSayingFourteenKeys`（中英混输的说明以只列注音九键、注音全键盘的「不适用」一行结尾）；设备上不跑。

### ST-242 [P1] 「中英混输」挪到通用输入后沿用原来的开关
- **前提**：B0-设置；升级前（或恢复的备份里）在拼音设置页关掉了 **中英混输**。
- **操作**：打开 **通用输入**，看「中英混输」；点它打开，回测试页切到双拼（小鹤）打 w o d e i p h o n e，再切到拼音打同样的键。
- **预期**：通用输入里「中英混输」是关着的（沿用原来的值，不因为挪了地方变回默认的开）；打开后存下，双拼和全拼都出「我的iPhone」；拼音页、双拼页上都没有这一项。
- **JVM**：`SettingsUatTest.latinWordsTurnedOffOnThePinyinPageBeforeStayOffOnTheSharedPage`（存着 LatinWords=False 时通用输入页显示关着，点开后存成 True）、`InputMethodSettingsTest.latinWordsAreSharedByPinyinAndShuangpinAndNoUseToZhuyin`（:app:testDebugUnitTest，只在通用输入页、不在拼音和双拼页）、`ShuangpinLatinUatTest.chineseAndEnglishMixedInEverySchemeOnEveryKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### ST-41 [P1] 选了 14 键，只在拼音里编码行变高
- **前提**：B0-设置，添加「五笔」「双拼」。
- **操作**：回测试页点「普通文本」框，在拼音（全键盘）上点 n i，量编码行（`code_row_text` 的高度）；回设置把拼音的「键盘」改成「14 键」，回测试页点 BN UI 量编码行和键盘总高；按 🌐 依次换到英文、五笔，每次量编码行和键盘总高，再换回拼音量总高；改回「全键盘」再量编码行。再把双拼的「键盘」改成「18 键」，在双拼上点 BN IO 量编码行，按 🌐 换到英文、五笔，每次量编码行；改回「全键盘」。
- **预期**：全键盘时编码行 18dp；14 键时 32dp，键盘总高（编码行上沿到键盘下沿）比全键盘时高 14dp，键本身不变高。换到英文、五笔时编码行是 18dp，键盘总高和拼音全键盘时一样；换回拼音又是 32dp 的总高。打字中编码行不变高。改回全键盘后又是 18dp。双拼 18 键时同样：双拼 32dp，英文、五笔 18dp。
- **JVM**：`GroupedKeyboardUatTest.theCodeRowIsTallOnlyInPinyinOnTheFourteenKeys`（全键盘 18dp；14 键 32dp、总高多 14dp、键不变高；英文、五笔 18dp 且总高同全键盘；打字中不变；双拼 18 键 32dp、英文五笔拼音 18dp）；设备上不跑。

### ST-42 [P1] 双拼页的「键盘」
- **前提**：B0-设置，添加「双拼」。
- **操作**：**输入法 → 双拼** 看「方案」和「我的双拼方案」下面的「键盘」；改成「18 键」，回测试页点「普通文本」框，换到双拼，点 BN IO，量编码行（`code_row_text` 的高度）；回设置改成「九键」，回测试页点 6 4 量编码行；改回「全键盘」。
- **预期**：「键盘」默认是「全键盘」，可选 全键盘 / 18 键 / 14 键 / 九键（方案是微软时没有 14 键，见 SP-26），说明写着九键上重码多、实体键盘仍按全键盘打。改了回到框里马上就是那个键盘，不用重启。18 键时编码行 32dp，右边有音节条；九键时编码行也是 32dp，没有音节条（音节在左边那一列）。**通用输入** 的 **在键上划** 下面只写着选了哪个。
- **JVM**：`SettingsUatTest.shuangpinsKeyboardUnderItsScheme`（方案下面是我的双拼方案、键盘，默认全键盘，四选一，说明照写，在键上划只写选了哪个）、`KeyboardChoiceUatTest.shuangpinsEighteenThenNineKeysChosenAreThereAtTheNextFocus`（下一次聚焦就是 18 键、九键，编码行都是 32dp）；音节条在哪见 `KeyboardWindowTest`；设备上不跑。

### ST-43 [P1] 0.5 的滑行输入、笔画筛选两个开关带进「在键上划」
- **前提**：三台装着 0.5.x 的手机，**通用输入** 里分别开着 **滑行输入**、开着 **笔画/声调筛选**、两个都关着，升级到这一版。
- **操作**：三台都打开 **通用输入** 看 **在键上划**。再把一份两个开关都开着的备份（只有手改才会这样）导入到第三台，重启输入法后再看。
- **预期**：三台依次是 **滑行输入**、**笔画筛选**、**关**。导入那份备份后第三台是 **滑行输入**。旧的两个开关不再出现。
- **JVM**：`AppPrefsTest.theTwoSwitchesMoveOverToKeyDrawing`（滑行开、笔画开、都关、都开算滑行、只有 0.4 的滑行键、没设、新键已设照旧、存成别的类型不崩，旧的两个键都删掉）；真的升级由发版时 PR-14 的覆盖安装带过。

### ST-44 [P1] 通用输入 → 网址和邮箱
- **前提**：B0-设置，在「邮箱」框打过 zhang@qq.com 和 li@163.com（各离开一次）。
- **操作**：**通用输入**，看「所有输入法」下面的「网址和邮箱」，点进去；点「记住打过的邮箱地址」关掉再打开；点 li@163.com 删掉，点「全部清空」确定；点「邮箱后缀」，点 + 添加 `@Work.CN`，再添加 abc 和 qq.com，把 work.cn 拖到最前，菜单里「重置」确定；点「网址后缀」添加 io，向左滑掉第一项。
- **预期**：页面上有两个列表的入口（下面列出当前的后缀）、开关（默认开）、记住的地址；删掉的地址不再出现，清空后显示「还没有」。添加 @Work.CN 存成 work.cn；abc（不是域名）和 qq.com（已有）加不进去；拖动后候选栏顺序跟着变；重置回到默认七个。网址后缀 io 存成 .io。改了马上生效，不用重启。
- **JVM**：`AddressSettingsUatTest.theAddressPageItsListsAndRememberedAddresses`（入口在通用输入第一组；摘要、开关、删一个、清空；添加、拒绝、拖动、重置；网址加点、滑掉一项）；设备上不跑。

### ST-45 [P1] 九键的设置是各输入法页里的一栏「九键」；「按键」里没有
- **前提**：B0-设置，拼音、双拼、英文的键盘都是全键盘。
- **操作**：点 **按键** 看一遍；返回，点 **输入法 → 拼音**，看「键盘」下面；把「键盘」改成「九键」，不离开这一页再看；把 **连按选字母** 改成"慢"；把「键盘」改回「全键盘」再看；再改成「九键」，点 **按键字母**。点 **输入法 → 英文**，看「键盘」和下面的行；改成「九键」再看。点 **输入法 → 双拼**，把「键盘」改成「九键」再看。
- **预期**：**按键** 页里没有 九键键盘、连按选字母、按键字母、按键长按。拼音页全键盘时没有「九键」一栏；选了九键，「键盘」下面马上出现一栏「九键」，里面是 连按选字母、按键字母（不用再点一层菜单；没有按键长按，九键的长按在 **按键字符和快捷键** 的九键里）；改回全键盘，这一栏马上不见；点 **按键字母** 进的是按键字母的编辑页。英文页的「键盘」默认「全键盘」，可选 全键盘 / 九键；全键盘时没有「九键」一栏和「九键英文打法」；选了九键后出现一栏「九键」，依次是 九键英文打法、连按选字母、按键字母，**连按选字母** 是拼音页刚设的"慢"（同一个设置）。双拼页选了九键后没有「九键」一栏（九键双拼的字母跟方案走、不连按，长按在 **按键字符和快捷键** 的九键里）。
- **JVM**：`SettingsUatTest.theNineKeysSettingsAreASectionOfEachKeyboardsPage`（按键页没有；拼音页选九键后键盘下面马上是一栏九键，整栏只有连按选字母、按键字母两项，改回全键盘就没有，按键字母进它的页；在拼音页设的连按英文页一样；英文页两选一、默认全键盘，九键时整栏是九键英文打法和那两项；双拼页没有九键一栏；截图 keys、pinyin_nine_keys、english_nine_keys）；设备上不跑。

### ST-46 [P1] 在键上划是一个单选
- **前提**：B0-设置。
- **操作**：打开 **通用输入**，看 **在键上划**；点开它，选 **笔画/声调筛选**；返回再进来看。
- **预期**：默认 **关**，下面只写着选了哪个，没有别的说明。点开是单选：滑行输入、笔画筛选、关（0.6.1 起没有「键盘手写」：手写是工具栏的开关）。选了笔画/声调筛选，下面马上写着笔画筛选；返回再进来照旧。
- **JVM**：`SettingsUatTest.keyDrawingIsOneListOfItsChoices`（三项、默认关、摘要只是选项、选了存下、再进来照旧）；输入法页的同一行见 `InputMethodSettingsScreenTest.keyDrawingIsOneChoiceSummarizedByItself`；设备上不跑。

### ST-47 [P1] 搜到藏起来的九键设置、网址邮箱的一行，跳到能看到它的地方
- **前提**：B0-设置，拼音的 **键盘** 是全键盘（九键一栏不显示）。
- **操作**：点 🔍，输入「连按选字母」，点 **输入法 → 拼音** 下的那条结果；返回，搜「邮箱后缀」，点结果。
- **预期**：第一条打开拼音页，闪一下 **键盘** 那一行（选成九键才有这一项）。第二条打开 **通用输入 → 网址和邮箱**，闪一下 **邮箱后缀**。
- **JVM**：`SettingsIndexTest.aNineKeysSettingFoundAlsoNamesTheKeyboardRowThatShowsIt`（搜到的九键设置带着显示它的「键盘」一行）、`SearchHighlightTest.aHiddenSettingPointsAtTheRowThatShowsIt`（藏着的设置闪的是显示它的那一行）、`SettingsMenuUatTest.searchingFindsTheNineKeysAndTheAddressRows`（两次搜索点结果后打开的页和闪的行）；设备上不跑。
- **iOS、鸿蒙**：iOS：`SettingsSearchTests/testAHiddenRowIsShownByWhatShowsIt`；鸿蒙：`SearchHarness/aResultIsTappedLitAndBackAmongTheResults`（鸿蒙的键盘那一行叫 **拼音键盘**）。

### ST-156 [P0] 搜选项名：搜「笔画/声调筛选」第一条就是在键上划的那个选项，搜旧名「笔画筛选」也找得到
- **前提**：B0-设置。
- **操作**：点 🔍，输入「笔画筛选」，看结果；改成「笔画/声调筛选」，点第一条。
- **预期**：搜「笔画筛选」（0.8.1 前的名字）依次是「笔画筛选方式」、「笔画/声调筛选」（下面写「通用输入 › 所有输入法 › 在键上划 · 选项 · 也叫 笔画筛选」）、「首页至少几个单字」（写「也叫 笔画筛选」）、「笔画：横、竖、撇、点、折」（写「上滑或下滑的命令 · 也叫 笔画筛选」）、「筛选灵敏度」（写「也叫 笔画筛选灵敏度」），共五条。搜「笔画/声调筛选」第一条是在键上划的那个选项；点它打开通用输入，「在键上划」那一行闪一下；没有自动弹出选择框。
- **JVM**：`SettingsMenuUatTest.searchingAChoiceOpensItsSetting`（五条的标题、顺序和第二行；点第一条打开通用输入、指着在键上划、没有对话框）、`SettingsIndexTest.strokeFilterIsFoundByItsFormerNameInEachLanguage`（简、繁、英三种语言下的 id 和别名）、`SettingsMenuUatTest.theLanguageRowGoesBackToTheHomePage`（搜「界面语言」点了回到已有的首页，不多一层）；设备上不单跑：闪由 `SearchHighlightTest` 管，搜索二期合入后的设备轮次里顺带看一次。
- **iOS、鸿蒙**：选项找到它的行由共用的 Rust 索引管（`youmo-settings`）；搜 **文字包** 回到已有的首页，那一栏闪一下。iOS：`testSearchFindsThePack`；鸿蒙：`SearchHarness/thePackIsOnTheFirstPage`。

### ST-157 [P1] 搜按键命令：打开按键字符和快捷键，提示怎么选
- **前提**：B0-设置。
- **操作**：点 🔍，输入「横竖撇点折」，点「笔画：横、竖、撇、点、折」；返回，再搜「复制」，点「复制」那条命令；等 30 秒，点「知道了」；返回，再点一次「复制」，按返回回到搜索页。
- **预期**：两次都打开「按键字符和快捷键」，底部提示分别是「点一个键，展开「上滑」或「下滑」，点「换」，选 五个笔画命令（笔画：横…笔画：折）之一」和「…选 复制」；提示一直留着（过 30 秒还在），点「知道了」收起；再打开一次后按返回回到搜索页，提示也不在了。
- **JVM**：`SettingsMenuUatTest.searchingAKeyCommandOpensTheKeysPageWithAHint`（两次打开的页和底部提示的字；过 30 秒提示还在、点「知道了」收起、再打开后按返回回到搜索页提示不在）、`SettingsIndexTest.everyCommandIsFoundOnThePageOfTheKeysSwipes`（20 条命令，五个笔画一条）；设备上不跑。
- **iOS、鸿蒙**：同样，提示在页底。iOS：`testSearchSaysHowACommandIsSet`；鸿蒙：`SearchHarness/aCommandSaysHowAKeyIsGivenIt`。

### ST-158 [P1] 搜别称：用户的叫法也找得到
- **前提**：B0-设置。
- **操作**：点 🔍，依次输入「震动」「罕见字」「夜间模式」「键盘高度」，每次看结果。
- **预期**：「震动」第一条是「按键时振动」，下面带「也叫 震动」；「罕见字」第一条是「生僻字屏蔽」；「夜间模式」第一条是「跟随系统深色模式」；「键盘高度」第一条是「键盘高度」，结果里没有「紧凑」「标准」这些选项。
- **JVM**：`SettingsMenuUatTest.searchingBySynonym`（四次搜索的第一条和「也叫」；键盘高度不带它的选项）、`SettingsIndexTest.everyIdWithOtherNamesIsIndexed`（别称表的每个 id 三种语言都在索引里，三份 xml 的组一样）；设备上不跑。
- **iOS、鸿蒙**：iOS：`SettingsSearchTests.testOtherNames`；鸿蒙：`SearchHarness/whatIsFoundByWhichWords`。

### ST-159 [P2] 繁体、英文界面也搜得到选项
- **前提**：B0-设置，界面语言先后改成繁体中文、English。
- **操作**：繁体下搜「筆畫篩選」，英文下搜「stroke filter」。
- **预期**：繁体五条，顺序同 ST-156，第二条是「筆畫/聲調篩選」（在鍵上劃的選項）；英文第一条「Stroke/tone filter」（Drawing on keys 的选项），第二条「Stroke filter mode」，最后多一条「No editing swipes while typing」。
- **JVM**：`SettingsMenuUatTest.strokeFilterFindsTheSameInTraditionalChinese`、`strokeFilterFindsTheSameInEnglish`，`SettingsIndexTest.strokeFilterIsFoundByItsFormerNameInEachLanguage`；设备上不跑。

### ST-165 [P1] 搜一块键盘、一个按钮：打开按键字符和快捷键，换到那块键盘，闪一下
- **前提**：B0-设置。
- **操作**：点 🔍，输入「注音」，点「注音九键」（下面写「虚拟键盘 › 按键字符和快捷键」）那条；返回，再搜「翻转上下滑」，点结果。
- **预期**：第一条打开按键字符和快捷键，选中的是注音九键（下面键盘卡片的标题是注音九键），注音九键那张卡片闪一下（按下的样子，半秒多就恢复）。第二条打开同一页，「翻转上下滑」按钮闪一下，什么都没改。
- **JVM**：`SettingsMenuUatTest.searchingAKeyboardOrAButtonOfTheKeysPageGoesToIt`（打开的页、闪的是注音九键的卡片和翻转上下滑按钮）、`SettingsPagesTest.everyTappableTextOnAHandPageIsSearched`（页上每个有字的按钮、卡片都搜得到，搜到的都闪得出来，多选时的也算）、`SearchHighlightTest.aControlFlashesUnderAVeilForAMoment`；设备上也跑（只看打开的页和选中的键盘，闪看截图）。

### ST-166 [P1] 搜生僻字的一组：回到四张卡片，那一组闪一下
- **前提**：B0-设置，文字包已导入。
- **操作**：点 🔍，输入「繁体」，点「繁体字」（下面写「词库与短语 › 生僻字屏蔽」）那条。
- **预期**：打开生僻字屏蔽，读完字表后是四张组卡片（没有打开繁体字的网格），繁体字那张闪一下；开关和每组的屏蔽都没变。
- **JVM**：`RareCharsPageUatTest.searchingAGroupOpensThePageAtItsCard`（点结果后闪的是 TRAD 那张卡片，四张都在）、`SearchHighlightTest.aControlIsWaitedForUpToThirtySeconds`（字表读得慢也等到 30 秒）；设备上也跑。

### ST-167 [P2] ↶ 和 ⋮ 里的项：结果下面写它在哪
- **前提**：B0-设置。
- **操作**：点 🔍，输入「全部恢复默认」，看结果，点按键字符和快捷键下面那条；返回，搜「撤销」。
- **预期**：「全部恢复默认」有几条（按键字符和快捷键、生僻字屏蔽、工具栏按钮……），各自下面写所在页和「· 右上角 ⋮ 里」；点按键字符和快捷键那条打开那一页，不闪、不弹 ⋮、什么都没恢复。「撤销」的结果下面写「· 标题栏右上的 ↶」。
- **JVM**：`SettingsMenuUatTest.anActionOfThePagesMenuSaysWhereItIs`；设备上不跑。
- **iOS、鸿蒙**：没有「撤销」的结果。iPhone 的「全部恢复默认」写「右上角 ⋯ 里」；鸿蒙的在页面上，打开后闪一下，只有工具栏按钮的「恢复默认」写「右上角」。iOS：`SettingsSearchTests.testWhatIsInATitleBarSaysWhere`；鸿蒙：`SearchHarness/whatIsFoundByWhichWords`。

### ST-168 [P2] 手画的页上的一行：词库与短语、开发者、关于这些页的行也搜得到
- **前提**：B0-设置。
- **操作**：点 🔍，输入「实时日志」，点结果；返回，搜「导入的词」，点结果。
- **预期**：第一条在结果里排得靠后（开发者的都比别处的低一档），打开开发者页，「实时日志」那一行闪一下。第二条打开词库与短语，「导入的词」那一行闪一下。
- **JVM**：`SettingsMenuUatTest.aRowOfAPageDrawnByHandIsPointedAt`（打开的页和指着的行）、`SettingsPagesTest.everyTappableTextOnAHandPageIsSearched`（这些页的每一行都有 key、都搜得到）；设备上不跑。
- **iOS、鸿蒙**：每个能搜到的结果都打开一次，看它那一行亮没亮。iOS：`SettingsSearchTests.testEveryResultHasAPageAndARow`；鸿蒙：`SearchHarness/everyResultHasAPageAndARow`。

### ST-169 [P2] 搜内置主题的名字：打开外观的主题页，那张主题闪一下
- **前提**：B0-设置。
- **操作**：点 🔍，输入「Pixel」，点「Pixel」（下面写「外观」）那条。
- **预期**：打开外观，在「主题」页签上，Pixel 那张主题滚到看得见的地方闪一下；用着的主题没变。
- **JVM**：`SettingsMenuUatTest.aBuiltInThemeIsFoundByItsName`、`SettingsPagesTest.everyBuiltInThemeIsRevealed`（四个内置主题都找得到、都闪得出来）；设备上也跑。

### ST-248 [P1] 按键页：三条链接在最上面，下面分三组，没有语音的设置
- **前提**：B0-设置。
- **操作**：打开 **按键**，从上往下看一遍；把系统语言换成英文再打开 **按键** 看一次，回测试页看键盘；换回中文再看键盘。
- **预期**：最上面是三条链接行 **按键字符和快捷键**、**工具栏按钮**、**手势**；下面三组：**键面**（按键时弹出显示字符、中文键盘字母大小写），**长按和滑动**（长按延迟、滑动方向、滑动图标位置、打字时不触发编辑类滑动），**空格和语言键**（长按空格、滑动空格移动光标、显示语言切换键）。页上没有语音的设置（说话时暂停播放、句末句号、语音写法、语音包都在 **语音输入** 页）。英文下顺序一样。两次换语言后键上的字、空格上的字和换之前一样居中，没有被截断或偏到一边。
- **JVM**：`SceneMeasurerLanguageTest.anotherLanguageMeasuresAnew`（换了语言，键上的字重新量）、`KeysSettingsGroupsTest.inChineseTheLinksOnTopThenThreeGroups`、`.inEnglishTheSame`（两种语言下的组和行序，页上没有语音的行）；设备上跑中文的组和行序，换语言只在 JVM 上断言。

### ST-250 [P1] 语音输入页：没有语音包时卡片说明、设置灰掉，导入后马上能用；搜旧名找得到
- **前提**：B0-设置，没导入语音包（`uat.py run --no-voice`）。
- **操作**：看首页 **语音输入** 那一行；打开 **语音输入**，看顶上的卡片和下面几行；点 🔍 搜「写法」，点 **语音写法**（下面写「语音输入 › 写出来的字」），点 **+** 加一条：说法「微信」、写法「wx」；回到 **语音输入**，不离开这一页导入基础语音包（脚本走 debug 包的导入接口）；再看一遍，返回首页看那一行。点 🔍 搜「句末句号」，点它（下面写「语音输入」）；再搜旧名「语音识别」，点「语音包」（下面写「语音输入」）那条；再搜「语音」，看结果的顺序（截图）。回到 **语音输入**，点 **怎么开始说话**。
- **预期**：没有语音包时首页那一行写「没有语音包：导入后才能用」；页顶卡片写「导入语音包后才能使用语音输入」和「语音包是可选的，下载地址见发布说明」，按钮是 **导入语音包**；**语音包**（写「没有语音包：在「资源包」里导入」）和 **怎么开始说话** 能点，**说话** 组的 **说话时暂停播放**、**写出来的字** 组的 **句末句号**、**语音写法**、**改错后问要不要记住** 灰掉；灰的行被搜到时照样闪一下（盖一层浅色）。导入后不用重开页面：卡片不见，四行能点，**语音包** 写「当前：基础语音（X-ASR）」；首页那一行写「基础语音 · 句末句号、语音写法、暂停播放」。没有语音包时从搜索打开的 **语音写法** 页照常能改：**单位写成符号** 不灰，加的那条列成「微信 → wx」；导入语音包后再打开 **语音写法**，它还在。搜「句末句号」打开语音输入页、那一行闪一下；旧名「语音识别」找到 **语音包**，打开语音输入页、那一行闪一下。搜「语音」时同一档里名字短的在前（docs/settings.md「搜索」），**语音包** 可以排在前面；四个字的里 **语音输入** 页本身排在同名的「语音输入」（**按键 › 长按空格** 的选项、**按键字符和快捷键** 的命令）最前，它们挨在一起，**语音写法** 排在它们之后。**怎么开始说话** 写「按住空格说话，或点工具栏的麦克风」（默认），点它打开 **按键**，**长按空格** 那一行闪一下。
- **JVM**：`VoiceSettingsFragmentTest.withoutTheVoicePackTheCardSaysSoAndTheSettingsAreGreyed`、`.aPackImportedWhileThePageIsOpenLightsItAtOnce`、`.theRowsOpenTheirPages`、`.inChineseTheRowsAndGroupsInOrder`、`.inEnglishTheSame`、`MainFragmentVoiceRowTest.theRowSaysWhichVoiceOrWhyNone`、`SearchHighlightTest.aGreyedRowFlashesUnderAVeilAndALitOnePressed`、`SettingsIndexTest.theRenamedRowsAreFoundByTheirNamesOldAndNew`；设备上跑没有包、导入、首页那一行、没有包时从搜索打开语音写法加一条（导入后还在）、两次搜索和闪一下、搜「语音」的顺序（检查并截图）、怎么开始说话跳过去，英文只在 JVM 上断言。

### ST-249 [P2] 按键字符和快捷键的宠物卡片：说明、全部恢复默认和 ↶
- **前提**：B0-设置（内置主题，没有宠物）；先在这台设备上跑一次 `uat.py run --ids MN-34`，让 `uat-pet-above.theme` 留在 下载 里（它不在 fixtures 里，由 `scripts/19-motion-notices.py` 现做；跑完导入的主题删了，文件还在）。
- **操作**：**按键 → 按键字符和快捷键**，点最后一张 **宠物** 卡片，看三行和卡片上的说明。再从 下载 导入并选用 `uat-pet-above.theme`，回到宠物卡片，把 **轻点** 设成「全选」；点右上角 ⋮ → **全部恢复默认**，确定；再点标题栏的 ↶。
- **预期**：主题没有宠物时，**轻点**、**双击**、**划一下** 三行是灰的，卡片上写「当前主题没有宠物：换成带宠物的主题后才用得上」。选用那个主题后三行能点；轻点设成全选后那一行描边，卡片右上角是 1。全部恢复默认以后轻点回到「不做什么」、不描边，角上没有数，宠物拖过的位置不变；点 ↶ 后轻点又是「全选」、角上又是 1。手势是更新的版本设的（这一版读不全）时全部恢复默认不动它们（只在 JVM 上断言）。
- **JVM**：`PopupOverridesFragmentTest.PetActions.theCardIsLastAndGreyedOnlyWhereTheThemeHasNoPet`、`theCardIsOnWhereverThePetStands`（角上、候选栏右边、开关关掉的上方宠物三行都能点）、engine-binding `RustKeyPageTest.resetAllLeavesTheSwipesAndALaterVersionsStores`（全部恢复默认清掉这一版的手势，新版本设的留着）；卡片上的其余几步手工跑（`manual:`）。

### ST-194 [P2] 码表的 键盘 一行：每个码表页都有，搜得到
- **前提**：B0-设置；添加 5 个码表。
- **操作**：点 🔍，输入「键盘」，点五笔下面那条；换成 18 键，返回看仓颉的 **键盘**。
- **预期**：五个码表页各有一条「键盘」，点五笔那条打开五笔的设置页，那一行有 全键盘、18 键、14 键、九键；换了五笔的，仓颉还是全键盘。
- **JVM**：`SettingsIndexTest.eachTablesKeyboardIsFound`；设备上不跑。
- **iOS、鸿蒙**：iOS：`SettingsSearchTests.testEachTablesKeyboard`；鸿蒙：`SearchHarness/whatIsFoundByWhichWords`。

### ST-48 [P0] 编码行浮在键盘上方：打字时出现，点得到，浮条外点到应用
- **前提**：B0（新装，**外观 → 大小与样式 → 编码行** 是默认的「浮在键盘上方」）。
- **操作**：回测试页点「普通文本」框，没打字时看键盘顶；点 n i h a o，看拼音显示在哪；点浮条上 ni 和 hao 之间；点浮条正上方 20dp、浮条右边 20dp 的网页空白处；按空格上屏后再点原来浮条的位置。浅色、深色主题各看一次全拼、14 键、九键、双拼 18 键。
- **预期**：没打字时键盘顶就是工具栏顶，没有空着的编码行。打字时拼音在一小条里，贴在候选栏左上角外面，盖在网页上，宽度跟着字，上边两个角圆，底色和候选栏一样、略透明；网页本身没有跳动。点浮条中间光标移到那里。浮条外面（上方、右边）点到的是网页。上屏后浮条消失，原来的位置点到网页。
- **JVM**：`FloatingCodeStripUatTest.theStripComesWithTheFirstKeyAndGoesWithTheCode`（出现、位置、24dp、消失）、`aTapOnTheStripPutsTheCursorInTheCode`（点浮条移光标）、`dockedTheStripTakesTouchesAndTheAppTheRest`（应用排到键盘顶为止；触摸区是键盘加浮条，浮条上方、右边不在里面；浮条消失后回到整块）、`theStripOnEachKeyboardLightAndDark`（截图）。
- **设备**：浮条的点按真的到了输入法窗口、浮条外的点按到了应用（触摸区，`dumpsys input` 里输入法窗口的 touchableRegion）。

### ST-49 [P1] 浮条里有音节条；换键盘时键盘高度不变
- **前提**：B0-14键。
- **操作**：点 BN UI，看浮条；点浮条右边的 ni；换到拼音全键盘、九键，各打几个键，量键盘总高；**编码行** 改成「嵌在键盘里」再量。
- **预期**：浮条 32dp 高，拼音在左、音节在右，点音节定下它。全键盘、14 键键盘总高一样（工具栏顶到键盘底），比嵌在键盘里时矮 18dp（14 键矮 32dp），按键本身不变高。九键的浮条只有拼音（24dp），音节在左边那一列。
- **JVM**：`FloatingCodeStripUatTest.theSyllablesAreInTheStripBesideTheCode`、`theKeyboardIsAsHighOnEveryKeyboardAndLowerThanEmbedded`；嵌在键盘里的高度见 ST-41。

### ST-50 [P1] 浮条跟着单手、悬浮的键盘
- **前提**：B0-设置。
- **操作**：开 **单手模式**（靠右），点 n i；关掉单手，开 **悬浮键盘**，点 n i；把悬浮键盘拖到屏幕最上面，再点 n i。
- **预期**：单手时浮条左边对齐键盘左边（不是屏幕左边）。悬浮时浮条贴在悬浮键盘左上角外面，点得到；拖到最上面时浮条在键盘下边外面，下边两个角圆。拖动中浮条先藏起来，停下后出现。
- **JVM**：`FloatingCodeStripUatTest.oneHandedTheStripIsAtTheBoardsLeft`、`floatingTheStripIsOutsideTheKeyboardAndUnderItAtTheTop`（位置、触摸区、截图）；设备上不跑。

### ST-58 [P1] 按键样式：每项盖过主题，改回跟随主题回到主题的样子
- **前提**：B0-设置；"下载"里有 `flat-round.theme`，从仓库的测试主题做：解开 `web/theme-maker/test/testdata/from-app.theme`，把 `from-app.json` 里的 `name` 和所有文件名里的 `from-app` 都换成新名字（json 里对文件的引用一起换；两个主题有同名文件时后导入的被拒），json 也改成 `<新名字>.json`，按下面改字段，再把这些文件放在 zip 顶层打包成 `<新名字>.theme`（例如 `python3 -c` 里用 `zipfile` 读改写，和 `uat/scripts/14-settings.py` 的 `push_theme` 一样）；`keys.blocks` 改成 `false`、`keys.radiusDp` 改成 24（最大）、`bar` 改成 `{"type":"transparent"}`；**主题 → 新增主题** 导入并选用。
- **操作**：**大小与样式 → 按键样式**：**按键圆角** 选「直角」，回测试页看键盘；**按键边框** 选「有边框」再看；**横向间距**、**纵向间距** 都选「宽松」再看；几项还盖着时长按这个主题 **导出**；都改回「跟随主题」再看；删掉这个主题，导入刚导出的 `.theme`，选用再看。再换内置的 Pixel 深色（分块、栏透明），**按键边框** 选「无边框」看候选栏，改回「跟随主题」。
- **预期**：四项默认都是「跟随主题」。选直角后键角是方的；有边框后键成一块块的；宽松后键间距变大；改回跟随主题后回到主题的平铺、大圆角；导入的导出主题还是平铺、大圆角（设置没写进主题），主题列表的缩略图一直照主题画。Pixel 深色选无边框后键平铺、候选栏是栏色，改回后键成块、候选栏透明。
- **JVM**：`KeyStyleThemeTest.aChoiceIsOverTheThemeAndFollowingIsTheThemesOwn`（选了的盖过主题、主题自己的不变、改回跟随主题是主题的 look）、`changingOneTellsTheKeyboardOnce`（改一项键盘重画一次）、`theKeyboardDrawnIsSquareWhenChosen`（画布上的键直角；圆角时有圆角）；ime-core `KeyStyleChoiceTest`（含无边框的候选栏规则）；要上面做的主题文件（.theme）、看样子，真机或模拟器上手工跑。

### ST-72 [P1] 主题包带的 26 键、18 键、九键：导入时一起放进 外观 → 布局，不再顶替；缺键的照样放并写出缺什么，坏的那块不放
- **前提**：B0-设置；**外观 → 大小与样式** 里 **跟随系统深色模式** 关掉。"下载"里有 `uat-layouts.theme`（脚本做）：内置 Nord 的 `theme.xml`（`lib/keyboard-scene/src/commonMain/themes/nord.xml`，`name` 改成 `uat-layouts`），`layouts/` 里四个文件：`qwerty.xml` 是自带 26 键把 `name` 改成「主题 26 键」、q 键的 `send` 改成 `commit:你好`；`k18.xml` 是自带 18 键把 `name` 改成「主题 18 键」；`nine.xml` 是自带九键把 `name` 改成「主题九键」、0 键换成同宽的空隙；`k14.xml` 只有 `<keyboard/>`（读不出）。
- **操作**：**主题 → 新增主题** 选它，看确认框（**一起导入** 勾着），点 **导入**；在主题列表里点它。回测试页用拼音点 q；看 **输入法 → 拼音** 的 **键盘** 的选项。看 **外观 → 布局**，点「uat-layouts · 主题 26 键」卡片的 **用在…** 勾 **拼音**、点 **确定**，回测试页点 q。**输入法 → 拼音** 的 **键盘** 打开看选项。删掉这个主题和三张卡片，把手机转成横屏，再选它导入：在确认框里往下滚到 **一起导入**，取消勾选，点 **导入**。
- **预期**：确认框写「这个主题带 3 个布局：uat-layouts · 主题 26 键、uat-layouts · 主题 18 键、uat-layouts · 主题九键，导入后在 外观 → 布局 里，要用时点它 → 用在…。」，下面有勾着的 **一起导入**；有一行「uat-layouts · 主题九键 缺键（在 外观 → 布局 里照样能用）：」，下面一行「· 没有数字键 0」（0.6.3 起主题包的布局和自己导入的一样，缺键只提醒）；另一行「不会使用的布局（读不出、缺键盘必需的键，或不是已有的键盘）：k14」；没有「此主题包含自定义布局」那一行（这几块不再顶替）。用这个主题时拼音仍是自带全键盘，点 q 是拼音的 q；**输入法 → 拼音** 的 **键盘**（和 ⋯ → 切键盘 同一份）里没有这三块（0.6.3 起要 **用在…** 打开）。布局页字母键盘段里有「uat-layouts · 主题 26 键」「uat-layouts · 主题 18 键」「uat-layouts · 主题九键」三张卡片（九键和自带的一样在字母键盘段），没有 k14 的。用在拼音上后点 q 框里是「你好」。键盘选项里没有「（主题：…）」，有「uat-layouts · 主题 26 键（自定义）」。确认框里还有一行「其中 1 个动作直接输入布局里写的文字。」（q 的 `commit:你好`）。同一个主题再导入一次（新版）时确认框写「替换已有的『uat-layouts · 主题 26 键』…」；那块之后改过的不写、不替换，新版另存为「…-2」（只在 JVM 上断言）。横屏时确认框能滚到 **一起导入**，勾选框整个显示、点得到（不被说明文字挤掉）；取消勾选后只导入主题，布局页没有这三张卡片。横屏这一段脚本不跑，JVM 上断言，设备上手工看。布局列表已满（100 块）时再导入带布局的主题，主题照样导入，提示「它的布局没有全部放进 外观 → 布局（列表已满，或有的没能转成）。」（只在 JVM 上断言）。
- **JVM**：`ThemePackDialogsTest.whatIsUnderALongTextIsReachedOnALowScreen`（横屏低屏：长说明下面的 **一起导入** 滚得到、整个显示）、`ThemeLayoutsToListTest.onePackImportedUntickedIsRecordedNotListed`（不勾 **一起导入**：只记下，不放进列表）、`ThemePackLayoutsTest.theImportTellsTheLayoutsItWouldList`（确认框列出放进去的布局和其中写死文字的动作数、缺键的照样列并逐条写出缺什么、不合格的列为不用、包里的底排不算没用的片段）、`ThemeLayoutsToListTest.aPacksBoardLackingKeysIsListedAtTheFirstStartNotChosen`（从 0.6.0 升级或恢复它的备份时缺键的那块只放进列表、不换上去；缺字母的全键盘也一样，缺字母的 14/18 键 0.6.0 画的是它，照样换上：`ThemeLayoutsToListTest.aPacksBoardLackingWhat060RefusedIsListedNotChosen`、Rust `what_lacking_060_refused_the_board_for_is_marked`）、`ThemeLayoutsToListTest.anImportListsAloneOnceAndOneImportedAgainUpdatesTheSameLayout`（一起导入只放进列表不换选择、同一个包不重复放、再导入新版更新同一个布局、记录里每个包只留最新一行）、`ThemeLayoutsToListTest.aPackImportedAgainReplacesOnlyTheLayoutItMadeAsItIs`（确认框说替换哪块；用户改过的、别的主题撞上散列的、用户自己同 id 的都不覆盖，新版另存 `-2`）、`ThemeLayoutsToListTest.aListFullTakesNoNewOneThePackRecordedAllTheSame`（满了不放新的，确认框先说，导入后提示没有全部放进去）；ime-core `CustomLayoutFilesTest`（替换还是另存的判断、记录的读写和去重）；Rust `pack_layouts.rs`（怎么转：id、名字、based-on、抄片段、改不合规的键名（含 `<defaults>` 给的）、比 App 新的不转、0.6.0 数字键盘写上它能用的全部 pad、数写死文字的动作，JVM 和 JS 一样）；设备上走一遍导入、布局页、用在拼音上、点按。

### ST-79 [P2] 主题包只给九键的回车键换图片，全键盘的回车键不变
- **前提**：B0-设置，**跟随系统深色模式** 关掉；一个 4.0 主题包：按键样式 `@keyboard=nine */enter` 不显示字、给九键的回车键一张自己的图片，其他不改。
- **操作**：**主题 → 新增主题** 导入并选用；**输入法 → 拼音** 的 **键盘** 选九键，回测试页看回车键；再选全键盘，看回车键。
- **预期**：导入成功；九键的回车键只显示图片、不显示字；全键盘的回车键照常显示它的字。
- 真机或模拟器上手工跑（要另做主题包），不在自动跑里。

### ST-80 [P2] 主题制作网页：viewBox 原点不在 0 的 SVG 图标画在键中间
- **不在 0.5.x 跑**：只在电脑浏览器上手工跑。
- **前提**：一个 SVG 图标，`viewBox="0 -960 960 960"`（Material Symbols 的写法）。
- **操作**：电脑浏览器打开 `web/theme-maker/build/index.html`（`./gradlew :lib:keyboard-scene:youmoEngine` 后跑 `node web/theme-maker/tools/assemble.mjs --engine` 组装出来，或用 Pages 站点上的制作页），给一个按键用这个图标，看预览；保存 `.theme` 导入 App 并选用，看同一个键。
- **预期**：预览里图标画在键的中间，不偏上一整个键；和导入 App 后看到的一样。
- **JVM**：没有；画法由 node 测试 `web/theme-maker/test/painter.test.mjs`（图标 viewBox 的起点挪到键角）查，这一条在电脑浏览器上手工跑。

### ST-81 [P2] 主题制作网页：关掉再打开恢复草稿；两个标签页交替改，重开恢复最后改的那个（图不串）
- **不在 0.5.x 跑**：只在电脑浏览器上手工跑。
- **前提**：电脑浏览器（Chrome 或 Firefox）从本机服务器打开制作页（`web/theme-maker` 里 `python3 -m http.server`，开 `http://localhost:8000/build/index.html`，页面先照上面组装好；各标签页的草稿写入在这里一次一个），没有旧草稿（有就在询问里点 **丢弃草稿**）。
- **操作**：在「信息」里把名称改成 `tab1`，改一个颜色，换一张背景图，关掉标签页再打开，询问「上次的草稿…还在，恢复吗？」先按两次 Esc，再点 **恢复**；再开第二个标签页，询问里也点 **恢复**，在「信息」里把名称改成 `tab2`，换另一张图；回第一个标签页，在「信息」里把名称改成 `tab1b`；关掉两个标签页再打开，看询问里的主题名，点 **恢复**。
- **预期**：按 Esc 后询问还在，不出现新建主题；第一次重开恢复的是 `tab1`、改后的颜色和那张图；最后重开的询问和恢复的都是 `tab1b`，背景图是第一个标签页的那张，不是第二个标签页的图，也不是空白。再用文件直接打开（`file://…/build/index.html`，浏览器可能不给锁，草稿照常写）把同样的步骤走一遍，结果相同。
- **JVM**：没有；存取规则由 web/theme-maker 的 `names-and-files.test.mjs`（草稿按 id 分记录、两个标签页交错写、写到一半中断、旧版草稿）查，按 Esc 由 `panels-smoke.mjs`、`layout-smoke.mjs` 查，这一条在电脑浏览器上手工跑。

### ST-86 [P1] 主题带按键音：导入时提示，各类键放各自的声音
- **前提**：模拟器，按键音 **启用**，按键音音色 **跟随主题**（默认）；一个 4.0 主题包，`theme.xml` 里 `<sounds><sound key="letter" src="letter.wav"/><sound key="space" src="space.ogg"/></sounds>`，两个文件是 `uat/fixtures/theme-sounds-icons/` 的 `letter.wav`、`space.ogg`。
- **操作**：导入它，看确认框；选用它，在输入框里按字母、空格、回车、退格。
- **预期**：确认框有一行「带按键音：字母、空格（要在 声音与振动 里开着按键音才会响…）」；字母放 letter.wav、空格放 space.ogg，回车和退格放 letter.wav（没带的类别退到字母）；debug 版 logcat 有 `theme sound letter wav status=0` 和 `theme sound space ogg status=0`。
- **JVM**：`ThemeSoundsTest.eachClassPlaysItsOwnOnceLoaded`、`ThemePackImportTest.keySoundsAreImportedKeptAndToldOf`。

### ST-87 [P1] 按键音音色选「系统」或按键音关着：不放主题的声音
- **前提**：选用 ST-86 的主题。
- **操作**：设置 → 声音与振动 → 按键音音色 选 **系统**，打字；再改回 **跟随主题**，把 **按键音** 设成 **禁用**，打字；再选回内置主题、按键音 **启用**，打字。
- **预期**：选系统时是系统按键音；按键音禁用时不响，「按键音音色」一项变灰；内置主题（没有按键音）照旧是系统按键音，和这一版之前一样。
- **JVM**：`cargo test` 的 `the_themes_sound_of_the_class_else_its_letter_else_the_systems`。

### ST-88 [P2] 按键音不合格的主题被拒绝
- **前提**：三个 4.0 主题包，按键音分别是 `uat/fixtures/theme-sounds-icons/bad/` 的 `opus.ogg`（Opus）、`long.wav`（2 秒）、`wav-named.mp3`（WAV 内容、扩展名 `.mp3`）。
- **操作**：逐个导入。
- **预期**：都被拒绝，提示「主题的按键音不合格…」并说出原因，什么都不留下。
- **JVM**：Rust `real_oggs`（Opus 被拒）、`shared`（时长、扩展名和内容）；`ThemePackImportTest.aKeySoundNotTakenIsRefused`。

### ST-89 [P1] 三种格式的按键音在 Android 10 上载入并放出（先 youmo29，再 API 34+）
- **前提**：debug 版；按键音 **启用**，按键音音色 **跟随主题**；**跟随系统深色模式** 关掉。"下载"里有 `uat-sounds-icons.theme`：`uat/fixtures/theme-sounds-icons/` 的 `theme.xml`、四个 SVG 和五个声音打成的包（脚本的 `push_icons_pack(d, sounds=True)`；`short.mp3` 不放进去）。五个声音参数各不相同：`letter.wav` 16 位 44.1 kHz 单声道，`function.wav` 8 位 8 kHz 单声道，`space.ogg` Vorbis 48 kHz 双声道，`enter.ogg` Vorbis 8 kHz 单声道，`backspace.mp3` MPEG-1 44.1 kHz 双声道带 Xing。
- **操作**：先在 youmo29（API 29）上：`adb logcat -c`，导入并选用它，回测试页依次按字母、`123`（功能键）、空格、回车、退格；`adb logcat -d | grep "theme sound"`。再在一台 API 34+ 的模拟器或真机上同样走一遍。
- **预期**：两台上 logcat 都有五条 `theme sound <类别> <格式> status=0`（letter wav、function wav、space ogg、enter ogg、backspace mp3），没有非 0 的；五类键各放各的声音（真机靠人耳听，模拟器看 logcat）。
- **JVM**：`ThemeSoundsTest`（`ShadowSoundPool`，按类别放、没加载完放系统声）；Android 10 的 MediaExtractor 能不能解这三种格式只有设备上能看。

### ST-90 [P1] 主题包换的图标画在键上，换回内置主题恢复自带图标
- **前提**：B0-设置；**跟随系统深色模式** 关掉；"下载"里有 `uat-sounds-icons.theme`，同 ST-89 但不带 `<sounds>` 和声音文件（脚本的 `push_icons_pack(d)`）。
- **操作**：**主题 → 新增主题** 导入并选用它；在测试页 `#text` 看退格、Shift 和空格；在 `#long`（多行框，回车是换行）看回车；回 `#text` 依次按住退格、回车、Shift 看按下的样子和气泡（有气泡时）；脚本按住 Shift 片刻、松开后是单次，隔一秒再点一次回到未按，再隔一秒点一次又是单次，最后点回未按（两次点在长按时间内是双击，锁定）；脚本跑完后手工快速点两下 Shift 看锁定；长按回车打开键盘里画的菜单（Emoji 和换行两项，见 KB-370）；在 `#search` 看回车和工具栏；打开 **跟随系统深色模式**，再点这个主题的卡片（关着时停在选的那一版，见 ST-83），在 `#long` 看键的颜色，`adb shell cmd uimode night yes` 把系统切到深色，在 `#long` 再看一遍，再 `cmd uimode night no`；最后长按这个主题 **删除**，回 `#text` 再看。
- **预期**：退格是主题的 Material 风格退格（`viewBox="0 -960 960 960"`，画在键中间）；换行时的回车是主题的宽箭头，等比缩小居中（不被拉扁）；Shift 未按时是主题的箭头，下面一横是橙色、不跟 `icon-color` 变；Shift 单次、锁定和搜索框里的回车（主题没换这三个）是自带图标；空格上画着星，星中间半透明的红圆不跟 `icon-color` 变，按下时也不变色。按住退格、回车、Shift 时键上仍是主题的图标（有气泡时气泡上也是）；回车的菜单用主题的颜色画，里面的 Emoji 是自带图标（主题没换 `emoji`），换行是主题的宽箭头（内置布局的长按弹出和菜单里没有退格、Shift，它们换不换由 JVM 查）；工具栏仍是自带图标。跟随开着、系统浅色时字母键的键面是主题浅色版的 `#eceff4`，系统深色时是深色版的 `#4c566a`（不是内置深色主题），图标和星同样。删掉主题后换回内置主题，四个键都是自带图标，空格上没有红色。
- **JVM**：`PackIconsTest`（app）、`web/theme-maker/test/painter.test.mjs`（node：写死颜色的半透明路径、等比居中）、`svg_subset.rs`、`icon_path.rs`；模拟器上脚本断言空格上星的红色（选用后和深色版有、删掉后没有）和浅色、深色时的键面颜色，其余按上面的顺序截图给人看：未按、多行框的回车、按住三个键、松开 Shift 后的单次、再点的未按和单次、回车菜单、搜索框和工具栏、深色版、删掉后。

### ST-91 [P2] 坏的图标和声音导入被拒，各说出原因
- **前提**：B0-设置；按 ST-89 的包改出几个包，每个只坏一处，坏的文件在 `uat/fixtures/theme-sounds-icons/bad/`：`big.wav`（超过 100 KB，约 113 KB）、`deep.wav`（24 位 PCM）、`junk-tail.mp3`（帧后面有不认识的数据）当某一类的声音；`no-fill.svg`（全部 `fill="none"`）、`zero-opacity.svg`（全部在 `opacity="0"` 的组里）当退格图标。（Opus、2 秒长、扩展名和内容不符的声音见 ST-88。）
- **操作**：逐个导入。
- **预期**：每个都被拒绝，什么都不留下；提示里说出原因：声音超过 100 KB、只收 8/16 位 PCM、文件尾有不认识的数据；图标没有要画的东西（每条路径都不填充、透明或只有移动）。
- **JVM**：`sound_file.rs`、`svg_subset.rs`（keyboard-scene）、`ThemePackImportTest`（app）。

### ST-92 [P2] 主题制作网页：换的图标画在预览上；按键音标签选文件、试听、提示
- **不在 0.5.x 跑**：只在电脑浏览器上手工跑。
- **前提**：电脑浏览器（Chrome，另用 Safari 看一遍 Ogg）打开 `web/theme-maker/build/index.html`（`./gradlew :lib:keyboard-scene:youmoEngine` 后跑 `node web/theme-maker/tools/assemble.mjs --engine` 组装出来，或用 Pages 站点上的制作页），从 Nord 开始；`uat/fixtures/theme-sounds-icons/` 里的文件。
- **操作**：**字和图标 → 换图标** 给 backspace 选 `backspace.svg`、enter 选 `enter.svg`、shift 选 `shift.svg`，看预览；再给 backspace 选 `bad/no-fill.svg`。**按键音** 标签里五行分别选 `letter.wav`、`function.wav`、`space.ogg`、`enter.ogg`、`backspace.mp3`，逐个点 **试听**；再给字母键选 `bad/big.wav`、`bad/deep.wav`、`bad/junk-tail.mp3`；把 **源码** 里一个 `<sound>` 的文件名改成包里没有的，点保存；改回来，点 **去掉** 去掉全部五个，看源码。
- **预期**：预览里退格、回车、Shift 换成选的 SVG：退格在键中间，宽的回车等比居中，Shift 下面的一横是橙色；`no-fill.svg` 放不进去并说原因。五个声音都放得进去，每行显示格式、时长、声道、采样率和大小（如「…，44100 Hz，12 KB」），试听都响（Safari 放不了 Ogg 时提示「这个浏览器放不了，App 里能放」）；选了 MP3 不弹提示，那一行下面出现灰字说明开头约 25 ms 空白、建议 WAV 或 Ogg。三个坏文件放不进去，各用中文给出原因（提示以文件名开头，如「「big.wav」超过 100 KB」）；缺文件时保存被拦下。全部去掉后源码里没有 `<sounds>`，包里也没有这些文件。
- **JVM**：没有；规则由 web/theme-maker 的 `form.test.mjs`、`maker.test.mjs`、`engine.test.mjs`、`panels-smoke.mjs` 查，这一条在电脑浏览器上手工跑。

### ST-93 [P2] 主题制作网页：选动画 WebP 做背景，原样保留成动态背景
- **不在 0.5.x 跑**：只在电脑浏览器上手工跑。
- **前提**：两张动画 WebP：一张在 App 的限制内（例如 480×320、30 帧、每帧 100 ms），一张超过（例如长边 1080）。
- **操作**：**背景** 里选第一张，看源码里的 `<picture>`，保存 `.theme` 导入 App 并选用，看键盘；再在 **背景** 里选第二张，看源码。最后先选一张静态 JPEG/PNG，把 **模糊** 调到 10、**亮度** 调成不是默认的值，再选第一张动画 WebP，看源码和 **模糊**。
- **预期**：第一张：`<picture src="picture.webp" … animated="true">`，`picture.webp` 和选的文件一样大（没重新编码），两个裁切框照常能调（只管静态图）；App 里键盘背景在动，居中铺满，不按裁切框。第二张：`<picture>` 没有 `animated`，图片重新编码成 JPEG/PNG（静态，第一帧）。静态图换成动画 WebP 后：`<picture>` 不带模糊（没有 `blur` 或为 0），**模糊** 回到 0（App 不给动态背景做模糊），亮度保留原来调的值。
- **JVM**：没有；`maker.test.mjs` 查保留规则（限制内保留、超过不保留，`animated="true"` 写上和去掉），这一条在电脑浏览器和设备上手工跑。

### ST-78 [P2] 系统取色变了，用系统取色的主题包跟着换色
- **前提**：API 31+ 模拟器；导入一个按键颜色用系统取色的 4.0 主题包并选用：内置 Nord 的 `theme.xml`（`lib/keyboard-scene/src/commonMain/themes/nord.xml`），`name` 改成 `uat-system`，两个 `<color name="key">`（浅色、深色各一个）的值分别改成 `system(primary, #eceff4)` 和 `system(primary, #4c566a)`，打包成 `.theme`。
- **操作**：记下键色；换壁纸（或 `adb shell cmd overlay` 换取色方案）；回到任意输入框调出键盘。
- **预期**：键色换成新取色对应的颜色，不是换之前的旧色；进设置再回来也一样。
- **JVM**：`SceneThemesPackTest.aCopyEqualToAnOlderPackDrawsItsOwnTheme`（相等的新副本画自己的颜色）；设备上手动走一遍。

### ST-73 [P1] 主题的按键动效，键盘动效 开关和 禁用动画 停掉它
- **前提**：B0-设置；**跟随系统深色模式** 关掉；"下载"里有制作页示例「薄荷（动效）」导出的 `.theme`（`web/theme-maker/examples/mint`，在制作页打开后导出）。
- **操作**：**主题 → 新增主题** 导入它，点它；回测试页按住一个字母键再松开，看按键；再快速连打五个字母，看按键和气泡。回 **外观 → 大小与样式** 关掉 **键盘动效**，再按一次；打开 **键盘动效**、打开 **禁用动画**，再按一次；最后把两项改回去。
- **预期**：动效开着时，按住的键缩小一点、往下沉一点，松开时按下的颜色渐渐褪去（约 160 毫秒）；快速连打时每个按下的键仍直接缩小、下沉（不渐变），气泡直接出现、消失，不淡入淡出。关掉 **键盘动效** 或打开 **禁用动画** 后，按下、松开都是直接变化，不缩放、不下沉、不渐隐；改回去后又有动效。
- **JVM**：设置与动效的规则见 `KeyboardCanvasViewTest`、youmo-scene 的 `motion.rs`；动效看的是画面，真机或模拟器上手工跑，不在自动跑里。

### ST-74 [P1] 主题包自带字母分组的键盘上打拼音
- **前提**：B0-设置；"下载"里有 0.6.0 的示例主题包「薄荷 17 键」（带自己的 `layouts/k18.xml`；0.6.1 起网页示例拆成「薄荷（动效）」主题和布局制作页的「17 键」，旧包留作测试数据 `lib/keyboard-scene/src/commonTest/data/mint-k17`，把 `theme.xml` 和 `layouts/k18.xml` 打成 zip 改名 `.theme`），导入（**一起导入** 勾着）并选用；**外观 → 布局** 点「薄荷 17 键 · 17 键」→ **用在…** 勾 **拼音**、点 **确定**，拼音就换成它（0.6.1 起主题带的 17 键放在 外观 → 布局 里，不再顶替 18 键；0.6.3 起要 **用在…** 打开才进拼音的 **键盘**）。
- **操作**：回测试页按分组打 n i h a o（H 和 JK 并成了一个键），看候选；点「你好」。再打一次，长按候选「你好」选 **固定首位**；打开 **词库与短语 → 用户词库 → 固定的词** 看这一条。
- **预期**：键盘是 17 键（H、JK 一个键）；长按 HJK 弹出的是 h、j、k（它转成了自己的键，不跟自带 18 键的 H 走），**外观 → 布局** 导入这块时的确认框和卡片信息里没有「g18/h 是 18 键的键」的提醒；「你好」在前三个候选里，点了上屏「你好」；固定的词里这一条标「拼音 自己的分组」，按键按这块布局的键组显示，不是自带 18 键的分组。
- **JVM**：主题带的布局转成自己的布局见 `ThemeLayoutsToListTest`、Rust `pack_layouts.rs`（HJK 改名、长按 hjk：`a_key_of_the_apps_name_with_letters_of_its_own_is_a_key_of_its_own`）；按布局的分组打拼音、学到的按键显示没有 JVM 测试，真机或模拟器上手工跑，不在自动跑里。

### ST-67 [P0] 升级后键盘大小不变；新装和没改过的跟随主题
- **前提**：两台（或先后两次）：A 装 0.5.x，**键盘高度** 选「很高」、**键盘底部边距** 选「贴底」，两侧边距不动；B 装 0.5.x 什么都不改。"下载"里有 0.6.0 的 APK。
- **操作**：都覆盖安装 0.6.0，弹出键盘看高度和底边；打开 **外观 → 大小与样式** 看三项。A 再把 **备份与恢复** 里 0.5.x 时导出的备份导入（导入前先把三项都改成「跟随主题」），重启后再看。
- **预期**：A 的键盘和升级前一样高、一样贴底；设置里键盘高度是「很高」、底部边距是「贴底」，两侧边距是「跟随主题」。B 的键盘和升级前一样，三项都是「跟随主题」。A 导入旧备份后又是「很高」「贴底」「跟随主题」，键盘和导入前的 0.5.x 一样。内置主题没定大小，跟随主题等于标准高度、无边距。
- **JVM**：`ThemePrefsMigrationTest`（默认值跟随、改过的留着、只做一次、恢复旧备份后再做）、`ThemePrefsTest.followingTheThemeIsPickedAndLeft`、`KeyboardAreaTest`；覆盖安装没跑（T5 不用模拟器），设备上发版时的升级检查里跑。

## 资源包

### ST-60 [P0] 没有文字包时键盘提示导入
- **前提**：B0，然后让文字包不在（从 0.5.x 升上来、或新装没导入）。
- **操作**：在测试页「普通文本」框点一下；点键盘上任意一处（按钮以外）；回到测试页，点提示下面的「切换输入法」按钮。
- **预期**：键盘位置（连同候选栏）整块是一张提示：「需要导入文字包才能打字」，下面一行「点这里打开「资源包」」，再下面一个「切换输入法」按钮；按键都盖在下面，点哪里都不打字，而是打开设置的 **资源包** 页；点按钮弹出系统的输入法选择框（不打开资源包页），可以换到别的输入法。导入文字包后，键盘重新出来，照常能打字。
- **JVM**：`PacksUatTest.withoutTheTextPackTheKeyboardAsksForItAndATapOpensThePage`（提示盖住整个键盘、点了不打字、打开资源包页、按钮叫系统的输入法选择框、导入后提示消失；图）；设备上 SET-01 新装时看同一个提示再导入。
- **iOS**：要一个没带文字包的版本（平时装的带着）：test1Import、BarUatHarnessTests.testWithoutTheTextPack。

### ST-61 [P1] 文字包版本太旧时说要哪一版
- **前提**：B0，导入的文字包版本低于这个应用要的最低版本。
- **操作**：在测试页弹出键盘。
- **预期**：键盘位置写「文字包需要更新到 vN」（N 是这个应用要的最低版本）；资源包页这一行写「需要更新到 vN（现在是 vM）」。只影响用文字包的功能，语音包照常。
- **JVM**：`PacksUatTest.aTextPackTooOldSaysWhichVersionIsNeeded`。

### ST-62 [P0] 资源包页列出每个包的状态
- **前提**：B0-设置，导入了文字包、没导入语音包。
- **操作**：首页点 **资源包**；再导入语音包。（用过语音后再导入语音包是 ST-69，手工跑。）
- **预期**：页上依次是「文字包」「语音包」两行，各写状态（已导入 vN／未导入／需要更新到 vN（现在是 vM））和用途（文字包：拼音、英文、形码、笔画、手写，没有它键盘不能打字；语音包：语音输入，可选）；下面是「导入资源包」、「GitHub 下载」「123 云盘下载」（点了用浏览器打开 GitHub 的发布页、123 云盘的分享页；Google Play 版没有）和一段说明（文字包必须有、语音包可选，升级应用会保留）。导入语音包后，语音包那一行变成「已导入 vN」（N 是导入的语音包的版本，现在是 v4）。
- **JVM**：`PacksUatTest.thePageListsEachPacksStateAndWhatItIsFor`（两行的状态和用途、导入后跟着变；图）、`theStatusAPackRowSaysForEachState`。
- **iOS**：只有文字包一行：test1Import。

### ST-69 [P1] 用过语音后重新导入语音包
- **前提**：B0-设置，导入了文字包和语音包；真机（要真麦克风说话）。
- **操作**：回测试页按住空格说"你好"上屏，2 分钟内（增强语音包 1 分钟内）回 **资源包** 页再导入一次语音包（另一版本或同一个文件），回测试页再按住空格说"你好"。
- **预期**：页上是新导入的版本，再按住说话照常上屏，没有「语音模型载入失败」（旧模型在不说话时卸下，换读新包）。
- 真机上手工跑，不在自动跑里。

### ST-63 [P0] 导入时每个文件说结果，原文件不删
- **前提**：B0-设置；"下载"里有文字包、语音包，和一个不是资源包的文件。
- **操作**：**资源包 → 导入资源包**，在文件选择器里多选这几个文件导入。
- **预期**：导入时这一行显示正在导入哪个文件和百分比；结束后一个对话框逐个文件说结果：「X：已导入 vN」（导入的比已有的旧时先问，见 ST-82：换了是「X：已用 vN 替换了更新的 vM」，没换是「X：保留了更新的 vM，没有导入 vN」）、「X：vN 已经导入过，没有变化」、「X 不是幽默输入法的资源包」、「X：签名不对。……」、「X：其中的文件 Y 已损坏，请重新下载。」、版本不兼容（「X 是文字包 vN，这个版本的应用需要 vM 或更新的。」）、空间不够（「空间不够，导入 X 需要 … 可用空间，现在只有 …。」）。每个文件都已导入或已经导入过时说「导入完成。选的 .youmopack 文件已经用不到了，可以删掉。」；一个也没导入（都没成功，或都保留了更新的）时说「原来的资源包没有变化。」下载里的原文件都还在。结果框出现时转屏：仍只有这一个框，没有第二个；点确定后再转屏、或切到别的应用再回来：不再弹出。
- **JVM**：`PacksUatTest.eachFilesOutcomeIsToldAndTheUserMayDeleteTheirFiles`（结果的说法和提示）。
- **发版**：发布包上手工跑：多选文字包、语音包和一个非包文件，看逐文件结果框和下载里的原文件；结果框出现时转屏（只一个框），点确定后再转屏、切到别的应用再回来（不再弹出）；模拟器的发布包运行每次重置都经文件选择器导入文字包，但不算这条。

### ST-94 [P2] 键盘高度低于 20% 的主题包被拒绝
- **前提**：B0-设置；一个 4.0 主题包，`<style select="keyboard" height="15%"/>`（这一版以前下限是 10%，能导入）。
- **操作**：**主题 → 新增主题** 导入它。
- **预期**：被拒绝，什么都不留下，提示里说出键盘高度要在 20%–90%；改成 `height="20%"` 再导入能导入。
- 真机或模拟器上手工跑（要自己打包），不在自动跑里。

### ST-82 [P1] 导入比手机上旧的资源包：用得上的先问，用不上的直接说
- **前提**：A、B 在 debug 包上跑（只有 debug 包认仓库里的测试密钥，发布包按签名不对拒绝），C 在发布包上跑。A：B0-设置，导入了这一版的语音包 v4；"下载"里有用 `TestShelves` 的做法以测试密钥签的语音包 v1（这一版要 v2 或更新的，用不上；做不出就记阻塞）。B（做得出时）：导入了文字包 v2，"下载"里有文字包 v1（这一版用得上。`:app:packs` 没有改版本号的参数：照 `TestShelves` 的做法，把正式 v1 的文件放进一个 version 为 2 的包，用仓库里的测试密钥 `app/pack-keys/test-ed25519.pem` 签名；只有 debug 包认测试密钥，所以 B 在 debug 包上跑；做不出就记阻塞）。C（发版时，在发布包上）：装着 0.6.1 测试版导入的语音包 v3（0.6.1 退回了 0.6.0 的 v2）；"下载"里有发布的 `youmo-voice-v2.youmopack`（`dev/old-apks/v0.6.0/`）。v3 和测试版 1 的 APK 从 GitHub 上 0.6.1 测试版 1 的草稿发布拿（`gh release download v0.6.1-beta1 -p youmo-voice-v3.youmopack -p youmo-0.6.1-beta1.apk`，正式签名）：装测试版 1、导入 v3，再覆盖安装这一版的发布包；草稿删了、拿不到就 C 记阻塞，靠 JVM 的 `PackStoreChangedTest.aTestBuildsVoicePackV3StaysInUseTillTheReleasedV2ReplacesIt`。
- **操作**：A：**资源包 → 导入资源包** 选语音包 v1。B：选文字包 v1；在问的框里点 **保留**；再导入一次 v1，这次点 **替换**；再导一次 v1，问框出来时转屏。C：先看资源包页和语音输入；再导入 `youmo-voice-v2.youmopack`，在问的框里点 **替换**。
- **预期**：A：不弹问框，直接是结果框「<文件名> 是语音包 v1，这个版本的应用需要 v2 或更新的。」，下面写「原来的资源包没有变化。」，页上语音包仍是 v4（以前先问「手机上是更新的 v2，要换成 v1 吗？」，点 **替换** 后才说用不了）。B：复制开始前先弹框：第一行是选的文件名（如 `youmo-text-v1.youmopack`），空一行后是「手机上是更新的 v2，要换成 v1 吗？」，按钮 **替换**、**保留**；点 **保留** 后结果框是「文字包：保留了更新的 v2，没有导入 v1」，下面写「原来的资源包没有变化。」，没有「导入完成…可以删掉」，页上文字包仍是 v2；点 **替换** 后照常导入，结果「文字包：已用 v1 替换了更新的 v2」，下面是「导入完成。选的 .youmopack 文件已经用不到了，可以删掉。」；转屏后问框还在（只一个），按返回算保留。导入更新的或手机上没有的包不问。C：导入前页上语音包写「已导入 v3」，语音输入照常能用（不崩、不提示更新）；导入时先问「手机上是更新的 v3，要换成 v2 吗？」，点 **替换** 后结果「语音包：已用 v2 替换了更新的 v3」，页上变成「已导入 v2」，语音输入照常。
- **JVM**：`PackStoreChangedTest.anOlderPackReplacesTheNewerOneOnlyWhereTheAnswerIsYes`（问、保留、替换、新的不问）、`PackStoreChangedTest.anOlderPackThisBuildCannotUseIsRefusedWithoutAsking`（用不上的旧包不问、直接说要哪一版、什么都不复制；用得上的照问）；`PackStoreChangedTest.aTestBuildsVoicePackV3StaysInUseTillTheReleasedV2ReplacesIt`（C：测试版的 v3 照用、页上写 v3，导入 v2 先问、替换后用 v2）；`PacksUatTest.eachFilesOutcomeIsToldAndTheUserMayDeleteTheirFiles`（都保留时结果框说原来的没有变化、不说可以删掉）；`PackImportsTest.theReplaceQuestionWaitsForThePagesAnswerOneFileAtATime`（页上一次只问一个文件，等回答）、`aCancelledImportTakesItsQuestionDown`（取消导入时问框收起）；问框是界面，设备上跑。

### ST-64 [P0] 升级后资源包和设置、学过的词都还在
- **前提**：装 0.5.2，改几项设置、学几个词，在 **备份与恢复** 里导出一份备份（放在"下载"）；"下载"里有要测的版本（0.6.0 或更新）的 APK 和文字包。新装的 0.5.x 学到的词只在内存里（0.6.0 的更新说明「修复全新安装后学到的词不保存」），覆盖安装后就没了，所以学过的词靠这份备份带过去（同 ST-67 的 A）。
- **操作**：覆盖安装要测的版本；弹出键盘；导入文字包；在 **备份与恢复** 里导入那份 0.5.2 的备份，按提示重启；打出学过的词；再覆盖安装一次（同一版或更新的版本）。
- **预期**：第一次升级后，设置都在，键盘提示导入文字包；导入后能打字；导入 0.5.2 的备份后学过的词照常靠前。再升级一次，资源包还在，不用重新导入，学过的词仍靠前。
- **JVM**：`PacksUatTest` 不覆盖升级；设备上见发版时的升级检查（用 debug 包从 0.5.2 的源码构建覆盖安装，方法见 `dev/design/060-asset-packs.md` 的「实现记录」）。

### ST-195 [P0] 从 0.6.0 升级：文字包和语音包 v2 都还在，语音照常
- **前提**：真机或模拟器上装 0.6.0 正式版（`dev/old-apks/v0.6.0/youmo-0.6.0.apk`，或 0.6.0 发布页的 APK），导入 0.6.0 发布的文字包 v1 和语音包 v2（0.6.0 发布页的 `youmo-text-v1.youmopack`、`youmo-voice-v2.youmopack`：`gh release download v0.6.0 -p 'youmo-*-v*.youmopack' -D dev/old-apks/v0.6.0`），给过麦克风权限，说一句确认语音能用；"下载"里有要测的版本的发布包 APK（正式签名，和 0.6.0 同一个签名，才能覆盖安装）。
- **操作**：覆盖安装要测的版本；弹出键盘打几个字；打开 **资源包** 页；点麦克风说一句「今天天气不错」。
- **预期**：升级后键盘直接能打字（不出「需要导入文字包」）；资源包页两行都写「已导入」（文字包 v1，语音包 v2），没有「需要更新到 vN」；麦克风照常听写，框里出现说的话（不提示要导入或更新语音包）。这一版的 `voice.minVersion` 是 2（`app/packs.properties`），0.6.0 的语音包 v2 用得上（docs/getting-started.md「从 0.6.0 升级：文字包和语音包都不用重新导入」）。
- **JVM**：只读版本号的那一半见 ST-82 的 `PackStoreChangedTest`；覆盖安装要正式签名的两个版本，设备上发版时手工跑。

### ST-65 [P1] 资源包文件被改坏后提示重新导入
- **前提**：B0（debug 包，导入了两个包）；用 `adb shell run-as` 把文字包里某个文件改掉一个字节（大小不变）。
- **操作**：强行停止应用，再弹出键盘，等半分钟以上；收起再弹出键盘；打开 **资源包** 页；再导入同一个文字包。
- **预期**：导入后第一次启动会把文件完整核对一遍（导入后还没启动过的话，就是这次）；核对过的包 30 天内不再核对，到期后只在充电时核对（要在核对前改坏，就先清掉 `verified`：改坏后用 `run-as` 删掉该代目录里的 `verified` 文件）。刚启动时键盘照常（启动只核对大小，大小不对直接算损坏）；半分钟后后台核对完，键盘换成提示「文字包已损坏，请重新导入」，资源包页文字包那一行写「v1 已损坏，请重新导入」，语音包照常。再强行停止、再弹出键盘：一弹出就是这个提示（损坏已记在代目录的 `damaged` 文件里）。再导入同一个文字包时重新复制（结果说「已导入 v1」，不说「已经导入过」），键盘恢复。
- **JVM**：`PacksUatTest.aPackDamagedSinceItsImportIsSaidSoAndImportedAgainMended`（核对、提示、页上的状态、再导入修好）、`aPackFoundDamagedIsStillSoAfterARestartTillImportedAgain`（重启后仍是已损坏、再导入后正常）、`aPackReadThroughA30DaysAgoWaitsForTheCharger`、`theHostFailingOnTheTextPackReadsItThroughOnce`。

### ST-95 [P1] 按键间距横向、纵向分开调；键盘高度紧凑时上下缝更窄、键更高
- **前提**：B0-设置。
- **操作**：先回测试页看全键盘（标准高度）。**外观 → 大小与样式**：看 **按键样式** 里的几项；**键盘高度** 选「紧凑」，回测试页看全键盘；**输入法 → 拼音** 的 **键盘** 选「九键」，回测试页看；再选回「全键盘」。**大小与样式 → 按键样式**：**纵向间距** 选「宽松」，回测试页看；**横向间距** 选「宽松」，再看。
- **预期**：**按键样式** 里有 **横向间距**、**纵向间距** 两项（没有一项叫 **按键间距** 的），默认「跟随主题」。标准高度时 w 和 s 两个键面之间的上下缝约 14 dp（一边 7 dp），q 和 w 之间的左右缝约 6 dp。紧凑时上下缝约 6 dp（缩到四成：一边 3 dp），左右缝不变，键面比上下缝不变时高（每个键约多 8 dp）；九键也一样，上下缝窄、键高。纵向选宽松后紧凑时上下缝约 8 dp（9 dp 的四成取整 4 dp 一边），左右不变；横向选宽松后左右缝约 10 dp，上下不变。
- **JVM**：`KeySpacingMigrationTest`（0.5.2 的一项按键间距升级后两项都是那一档，恢复那时的备份一样）、`KeyStyleThemeTest.aChoiceIsOverTheThemeAndFollowingIsTheThemesOwn`（横向、纵向各盖自己那一半）、`ThemePrefsTest.theKeyStyleSectionIsItsFourAndALine`；Rust `at_compact_the_rows_are_closer`、`the_compact_gap_is_forty_percent_to_the_nearest_dp`；ime-core `KeyStyleChoiceTest.eachDirectionOfTheGapIsOverItsHalfOnly`；设备上量缝、截图（全键盘、九键）。

### ST-160 [P2] 纵向间距「很紧凑」：上下缝和横向紧凑一样窄
- **前提**：B0-设置。
- **操作**：**外观 → 大小与样式 → 按键样式**：点开 **纵向间距** 看有哪几档；选「很紧凑」，**横向间距** 选「紧凑」，回测试页看全键盘；**键盘高度** 选「紧凑」，再看；换成横屏再看。
- **预期**：**纵向间距** 的选项依次是 跟随主题、很紧凑、紧凑、标准、宽松（**横向间距** 仍是 跟随主题、紧凑、标准、宽松）。两项都选好后 w 和 s 两个键面之间的上下缝约 4 dp（一边 2 dp），q 和 w 之间的左右缝也约 4 dp，上下左右一样窄，键面比纵向「紧凑」时高。键盘高度紧凑时上下缝约 2 dp（2 dp 的四成取整，留 1 dp 一边），左右缝不变；横屏时上下、左右一边也都是 2 dp。
- **JVM**：`KeySpacingMigrationTest.theUpAndDownLevelsAreStoredByName`（各档按名字存，加了很紧凑后原来存的档意思不变，列表顺序）、`KeyStyleThemeTest.upAndDownVeryCompactIsDrawnTwoDpAndOneAtCompact`（画出来的键上下各 2 dp，键盘高度紧凑时 1 dp）；ime-core `KeyStyleChoiceTest.upAndDownVeryCompactIsAsTightAsAcrossCompact`（和横向紧凑同宽、紧凑高度 1 dp、主题包上同一档）；设备上量缝、截图。

### ST-104 [P1] 4.0 主题包上按键间距、圆角、边框也生效
- **前提**：B0-设置；主题选内置的 **国风·天青**。
- **操作**：回测试页看全键盘；**外观 → 大小与样式 → 按键样式**：**横向间距** 选「宽松」、**纵向间距** 选「紧凑」，回测试页看全键盘（回车也看）；换成横屏再看；**键盘高度** 选「紧凑」再看；两项改回「跟随主题」再看；**按键圆角** 选「直角」再看，改回；**按键边框** 选「无边框」再看，改回。再换 **霓虹赛博**、**机械键帽**（纵向选「宽松」）、**多巴胺**（无边框）、一个导入的 `.theme` 包各做一遍。
- **预期**：跟随主题时键缝是包里的（天青左右各 3 dp、上下各 5 dp，回车更大）；选了档后所有键（包括回车）左右各 5 dp、上下各 5 dp（横屏上下 3 dp，紧凑时上下 2 dp），和内置 Material 主题选同样档位时一样；改回跟随主题后回到包里的。直角时所有键都是直角；无边框时所有键（空格、回车、多巴胺上了色的那排字母键都在内）都没有键面、描边、阴影，键上的字、角标、图标都看得清：在键盘底色上看不清的换成主题的按键文字色（多巴胺的白字变深紫、天青回车上的字变深色），本来看得清的颜色不变。机械键帽纵向宽松时键下面仍比上面多 2 dp。
- **JVM**：设备脚本只跑天青、Material、多巴胺的竖屏标准高度，横屏、紧凑、霓虹赛博、机械键帽、导入的 `.theme` 包手工看（结果里列出）；`PackKeyStyleTest`（12 个内置包每种键在竖屏、横屏、紧凑下都取设置的那一档；无边框时每个包、每种形态的所有键都没有键面、描边、阴影、厚度；圆角）、Rust `sounds_key_style.rs`（按角色、按键名选的样式，样式先后，按下状态，无边框时转换皮肤的键面图片也去掉）、`themes/tests/import.rs` 的 `every_built_in_theme_reads_without_its_key_faces`（12 个内置包深浅两版，每个字和图标和底色的对比至少 2:1，够的不变）；设备上截图对比。

### ST-105 [P1] 主题列表每张卡片下面有主题名
- **前提**：B0-设置；导入过一个名字很长的 `.theme` 包。
- **操作**：打开 **外观 → 主题**，滚完整个列表；转成横屏再看；打开 TalkBack，点一张卡片听念什么。
- **预期**：每张缩略图正下方一行名字：动态取色、Material、Pixel、AMOLED 黑、简蓝 … 多巴胺，导入的包是包里的名字；有浅/深两版的一张卡片只写一个名字；长名字一行、末尾省略号，不挤压卡片；**新增主题** 那张和别的卡片上下对齐；横屏一样；TalkBack 念出主题名。有几个名字是一串编号的老主题时写我的主题、我的主题 2 …，导入一个后各自的编号按编号次序排好；删掉一个后后面的往前补上（删了我的主题 2，原来的 3 变成 2），不会重复或跳号。系统字体调到最大，名字那一行跟着变高、字不被切。
- **JVM**：设备脚本只看列表竖屏、横屏里每个内置名字都在，长名字导入、增删后的编号、TalkBack、最大字号手工看（结果里列出；uat/fixtures 没有 `.theme` 包）；`ThemeNamesTest`（各类主题的名字、一行省略、卡片在上名字在下、编号次序、字体放大时行高）；设备上截图（竖屏、横屏）。

### ST-66 [P1] 外观两页滚到底，最后一行不被导航栏压住
- **前提**：B0-设置；系统导航栏（三键或手势条）在。
- **操作**：打开 **外观**，切到 **大小与样式**，滚到最底；再切回 **主题**，滚到最底。
- **预期**：两页最后一行（大小与样式是 **键盘动效**）整行都在导航栏上面，能点到；列表底下留出导航栏那么高的空白。（「大小与样式」是后建的分页，以前收不到窗口 insets，最后一行压在导航栏下，S7b 修。）

### ST-96 [P1] 纠错的勾选框和说明
- **前提**：B0-设置。
- **操作**：打开 **通用输入**，滚到「拼音（全拼、双拼、九键）」组的 **纠错** 里的 **错拼和按偏的键**，看它下面的说明；再勾上 **漏按的键**、**按反的键**，确定。
- **预期**：说明是"按在键的边上、靠着旁边哪个键，也按那个键读；全拼还认 gn 当成 ng 这类错拼"，没有"不适用"那一句（双拼的分组键盘不认 u 按成 ü 的键，用户 2026-11-03 定；0.6.1 起拼音的九键、14 键、18 键纠按偏的键，用户 2026-11-14 定；双拼的 18 键、14 键、九键和注音全键盘也纠，061-neighbour-groups；注音九键也纠，用户 2026-11-16 定：按准打的句子偶尔会被改错，按在键边上多半是按偏了）。确定后 **纠错** 下面写着开着的三个。
- **JVM**：`SettingsUatTest.eachCorrectionIsTickedByItself`（说明就是这一句，没有不适用）、Rust `no_slip_is_read_not_even_u_typed_with_the_key_of_u`（三个方案在 18、14、九键上都不读错拼，全键盘的 `jv` 仍是 ju）；设备上照跑。

### ST-136 [P1] 九键上的「错拼和按偏的键」，关掉生效
- **前提**：B0-设置；**输入法 → 拼音** 的「键盘」选「九键」。
- **操作**：**通用输入** 看 **纠错** 里的 **错拼和按偏的键**；关掉它，回测试页照 T9-66 第一次打；再打开。
- **预期**：九键用户看得到这一项、默认开、说明里不写拼音 · 九键不适用；关掉以后 9 点在靠 6 的边上不再读出 wo；打开后又读出。
- **JVM**：`SettingsUatTest.eachCorrectionIsTickedByItself`（说明就是这一句，没有不适用）、`InputMethodSettingsTest`（九键看得到）、Rust `the_nine_keys_read_a_digit_as_the_one_it_was_tapped_towards`（关掉的切分器不读）；设备上不跑。

### ST-137 [P1] 拼音、双拼的 14 键、18 键上纠错都适用
- **前提**：B0-设置。
- **操作**：**输入法 → 拼音** 的「键盘」选「14 键」，看 **通用输入** 的 **纠错** 里的 **错拼和按偏的键**；关掉，回测试页照 PY-141 第一次打；打开；再把双拼的「键盘」选「14 键」，看同一项；关掉，照 SP-49 第一次打；打开。
- **预期**：拼音 14 键时说明里不写拼音 14 键、18 键不适用；关掉以后 PY-141 的「们」不出现；双拼 14 键时说明里也没有双拼 · 14 键（0.6.1 起双拼的分组键盘也纠按偏的键；11-16 起注音九键也纠，这一项没有「不适用」了），关掉以后 SP-49 的「们」不出现。
- **JVM**：`SettingsUatTest.pinyinsKeyboardOnItsPageAndTheSharedOptionsSayingFourteenKeys`、`InputMethodSettingsTest`；设备上不跑。

### ST-97 [P1] 按键字符和快捷键：给一个键的上滑、下滑各设一样，撤销
- **前提**：B0-设置，**按键 → 按键字符和快捷键**，选 **全键盘**。
- **操作**：点 q 键，对话框里展开 **上滑** 卡片选「空」，展开 **下滑** 卡片选「文字」填 `你好世界`，确定；回测试页看 q 键，在 q 上向下滑，再向上滑；回设置页点标题栏的 **↶**（撤销）。再点 **功能键** 卡片，点 **回车**（没有长按可改的键：对话框打开时展开上滑，自己让上滑的文字框得到焦点），上滑选命令「全选」，确定；再点开回车的对话框，什么都不动直接点 **确定**；回测试页打几个字，在回车上向上滑。再点 q，**下滑** 选「文字」、在文字框里打几个字（键盘弹出来），改选「空」，再按几个键，取消。（设备脚本填 `okay`、看「ok…」：adb 打不了中文。回车这一步手动：脚本不点命令列表，q 有长按可改，复现不了文字框自己得到焦点。）
- **预期**：q 的键角没有小字，左上画着这段文字（放得下整段画出，放不下先压窄、再画前两个字加「…」）；下滑时气泡里是整段「你好世界」，松手打出「你好世界」；上滑当作点了 q。撤销后 q 回到默认（右上 `1`，下滑没有快捷键）。不动直接确定后回车的上滑还是「全选」（上滑全选了打的字，不变成空文字）。文字框打过字后改选「空」：文字框藏起来，键盘跟着收下，再按的键不会打进藏起来的文字框、也不会又选回「文字」（这一步脚本不跑，JVM 上断言，设备上手工看）。（仅 JVM）存着的是更新版本的应用写的上下左右滑：页面写明这里不能改，怎么点都一个字不变。
- **JVM**：`TextVariableHelpTest.anotherWayPickedPutsTheTextsKeyboardAway`（打过字后改选别的：键盘收下、文字框不再有焦点）、`PopupOverridesFragmentTest$Dialog.aLettersSlotsAreSetInItsDialog`（对话框上滑、下滑两张卡片各四个选项，设好后两槽是空和文字，撤销回到默认）、`aFocusedTextFieldKeepsTheChosenCommandUntilTypedIn`（对话框自己让文字框得到焦点，不动直接确定不改掉存着的命令）、`SwipeSlotsUatTest.aTextSlotShowsTwoCharactersAndTypesAll`（键上两字加…，滑出全部）；设备上跑。更新版本写的：`swipe_editor_tests.rs` 的 `a_newer_versions_swipes_are_never_written`、`PopupOverridesFragmentTest.aNewerVersionsSwipesAreNeverWritten`。

### ST-98 [P1] 按键字符和快捷键：预设、翻转上下滑
- **前提**：B0-设置，**按键 → 按键字符和快捷键**。
- **操作**：点键下面的 **翻转上下滑**；回测试页在 a 上向上滑、向下滑；回来点 **预设**，选「上滑长按首选，下滑快捷键」，在问话里点 **确定**。再点 **翻转上下滑**，趁底部提示还在马上按返回离开这页，点提示里的 **撤销**；回测试页在 a 上向上滑、向下滑；再打开 **按键字符和快捷键**。
- **预期**：翻转后 a 的两个图标还在原处（全选左上、`@` 右上：两个图标位置跟着槽一起换了），上滑全选、下滑打出 `@`；底部提示「已修改」带 **撤销**。选预设后回到默认（上滑 `@`，下滑全选，`@` 在右上）。离开页面后点 **撤销** 不崩溃，翻转被撤回：a 上滑打出 `@`、下滑全选；再打开页面显示的也是默认。
- **JVM**：`PopupOverridesFragmentTest$Dialog.flippingAllSwapsTheWaysAndTheirPlaces`、`aPresetResetsEveryKeyAndCanBeTakenBack`、`theSnackbarsStepBackWorksAfterThePageIsLeft`（离开页面后点提示里的撤销：放回那一步，不崩溃）、`SwipeSlotsUatTest.flippedTheSwipesSwapAndTheMarksStay`；设备上跑。

### ST-99 [P1] 按键字符和快捷键：多选设为空、恢复默认
- **前提**：B0-设置，**按键 → 按键字符和快捷键**，选 **全键盘**。
- **操作**：点 **多选**，点 q、w（选中的描主题色），点 **设为空**，选「全部」；回测试页看 q、w，在 q 上上滑；回来（还在多选）点 **恢复默认**，再点 **完成**。
- **预期**：设为长按首选只问上滑、下滑；设为空问上滑、下滑、全部。q、w 键上没有小字也没有图标，上滑当作点了 q（全部是四个方向，开着右滑时右滑也是空）；别的键不变。恢复默认后 q、w 回到默认；完成后键下面那排回到 **预设 / 翻转上下滑 / 多选**。
- **JVM**：`PopupOverridesFragmentTest$Dialog.selectedKeysAreSetAtOnce`、`PopupOverridesFragmentTest$Dialog.settingAllEmptyTakesTheSidesToo`；设备上不跑。

### ST-100 [P1] 按键字符和快捷键：别的键盘的键改长按
- **前提**：B0-设置，**输入法 → 拼音** 的 **键盘** 选「14 键」；**按键 → 按键字符和快捷键**，选 **14 键**。
- **操作**：先点 QW 键看列表，不改，确定；再点 QW，添加 `①`，确定；回测试页长按 QW，再在 QW 上向上滑。再点 QW，把字符全删光，确定，回测试页长按 QW、上滑。九键（1 和 2）、18 键、注音九键、功能键卡片里的 ，。各点一个键看列表。
- **预期**：第一次打开列表不是空的：是键盘上长按 QW 弹出的那些（带框的第一个是 `1`，和键角小字一样，后面 Q W q w 和符号）；不改直接确定，QW 不显示改过。编辑器里 Q W 1 q w 和符号一样（没有变淡的项，都能挪、删、设为首选）。加了 `①` 后长按弹出的还是原来的样子（Q W 1 q w 一排，符号在上面），多一个 `①`；上滑打出 `1`。全删光（字母和角标也删）后长按不弹出字符，上滑等于点这个键。九键 2 列表第一个是 `2`；九键 1 列表第一个是键角的 `1`，后面是 1 键弹出的符号，改过后弹出的符号和没改时一样按中英文标点转换（中文标点下 `.` 打出 `。`，见 T9-29、KB-76）；注音全键盘的键本来没有长按，列表空，写着「长按这个键不弹出字符」。
- **JVM**：`PopupOverridesFragmentTest$Dialog.anotherKeyboardsLongPressIsSetByName`、`PopupOverridesFragmentTest$Dialog.everyKeysEditorStartsFromItsKeyboardsOwnLongPress`、`PopupOverridesFragmentTest$Dialog.aListBackToTheEditorsDefaultStoresNothing`、`PopupOverridesFragmentTest$Row.anEmptiedListIsOffItsRowGoneToo`、`SwipeSlotsUatTest.aGroupKeysLongPressSetByName`；设备上不跑。

### ST-103 [P1] 0.6.0 新增的内置主题
- **前提**：B0-设置，**跟随系统深色模式** 开着（默认），系统是浅色模式。
- **操作**：**外观 → 主题**，从上往下翻主题列表；依次点简蓝、橙风、素雅、清心、墨灰、液态玻璃、霓虹赛博、国风·天青、机械键帽、奶油、护眼·纸色、多巴胺，每点一个回测试页 26 键打 nihao 看键盘和候选；液态玻璃、霓虹赛博、国风·天青隔一秒各截一张；机械键帽开着按键音（**声音与振动**，音色跟随主题）按几个键听；长按一个新内置主题看菜单。最后选用简蓝，手机设一个字母密码（不是 PIN：PIN 键盘不用输入法）作锁屏，重启，不解锁，在锁屏的密码框打开键盘。
- **预期**：列表里自己的主题在前，然后是动态取色、Material、Pixel、AMOLED 黑，再是上面十二个，没有 Nord、Deep Blue、Monokai；名字不带「仿…」。每个选上后键盘和候选栏是它的样子（墨灰在浅色系统下也是黑底，霓虹赛博同样）；三个动态背景的前后两张背景不同；机械键帽按键有它自己的声音。长按只有 **信息**、**导出**，没有 **删除**。重启后首次解锁前锁屏密码框打开的键盘就是简蓝（内置主题包解在设备加密存储里，解锁前也读得到），不是默认主题。
- **JVM**：`BuiltinPacksTest`（列出、顺序、不能删、解包一次）；解锁前的那一步只在设备上手工看。

### ST-102 [P1] 升级后去掉的内置主题换成新的
- **前提**：装着 0.6.0 测试版（feat/060-voice 的 debug 包），**跟随系统深色模式** 关掉。
- **操作**：依次选 Nord（深色版）、Deep Blue、Monokai，每次选完装上这一版（覆盖安装，不清数据），打开 **外观 → 主题** 和测试页看键盘；再装回测试版选下一个。
- **预期**：Nord 深色换成素雅深色，Deep Blue 换成简蓝深色，Monokai 换成墨灰，键盘就是换成的那个主题，不是默认主题，不崩溃。0.5 的名字（`NordDark`、`DeepBlue`、`Monokai`）和 0.5 的备份恢复后也一样换。
- **JVM**：`ThemePrefsMigrationTest`（`everyOldNameIsABuiltInThemeOfItsLightness`、`theLightAndDarkSlotsFollowingTheSystemAreTheVersionsTheyWere`、`movedAtEveryStartNothingTwice`）、`ThemeNameClashTest.aRefreshMovesAClashingThemeAndSyncsTheCopyBeforeTheFirstUnlock`。

### ST-106 [P1] 按键字符和快捷键：画不下的槽在设置页说明
- **前提**：B0-设置，360 dp 宽（`wm density 480`），**按键 → 滑动图标位置** 的下滑选 **底部**，键盘高度 **紧凑**，单手开。
- **操作**：**按键字符和快捷键** 选 **全键盘**，点 j，展开 **下滑** 卡片选文字，打「现在怎么样了」，等一下；点 **确定**，看页面键下面；再点 j 把文字改成「好」。手工再做一组（脚本不做）：关掉单手、键盘高度回 **标准**，**滑动方向** 勾上左、右，给 j 的左滑、右滑设命令「复制」「粘贴」，下滑设文字「现在怎么样了」；看下滑卡片的说明，再横屏回测试页看 j 键。
- **预期**：下滑卡片最下面一行灰字说键上实际画成什么（如「画不下，键上显示为图标」，竖拿横拿不同时两个都说，如「竖拿显示为图标，横拿照常显示」）；页面键下面有「j 下滑：……」同一句；改成「好」后停一下那行字消失。回测试页 j 键上画的和说的一样，竖屏、横屏（转过来看）都一样；悬浮、九键（退格下滑设长文字）也一样。五笔「按键显示」选全部字根时，字母键的槽说「字根占了位置，键上不显示（滑动照常有效）」，不说「画不下」。手工那组：说明写的就是横屏时 j 上实际画的（左右的标记横屏时挪到角上，不算画不下）；j 上下滑文字整段画得出来时不出说明。
- **JVM**：`PopupOverridesFragmentTest$Dialog.eachWaysNoteIsWhatTheKeyboardMakesOfIt`（固定字宽的量具）、`theNoteNamesTheKeyboardThatDrawsTheWayWorst`、`theNoteSaysEachRungAndBothOrientations`、`SwipeFatesParityUatTest`（设置页算的和键盘画的一致：常规、单手、悬浮、横屏分体、九键退格；下滑关着或位置选「不显示」时不说）、`each_key_says_how_its_set_way_is_drawn`；设备上跑（截图）。
- **iPhone**：`SwipeFatesTests`；一样的话，写在页面键下面和对话框那个方向的下面。

### ST-610 [P1] [共用] 鸿蒙、iPhone 的备份恢复后，乱序17、笔画的键不多出改动
- **前提**：iPhone 或鸿蒙（0.8.0 和这一版各做一遍），**按键字符和快捷键** 里改过全键盘的 h、九键的 2，没改乱序17 和笔画；做一份备份。安卓手机是新装的，双拼用乱序17，加了笔画。
- **操作**：把备份恢复到安卓，重开 App；看 **按键字符和快捷键** 的 **全键盘**、**九键**、**乱序17**、**笔画**。再把同一份恢复到 iPhone、鸿蒙上看。
- **预期**：全键盘的 h、九键的 2 是改过的；乱序17 的 h、笔画的 2 是 App 自带的。安卓很早的版本（乱序17 还没有自己的键时）做的备份，恢复到哪个平台，乱序17、笔画都带着 26 键、九键上改的。
- **JVM**：Rust `keys_changed_on_a_phone_that_copies_none_are_not_copied_after_a_restore`、`an_old_androids_keys_are_copied_wherever_its_backup_is_restored`；`PortableRestoreTest`（iPhone 模拟器做的真备份）；iPhone `BackupTests`。

### ST-107 [P0] 输入法页没有九键长按入口
- **前提**：B0，拼音的键盘选九键。
- **操作**：打开 **输入法 → 拼音** 的「九键」一栏；再打开 **按键 → 按键字符和快捷键**，点「九键」页。
- **预期**：「九键」一栏里只有连按选字母、按键字母，没有改长按的入口；九键的长按在 **按键字符和快捷键** 的九键里改。
- **JVM**：`SettingsUatTest.theNineKeysSettingsAreASectionOfEachKeyboardsPage`（比的是「九键」整栏，多出一行就失败）；设备上也跑。

### ST-108 [P0] 0.5.2 备份导入后长按照旧
- **前提**：0.5.2 导出的备份（`popup_overrides` 是 `q ! 1 Q` 和 `, 。 ？` 两行，`t9_symbols` 是 `1 . ,`）。和 JVM 测试用的是同一份数据；uat/fixtures 里没有 0.5.2 的备份，设备上跑要先在 0.5.2 上照这些设好再导出。
- **操作**：**备份与恢复** 导入这份备份，重启 App；长按全键盘 q、各键盘的 ，、九键 1；打开 **按键字符和快捷键 → 功能键**。
- **预期**：q 弹出 `! 1 Q`；所有键盘的 ， 弹出 `。？`；九键 1 的符号是 `. ,`（按中英文标点转换显示）；功能键里 ， 有"改过"的描边。0.5 给符号面板格子设的长按不再生效（Rust `the_long_presses_of_older_versions_migrate` 管）。
- **JVM**：app `KeyListsUpgradeTest.v052sLongPressesMoveOverAndTheOldOnesStay`、`.aBackupImportedIsMigratedAtTheStartAfterOr0_6sKept`。

### ST-109 [P1] 数字键盘的键能在编辑器里改
- **前提**：B0。
- **操作**：**按键字符和快捷键** 选 **数字键盘**，给 `5` 添加 `½`；回到数字键盘长按 5。
- **预期**：有数字键盘卡片；长按 5 弹出 `½`。
- **JVM**：app `PopupOverridesFragmentTest$Dialog.numberPage`。

### ST-111 [P2] 按键音音量是滑块：最左系统默认，松手响一声，按键音禁用时变灰
- **前提**：B0-设置，按键音 **启用**，模拟器或手机开着媒体声音。
- **操作**：设置 → 声音与振动 → 点 **按键音音量**；把滑块拖到最左、松手；拖到 30 附近、松手；拖到最右、松手；点确定。再把 **按键音** 设成 **禁用**。
- **预期**：对话框里显示数值随拖动变（最左是「系统默认」，其余是「N %」）；每次松手响一声按键音，30 比最右明显轻；确定后这一项的摘要是选的值；按键音禁用后「按键音音量」变灰。
- **JVM**：app `AppPrefsTest.theKeySoundVolumeIsASliderThatKeepsAnOlderLevel`（还查从 0.5/beta 升级上来的 小/中/大 读成 20 % / 50 % / 90 %：B0 不装旧版，设备上不做这一步）；松手的声音要耳朵听，手工看。

### ST-112 [P1] 按键编辑器：键盘弹出时确定点得到，添加框里点完成就添加并收起键盘
- **前提**：B0-设置。
- **操作**：**按键 → 按键字符和快捷键 → 全键盘**，点 q；点「添加字符」框，键盘弹出后看对话框；在键盘的 123 页点 7，点键盘右下的完成键。再点 **确定**；回测试页长按 q。
- **预期**：键盘弹出时对话框整个在键盘上面，**确定**、**取消** 不被键盘挡住。点完成后 `7` 加进列表、添加框空了、键盘收起，对话框还开着。确定后长按 q 弹出里有 `7`。Android 10（API 29）上一样。
- **JVM**：`PopupOverridesAddFieldTest.doneInTheAddFieldAddsAndPutsTheKeyboardAway`、`PopupOverridesAddFieldTest.theDialogKeepsAboveTheKeyboard`（窗口的调整方式和 30 起的 insets）；真键盘的窗口设备上跑。

### ST-113 [P2] 按键字符和快捷键的注音九键：每行键一样高，， 不变淡
- **前提**：B0-设置。
- **操作**：**按键 → 按键字符和快捷键**，点「注音九键」卡片，看每一行的键和右下角的 ，。
- **预期**：同一行的键一样高（组键和单键不差一截），排法和注音九键键盘一样；， 和别的键一样深，不变淡，点它说在功能键里改。
- **JVM**：`KeyShortcutsPageScreenshotTest.zhuyinNinesCapsAreOneHeightARow`（每行键面高度差不过 2 px）、`ZhuyinShortcutsUatTest.zhuyinNinesCommaSaysItIsChangedOnTheFunctionKeysTab`（， 不变淡、点了说在功能键里改）；设备上不跑。

### ST-114 [P1] 删光一组的字母后点按照旧
- **前提**：B0-设置，**输入法 → 拼音** 的 **键盘** 选「14 键」。
- **操作**：**按键 → 按键字符和快捷键 → 14 键**，点 QW，把 Q W 1 q w 全删掉（只留符号），确定；回测试页长按 QW，松手清空；点 QW、OP（打 wo）看候选。
- **预期**：长按只弹符号（没有手指下那一行，也没有 Q W 1 q w）；点 QW 仍打这一组：wo 出「我」。
- **JVM**：`PopupOverridesFragmentTest$Row.anEmptiedListIsOffItsRowGoneToo`（删光后没有那一行）；点按设备上跑。

### ST-115 [P1] 主题包的布局读得出、摆不下：画 App 自带的那个键盘，照常打字
- **前提**：B0-设置；**输入法 → 拼音** 的 **键盘** 选「14 键」。导入一个主题包，`layouts/k14.xml` 读得出、键也齐，但多一行，里面只有一个写着 `when="lang-key !lang-key"` 的键（什么时候都不出现，这一行是空的）。0.6.1 起这块放进 外观 → 布局（ST-72），要在 外观 → 布局 点「主题名 · 14 键」→ **用在…** 勾 **拼音** 才用它；注音的两块照旧由主题顶替，同样摆不下时也画 App 自带的。
- **操作**：在主题列表里点这个主题；回测试页看键盘，点 b n 所在的键（打 ni）看候选。
- **预期**：键盘不是空白：画的是 App 自带的 14 键（不是包里那个），点按照自带的分组打，ni 出「你」一类候选，和内置主题一样。
- **JVM**：`PackLayoutRefusedTest.aLayoutTheEngineRefusesDrawsTheAppsOwnOfItsId`（引擎摆放时拒绝的布局换成自带的同名布局画出来）、`PackLayoutRefusedTest.theAppsOwnLayoutDrawnInsteadIsTypedAsTheBuiltInGroups`（换上的自带 14 键按内置分组打字，被拒布局的分组不告诉引擎）、`PackLayoutRefusedTest.aLayoutRefusedIsNotMadeAgainAsWhatTheKeysShowChanges`（拒过的布局按布局和摆放它的环境记住：尺寸、输入框、输入法、Shift 这些，键上显示的东西变了也不再摆一次、不再记日志）、`PackLayoutRefusedTest.aRefusalInUseIsKeptThroughManyOthersAndLoggedOnce`（拒过的按最近用到的留 64 条，别的环境再多，在用的那个也不被挤掉：不再摆一次、不再记日志）、`PackLayoutRefusedTest.aLayoutRefusedInOneStateIsDrawnInAnotherAtTheSameSize`（在一种状态下拒过，同样尺寸的另一种状态照样画包里的布局）、`PackLayoutRefusedTest.theKeysTypedOnBeforeTheLayoutDrawnChangedSendTheDrawnLayoutsCodes`（打过字以后换成自带的布局画，或反过来，每个键都发画出来的那个布局的码，不留着上一个布局的）、`PackLayoutRefusedTest.aZhuyinKeyWhoseFaceChangedSendsTheSymbolItShows`（同一个根因在注音键上：包里的 `<variant>` 改了键面的注音键，发出的是键上显示的那个符号，不是上一个键面的）；导入时就读不出的布局见 ST-72；设备上不跑。

### ST-116 [P2] 主题制作网页：只有深色版的主题勾「这个主题有浅色版」
- **不在 0.5.x 跑**：只在电脑浏览器上手工跑。
- **前提**：电脑浏览器打开 `web/theme-maker/build/index.html`（做法同 ST-56）；一张浅色图片（大半是白的就行）。只有深色版的主题从网页的内置主题新建：App 里长按内置主题没有反应、导不出来（ST-35）。
- **操作**：**文件 › 新建…**，在「从内置主题改」里点 **Monokai**（只有深色版，App 里叫「墨灰」）；进 **背景**，**选图片…** 选那张浅色图片；进 **颜色**，看开关的名字；顶栏切到浅色，点 **从背景图取色**，看预览里按键和字的颜色；顶栏切到深色，再点一次，再看；然后勾上 **这个主题有浅色版**；顶栏切到浅色，改一个颜色；**文件 › 保存 .theme**；把保存的文件导入 App（**外观 → 主题 → 新增主题 → 导入主题文件**），系统深浅色各看一次。
- **预期**：开关写的是「这个主题有浅色版」（不是「这个主题有深色版」）；两次 **从背景图取色** 写的都是深色配色（深色的键、浅色的字），不因顶栏在浅色、图片是浅色就写成浅色配色（只有深色版的主题，那一份颜色就是 App 深色时用的）；勾上后页面不报错，浅色版先用和深色版同样的颜色（开关这时照常写「这个主题有深色版」并勾着），改的那一个只改浅色版；保存的 `theme.xml` 里有深浅两版；App 收下它，系统浅色时用浅色版（改过的那个颜色），深色时是从背景图取的深色配色。
- **JVM**：没有；深浅两版的读写和只有深色版时从背景图取色写深色配色由 web/theme-maker 的 `form.test.mjs`（`F.withDark`、`a dark-only theme: its colours shown and set in its one block, its switch adds a light version, never drops the dark`）查，开关的样子和按钮在页面上的效果没有自动测试，这一条在电脑浏览器上手工跑。

### ST-117 [P1] 编码行的三个选项；选「输入框里」先看说明
- **前提**：B0-设置。
- **操作**：**外观 → 大小与样式**，点 **编码行**；看选项；选「输入框里（实验性）」，在说明上点 **取消**；再选它，点 **确定**；再改回「浮在键盘上方」。
- **预期**：三个选项依次是「嵌在键盘里」「浮在键盘上方」「输入框里（实验性）」；选「输入框里」先弹说明（拼音进框、应用看得到、转屏换框可能留下、哪些框仍在键盘上方），取消后还是「浮在键盘上方」，确定后才是「输入框里（实验性）」；改回别的选项不弹说明。
- **JVM**：`SettingsUatTest.theCodeRowsThreePlacesTheFieldOnlyOnceItsNoteIsAgreedTo`；设备上不跑。

### ST-118 [P1] 编码行在输入框里：键盘和浮在上方时一样高，14 键的小条只有音节
- **前提**：B-IF，**键盘** 选「14 键」。
- **操作**：点 n i，看键盘上方和框。
- **预期**：键盘的高度和「浮在键盘上方」时一样；拼音在框里，键盘上方的小条只有音节（ni、mi 一类），没有拼音。
- **JVM**：`FloatingCodeStripUatTest.withTheCodeInTheFieldTheStripShowsTheSyllablesAlone`、`FloatingCodeStripUatTest.theKeyboardIsAsHighOnEveryKeyboardAndLowerThanEmbedded`；设备上不跑。

### ST-119 [P2] 开发者页：语音改字问过几次、记住几次
- **前提**：B0-设置，打开过开发者选项。
- **操作**：照 VO-41 问一次、点 **记住**；打开 **开发者**。
- **预期**：有一行「语音改字：问过 1 次，记住 1 次」，点它没反应。点了 **撤销** 的不算记住。
- **JVM**：`DeveloperUatTest.voiceCorrectionsAskedAndRememberedAreCounted`、`VoiceAskUatTest.aWordTypedAgainIsAskedAboutAndRememberedOnATap`（问一次计 1、记住计 1、撤销减回）；设备上不跑。

### ST-120 [P1] 按键字符和快捷键：把一个键的上滑设成笔画
- **前提**：B0-设置，**输入法 → 拼音** 的 **键盘** 选「九键」；**通用输入** 的 **在键上划** 是「关」（默认）。
- **操作**：**按键 → 按键字符和快捷键 → 九键**，点 3（DEF），展开 **上滑** 卡片，点 **命令** 旁的 **换**，选「笔画：撇」，确定；回测试页看 3 键；打 wang（9264），在 3 上向上滑；清空后什么都不打，在 3 上向上滑。再把 **在键上划** 改成「笔画/声调筛选」，什么都不打，在 3 上向上滑；再打 wang，在 3 上向上滑。
- **预期**：命令列表里有「笔画：横」「笔画：竖」「笔画：撇」「笔画：点」「笔画：折」；3 键角上画着撇（丿）。打着 wang 时上滑：编码行多一个 `丿`，候选只剩第一个字起笔是撇的（按大陆规范笔顺，和字卡上的一样：「往」「腰」留着，一横起笔的「艳」不在），和在键上画一撇一样；不打 3 的 DEF。什么都没打时上滑：什么都不打出来，也不打 DEF；选「笔画/声调筛选」时也一样。选了「笔画筛选」后打着 wang 上滑 3：照样是编码行多一个 `丿`（这个键的上滑是你设的，赢过画出的笔画，见 KB-144；没设的方向和别的键照样画笔画，见 KB-42），3 的对话框里不再写笔画筛选时滑不到。
- **JVM**：`SwipeSlotsUatTest.aStrokeSlotSendsItsStroke`（键上画撇；九键和全键盘上滑发出撇的笔画键、不打键上的字母、不先上屏，打着拼音和没打字、「在键上划」关和笔画/声调筛选没打字都一样；笔画筛选打着拼音时上滑 3、上滑九键的 1 也发出撇）、`SwipeSlotsTest.aStrokeIsStoredAsACommandInFormatOne`（存法不升版本，0.6.0 读到只把这一槽当默认）；`StrokeFilterUatTest.nineKeysWangThenAPieKeepsWhatTheMainlandStartsSo`（uatTest，真数据：9264 画撇，编码行 `wang 丿`，首选「往」，没有「艳」，前 60 个候选的首字按大陆笔顺都是撇起笔）；引擎怎么筛候选、编码行的 `丿` 也见 KB-42 的 uatTest；设备上跑。

### ST-125 [P1] 按键字符和快捷键：「使用变量」、插入变量、预览、写错的名字
- **前提**：B0-设置；**按键 → 按键字符和快捷键 → 全键盘**，点 q。
- **操作**：勾输入框旁的 **使用变量**；点 **插入变量** 看列表；框里写 `$month月$day日`，看下面；改成 `$yaer年`，看下面；改回 `$month月$day日`，添加，确定；再点 q，点列表里这一项，看按钮排；展开 **下滑** 卡片选 **文字**，填 `${fullhour}:${minute}` 并勾它下面的 **使用变量**。
- **预期**：勾上后框里的提示变成「整段算一项，比如 $month月$day日」，出现 **插入变量**；列表每行是变量名、说明和现在的值，选了在光标处插入 `${名字}`；框下实时写「现在打出：11月14日」；写错的名字下面红字「不认识 $yaer，会被去掉；要打出 $ 就写 $$」。整段（去掉首尾空白、换行变空格，最多 64 个字）存成一项，键帽下边写「变量」，读屏念「…，变量」。选中它时按钮排的 **使用变量** 开着（读屏念「使用变量，已开」），**不转中文标点** 置灰，上面一行写它现在打出的值。滑动文字槽勾上后同样有插入变量和预览。
- **JVM**：`PopupMarksEditorTest.aFieldOfVariablesIsOneItemOfThemPreviewedAndTold`、`PopupMarksEditorTest.anItemOfVariablesIs64AtMostAndInsertedByName`、`PopupMarksEditorTest.aSwipesTextOfVariablesIsSetAndPreviewed`；ime-core `TextVariablesTest`、`RustListEditorTest`；设备上的一遍随 KB-93。
- **iPhone**：`SwipeFatesTests.testVariablesAreListedPreviewedAndTheirMistakesTold`。

### ST-126 [P2] 用了变量和「不转中文标点」的设置：备份恢复、降级到 0.6.0
- **前提**：ST-125、KB-98 做过；装着 0.6.0 的 APK 备用。
- **操作**：**备份全部**，清数据，**从备份恢复**，看 q 和，键；装 0.6.0（覆盖安装，数据留着），看长按和上下滑；不改任何设置，装回 0.6.1 再看；再装 0.6.0，在 **按键字符和快捷键** 里改任意一个滑槽，装回 0.6.1 再看。
- **预期**：恢复后两项和它们的标记都在。0.6.0 里所有键的长按都回默认，不只带标记的那几个（带标记的列表存成 `@3`，它认不出，不坏、不改写），上下滑里带变量的槽回预设，其他槽照旧；装回 0.6.1 后都还在。**在 0.6.0 里改过任何滑槽后**，装回 0.6.1 带变量的那个槽是预设（0.6.0 整份重写时把它丢了；CHANGELOG 写明）。
- **JVM**：ime-core `DowngradeTo060Test`（0.6.0 的读法读到 `@3` 和 `vtext:`：长按回默认、那个槽回预设、其他槽在）、`KeyListsFormatTest`；备份和降级在设备上手工做。

### ST-127 [P1] 按键字符和快捷键：「不转中文标点」只对中文标点会转的英文标点
- **前提**：B0-设置；**按键 → 按键字符和快捷键 → 全键盘**，点 q。
- **操作**：勾输入框旁的 **不转中文标点**，看提示；再勾 **使用变量**，看前一个；勾回 **不转中文标点**，框里写 `, ab .`，添加，确定；再点 q，分别点 `ab` 和 `,`，看按钮排，点按钮排的 **不转中文标点**。
- **预期**：输入框旁两个勾选框只能勾一个；勾 **不转中文标点** 时写「只对有中文写法的英文标点有效」；添加后 `,` 和 `.` 的键帽下边写「原样」，`ab` 不带。选 `ab` 时按钮排的 **不转中文标点** 置灰，选 `,` 时开着（读屏念「不转中文标点，已开」），点一下关掉（「已关」）。**功能键** 里的键只开这一项、不改列表时也存下。
- **JVM**：`PopupMarksEditorTest.noChinesePunctuationIsForTheMarksATableConverts`、`PopupMarksEditorTest.aKeyOfTheUsersOwnTableCanBeKeptAsIs`、`PopupMarksEditorTest.aDefaultListMarkedAloneIsStored`；engine-binding `RustListEditorTest`；设备上的一遍随 KB-98。

### ST-128 [P1] 主题换栏上的图标：菜单键两态、撤销、剪贴板、表情；换回内置主题恢复自带
- **前提**：B0-设置；**外观 → 大小与样式** 的 **跟随系统深色模式** 关。一个主题包（Nord 改名 `uat-bar-icons`），带 `<icon>`：`toolbar-expand`、`toolbar-collapse`、`undo`、`more`、`emoji`、`clipboard`（各是一个实心方块的 SVG）。
- **操作**：导入并点这个主题，回测试页看工具栏收着时的菜单键；点开工具栏看撤销、重做、⋯、表情；复制一段字，看候选栏上的剪贴板建议条；再换回内置的 Nord 看一遍。
- **预期**：菜单键收着、展开都是方块（主题写了的），撤销、⋯、表情、剪贴板建议条的图标是方块，没写的重做是自带的图；换回内置主题后全是自带的图。
- **JVM**：`BarIconsThemeTest.aThemesBarIconsAreDrawnTheOnesItDoesNotWriteTheApps`（写了的画主题的、没写的画自带的、剪贴板条）、`BarIconsThemeTest.aBuiltInThemeDrawsTheAppsAgain`；ime-core `BarIconsTest.everyToolbarButtonAndTheMenuKeyHaveANameAThemeMayWrite`（每个按钮都有名字）；设备上不跑。

### ST-129 [P1] 主题换 `undo`：工具栏的撤销和键上的撤销快捷键一起换
- **前提**：B0-设置，跟随系统深色模式关；一个只带 `<icon name="undo">` 的主题包（0.6.0 做的、换过 `undo` 的主题也是这样）；**按键字符和快捷键** 里 z 的上滑设成 **撤销**，**滑动列** 里给「数字键盘」那一类 **加命令…** 加上 **撤销**、**复制**。
- **操作**：导入并点这个主题，看 z 键角的撤销图标；点开工具栏看撤销按钮；到测试页普通框点 **123**，把左列滑到最下面看撤销、复制。
- **预期**：三处的撤销是同一张主题的图（一个名字一个意思）；列里的复制是 App 自己的图标（主题没带 `copy`），不空着；列里的图标不先闪 App 的再换成主题的。升级到 0.6.1 后 0.6.0 的这种主题，工具栏的撤销也换成主题的图（CHANGELOG 写明）。
- **JVM**：`BarIconsThemeTest.aThemesUndoIsTheToolbarsAndTheShortcutsAlike`；`ScrollColumnIconTest.aCommandDrawsTheThemesIconElseTheApps`（列里的命令：主题有就画主题的，没有画 App 的，还没读出来时什么都不画、读出来再画主题的）；ime-core `BarIconsTest.aNameIsOneThingDone`（和快捷键同名的正好是做同一件事的 10 个）；设备上不跑。

### ST-130 [P2] 只换菜单键的一态；没换 `hide-keyboard` 时栏上和键上的收起图标各是各的
- **前提**：B0-设置，跟随系统深色模式关；一个只带 `<icon name="toolbar-expand">` 的主题包；一个只带 `undo` 的主题包。
- **操作**：点第一个主题，看菜单键；点开工具栏，看菜单键；再收起。点第二个主题，点开、收起工具栏看菜单键；看工具栏的收起键盘按钮和键盘上收起键盘的快捷键图标。
- **预期**：第一个主题：收着时是主题的图、不转；展开时是自带的 ⌄（朝左，从右往左排的语言朝右），两态之间淡入淡出，不转（「禁用动画」开着时直接换）。第二个主题：菜单键像以前一样转着变。没换 `hide-keyboard` 时工具栏上是 ▾、键上是带 ⌄ 的键盘，换了以后两处都是主题的图。
- **JVM**：`BarIconsThemeTest.aThemeOfOneMenuStateDrawsThatOneTheOtherTheAppsTurnedNeitherTurned`、`BarIconsThemeTest.hideKeyboardsImagesAreEachPlacesOwnTillAThemeWritesIt`、`BarIconsThemeTest.menuIconsNoneDrawnTurnTheAppsAsEver`（主题没有菜单图、或菜单图读不出时照旧用 App 的、照旧转）；设备上不跑。

### ST-131 [P2] 主题制作网页：图标按画在哪里分组，候选栏预览画出工具栏图标
- **前提**：电脑浏览器打开主题制作网页，从内置主题开始。
- **操作**：点 **字和图标**，往下看「换图标」；给 `undo` 换一个 SVG，看候选栏预览。
- **预期**：图标分「回车键、键、快捷键的命令、栏、状态面板和编辑面板」几组；`undo` 在「快捷键的命令」和「栏」里各一行，各注明「也在」另一组；`hide-keyboard`、`choose-keyboard` 注明栏上自带的图和键上的不同。候选栏预览的工具栏按钮画真图标（菜单键自带的 ⌄ 朝右），换了 `undo` 后第二个按钮是新图，剪贴板按钮用开着的图标颜色。
- **JVM**：`web/theme-maker/test/panels-smoke.mjs`（分组、两处的 undo、hide-keyboard 的注明）、`engine.test.mjs` 的 paintIcon 和 bar-icons 两条；`EnginePaintTest.theBarsIconsAreThePages` 生成分组；在电脑浏览器上手工看预览。

### ST-132 [P1] 主题换状态面板和编辑面板的图标；设置页还是自带的
- **前提**：B0-设置，跟随系统深色模式关；一个主题包带 `theme`、`trad-simp-off`、`punctuation`、`keyboard-settings`、`app-settings`、`clipboard`、`backspace`、`floating-dock`、`floating-resize`、`one-handed-exit`、`touch-keyboard`、`candidates-prev` 的 `<icon>`。
- **操作**：点这个主题；点开工具栏点 ⋯ 看各格和右上角的齿轮；点中文标点让它关掉再看；点开编辑面板看剪贴板和退格、方向键；打开符号面板看底排的 123、表情面板；开悬浮键盘看条上回到底部和调大小的按钮；开单手模式看旁边空白里的按钮；接实体键盘打字看浮动候选窗的键盘按钮和翻页箭头；进设置页看图标。
- **预期**：主题、简体、中文标点（开着时）、虚拟键盘的格子和齿轮是主题的图；中文标点关掉后是自带的（`punctuation-off` 没写），其它没写的格子也是自带的；编辑面板的剪贴板、退格是主题的，方向键是自带的；123、表情跟着键上的 `number-pad`、`emoji`；悬浮键盘回到底部、调大小的按钮是主题的；单手模式旁边退出单手的按钮是主题的，左右挪的箭头是自带的；浮动候选窗的键盘按钮和往前翻的箭头是主题的，往后翻的是自带的；设置页里全是自带的。
- **JVM**：`BarIconsThemeTest.theStatusPanelsCellsAndGearAreTheThemes`、`BarIconsThemeTest.thePanelsButtonsDoingACommandsJobAreTheThemes`、`BarIconsThemeTest.everyCellHasAName`、`BarIconsThemeTest.theButtonsBesideTheKeysAreTheThemes`、`BarIconsThemeTest.theFloatingCandidateWindowsKeyboardButtonIsTheThemes`；设备上不跑。

### ST-121 [P1] 通用输入：在键上划三项，下面是「手写」小节
- **前提**：B0-设置。
- **操作**：打开 **通用输入**，点开 **在键上划**；往下看「手写」小节，把 **停笔多久算写完一个字** 改成"很短（0.3 秒）"，回测试页打开手写写「人」。
- **预期**：在键上划是滑行输入、笔画筛选、关三项；「手写」小节里有停笔时间；改了马上按新时间（停笔 0.3 秒就写完），不用重开键盘。各输入法自己的页里没有停笔时间。
- **JVM**：`SettingsUatTest.keyDrawingIsOneListOfItsChoices`、`InputMethodSettingsScreenTest.keyDrawingIsOneChoiceSummarizedByItself`、`InputMethodSettingsScreenTest.thePauseOnTheSharedPageIsTheAppsPreference`（在通用输入页、存在应用设置里、拼音页没有）、`HandwritingUatTest.aShortAndALongPause`（改了马上按新时间）；设备上不跑。

### ST-122 [P1] 输入法列表和「＋」里没有手写
- **前提**：B0-设置。
- **操作**：点 **输入法**，看列表；点右下角 **+** 看可添加的列表。
- **预期**：两处都没有「手写」（0.6.1 起手写是工具栏的开关，见 HW-41）。
- **JVM**：`KotlinHostHandwritingTest.handwritingIsNoInputMethodToAdd`（可添加的和在用的都没有 0.6.0 的手写）；设备上不跑。

### ST-123 [P1] 给书写板配过笔迹的旧主题：能导入，键上手写用得上能看清的笔迹颜色
- **前提**：B0-设置；一个 0.6.0 的主题包，给书写板配了笔迹颜色（`handwriting/pad` 的 `ink-color`），写了 `[board=handwriting]` 的规则和 `layouts/handwriting.xml`。
- **操作**：**外观 → 主题** 导入它；看主题检查的提示；回测试页打开手写写一笔。再用一个白色笔迹、浅色按键的主题写一笔。
- **预期**：能导入；主题检查提示那些规则和布局不起作用了（手写写在字母上，只读 pad 的 ink-color、ink-width）。笔迹颜色和键面对比够时键上的笔迹是那个颜色；白墨配浅色键（对比不够）时用按键文字的颜色。
- **JVM**：`HandwritingModeTest.theThemesInkOnlyWhereItStandsOutFromTheLetters`（ime-core：对比 3:1 以上才用主题的笔迹色）、`PanelThemeTest.theInkOverTheLetters`（默认是按键文字色、3.5dp）；主题检查的提示见 keyboard-scene `PanelLooksTest`；设备上不跑。

### ST-124 [P2] 表情候选、自带的日期时间说明手写写的字没有
- **前提**：B0-设置。
- **操作**：打开 **通用输入**，看 **表情候选** 和 **自带的日期时间** 的说明。
- **预期**：两条说明末尾都写着「手写写的字没有」，下面没有「不适用：手写。」一行（手写不再是输入法）。
- **JVM**：`InputMethodSettingsScreenTest.aSharedOptionSaysUnderItWhatItIsNoUseTo`；设备上不跑。

### ST-133 [P1] 主题自带布局里写的长按、角标、滑动不起作用：注音的键跟内置的
- **前提**：B0-注音全键盘；**外观 → 大小与样式** 的 **跟随系统深色模式** 关。一个主题包（Nord 改名 `uat-zhuyin-held`），带 `layouts/zhuyin.xml`：内置的注音全键盘，ㄅ（`shortcut="zyfull/1"`）上加了 `alt="!"` 和 `swipe-up="commit:ㄅㄅ"`（0.6.0 的包可以这样写）。
- **操作**：先在测试页看 ㄅ 的键角、在 ㄅ 上向上滑；**外观 → 主题 → 新增主题 → 导入主题文件** 选这个包，看确认框，点 **导入**，点这个主题；回测试页看 ㄅ 的键角、在 ㄅ 上向上滑。
- **预期**：确认框写「此主题包含自定义布局：zhuyin……」，另有一行「主题自带的布局里有 2 处长按、角标、滑动的写法不起作用：0.6.1 起主题只管样子，这些由 按键 → 按键字符和快捷键 管。」；能导入。换上后 ㄅ 的键角和上滑打出的跟换主题前一样（内置的），不画 `!`、不打 ㄅㄅ。
- **JVM**：`ThemePackLayoutsTest.aPacksZhuyinKeysAreHeldAndSwipedAsTheAppsTheUsersFirstKept`（报告 3 处不起作用、`commit:` 只数换过之后的；键的上滑是内置的，键角和首选等于内置的，用户设过首选的键用用户的）、`ThemePackLayoutsTest.theImportTellsTheKeyboardsUsedAndTheirCommitsEvenOnesWrittenAsReferences`（确认框那一行）、keyboard-scene 的 `key_data_of.rs`；设备上跑。

### ST-147 [P1] 外观 → 布局：三段列出自带的布局，点卡片只在预览里换
- **前提**：B0-设置；没导入过布局。
- **操作**：打开 **外观**，看页签；点 **布局**；看三段和卡片；点「14 键」卡片看上方预览；点「数字键盘」卡片看预览；长按「26 键」卡片；切到 **主题** 页看预览；回测试页打 `nihao`。
- **预期**：页签是 主题、大小与样式、布局。布局页分 **字母键盘**（26 键、18 键、14 键、九键、乱序17、注音大千、注音九键）、**数字键盘**、**符号面板** 三段，卡片按当前主题的颜色画出这块键盘的按键，下面是名字；右下角有 **+**。点 14 键，预览换成 14 键；点数字键盘，预览换成数字键盘。长按自带的卡片没有菜单。切到主题页，预览回到原来的键盘；测试页里用的键盘没变（只是预览）。
- **设备**：模拟器。

### ST-148 [P1] 导入布局：确认框，再导入新版本替换
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/` 的 `uat-qwerty-1.0.layout`、`uat-qwerty-1.1.layout`（`adb push` 到 `/sdcard/Download/`）。
- **操作**：**外观 → 布局** 点 **+**，看菜单；选 **导入布局文件**，选 `uat-qwerty-1.0.layout`，看确认框，点 **导入**；再导入 `uat-qwerty-1.1.layout`，看确认框，点 **取消**；再导入一次 1.1，点 **导入**。
- **预期**：菜单有 **导入布局文件**、**在网页上做布局**（下面小字说做好后回来导入）。确认框标题含「UAT 26 键」，上面是按当前主题画的 26 键预览，下面写作者 UAT、版本 1.0、许可 CC0、说明「验收测试用……」、能用在拼音、双拼、英文的键盘，有 1 个键会直接打出写好的文字「哈哈」，注意里写「缺 A 键，码表不能用」（A 键打的是「哈哈」，不是字母 a）。导入后问「现在就用在」哪些输入法（点 **先不用**），提示已导入，字母键盘段 26 键、18 键、14 键、九键之后多一张「UAT 26 键」。1.1 的确认框写「替换已有的『UAT 26 键』1.0 → 1.1」；取消后长按看信息仍是 1.0；再导入后信息是 1.1，列表里仍只有一张。
- **JVM**：`LayoutImportTest.theUatsLayoutsAreJudgedAsItSays`（这三个文件的判定）、`CustomLayoutsTest.aLayoutImportedIsListedInItsFamilyAndReplacedByItsId`；确认框和列表在设备上看。

### ST-149 [P1] 导入不合格的布局：列出问题，什么都不留
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-qwerty-bad.layout`，再放一个不是文字的文件，改名 `uat-not-text.layout`。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选 `uat-qwerty-bad.layout`；再选 `uat-not-text.layout`。
- **预期**：第一个对话框说布局不能导入，列出「第 N 行：键「…」显示的字太长：最多 16 个字符」一条；第二个提示「这个文件不是布局（不是文本文件）」。两次之后列表不变，手机上没有留下布局文件。
- **JVM**：`LayoutImportTest.theUatsLayoutsAreJudgedAsItSays`、`CustomLayoutsTest.aFileTooBigOrNotTextOrWrongIsRefusedAndNothingKept`（超过 128 KB、不是文字、读不了、DOCTYPE、id 带 `../` 都拒且不留文件）、`LayoutTextsTest`（每种问题都有说法）。

### ST-742 [P2] 导入 GBK 和 UTF-16 的布局
- **前提**：B0-设置，没导入过布局。在电脑上把 `uat/fixtures/layouts/uat-qwerty-1.0.layout` 另存成两份：`iconv -f UTF-8 -t GBK` 存成 `uat-gbk.layout`，`iconv -f UTF-8 -t UTF-16` 存成 `uat-utf16.layout`（第一行仍写着 `encoding="UTF-8"`），放进「下载」。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选 `uat-gbk.layout`，看确认框，点 **导入**；长按它导出；再选 `uat-utf16.layout`，看确认框，点 **导入**。
- **预期**：两次的确认框都和 ST-148 的 1.0 一样，名字「UAT 26 键」、说明和键面的字都不乱；第二次写替换已有的。导入后打字正常，列表里只有一张。导出的文件是 UTF-8。
- **JVM**：Rust `a_file_in_another_charset_is_the_same_layout_kept_as_utf8`（GBK，UTF-16 两种字节序、有没有 BOM，声明写着 GBK 的也改成 UTF-8）。

### ST-150 [P1] 导入的布局：信息、导出、删除
- **前提**：B0-设置；导入了 `uat-qwerty-1.1.layout`（UAT 26 键 1.1）。
- **操作**：（导入后问现在就用在哪时点 **先不用**）**外观 → 布局** 长按「UAT 26 键」，看菜单；选 **信息**；再长按选 **导出**，存到「下载」；再长按选 **删除**，确认。
- **预期**：菜单是 **信息**、**导出**、**删除**。信息里有预览、作者、版本、许可、说明、能用在哪和会直接打出的「哈哈」。导出的文件名是 `UAT 26 键.layout`，内容和导入的 `uat-qwerty-1.1.layout` 一样（`adb pull` 后 `cmp`）。删除前问一次，删后卡片不见，预览回到原来的键盘。
- **JVM**：`CustomLayoutsTest.anExportIsTheFileAsItIs`、`CustomLayoutsTest.theListReadsEachFileOnceTillItChangesAndLeavesNoHalfWrittenOne`（读不出的文件列成「（读不出）」、能删）。

### ST-151 [P1] 按键字符和快捷键：八个键盘两行排开，不用横滑
<!-- 061-settings-cards.md §4 -->
- **前提**：B0-设置。
- **操作**：按键 → 按键字符和快捷键；不滑动，数顶上的键盘；点「功能键」；点「数字键盘」。
- **预期**：全键盘、九键、14 键、18 键、注音九键、注音全键盘、数字键盘、功能键 八张卡片分两行都在屏幕里，名字都是完整的，「全键盘」是选中的样子；
  点哪张哪张选中，下面卡片的标题和键跟着换；顶上那两行左右滑不动。
- **JVM**：`PopupOverridesFragmentTest$Cards.theKeyboardsAreEightCardsToPickNotARowToSwipe`、`SettingsCardsLayoutTest.smallPhonesWindow`（各种屏宽和字号下八张都在可见区里、名字不省略、同一行一样高）。

### ST-152 [P1] 按键字符和快捷键：改过键的键盘卡片角上挂个数；功能键一屏看全；标题栏撤销
- **前提**：B0-设置。
- **操作**：记下「全键盘」卡片右上角的数（没有就是 0）；全键盘里点 q，点「下滑」那张的标题，选「命令」（全选），确定；看「全键盘」卡片；点「功能键」，不滚动，数键；点标题栏的 ↶。
- **预期**：「全键盘」卡片角上的数比改之前多 1，名字还是「全键盘」；功能键里 12 个键四个一行，都在屏幕里，每个键下面有名字；点 ↶ 后「全键盘」卡片上的数回去，↶ 变灰。
  「全部恢复默认」在右上角的菜单里。
- **JVM**：`PopupOverridesFragmentTest$Cards.aKeyboardsCardSaysHowManyOfItsKeysAreChanged`、`PopupOverridesFragmentTest$Cards.theFunctionKeysAreTwelveCellsFourAcross`、`PopupOverridesFragmentTest$Cards.undoIsTheTitleBarsAndResetAllInItsMenu`。

### ST-153 [P1] 按键编辑框：三张卡片，打开就看得到上滑、下滑现在是什么
- **前提**：B0-设置，上滑、下滑默认。
- **操作**：选全键盘，点 a；不滚动，看对话框；点「下滑」那张的标题；点「长按首选」；看「下滑」的标题行；点「上滑」的标题。
- **预期**：打开时「长按菜单」展开着（@ 在手指下亮着），「上滑」的标题行写「长按首选 @」，「下滑」写「命令：全选」，三个标题行和「确定」都在屏幕里；
  点「下滑」后它展开、「长按菜单」收起成一行「首选 @ · 共 N 个」，三个标题行还都在；选了「长按首选」，标题行跟着变；点「上滑」后「下滑」收起，写「长按首选 @」。取消，键没变。
  另：「下滑」选「文字」、在它的文字框里打几个字（键盘弹出来），再点「上滑」的标题：「下滑」收起，键盘跟着收下去，不留在屏幕上。
  另：选注音九键，点一个长按列表里有字、却没有首选的注音组键：「长按菜单」的标题行写「松手打出 X，未设首选 · 共 N 个」（X 是手指下亮着的那个），下面没选中字时也写「松手打出 X，未设首选」，不写「首选 … · 共 N 个」；「上滑」「下滑」的选项里「长按首选」后面不跟字。
- **JVM**：`PopupOverridesFragmentTest$Cards.theEditorsCardsOpenOneAtATimeEachSayingWhatIsSet`、`PopupOverridesFragmentTest$Row.aGroupOfNoFirstIsSaidToHaveNone`（无首选的组：「松手打出 X，未设首选 · 共 N 个」，「长按首选」不带字）、`SettingsCardsLayoutTest.smallPhonesWindow`（三个标题行和「确定」在可见区里，按钮竖排时也是）；`FoldCardTest.a card folded over its focused field lets the focus and the keyboard go`（收起的卡里有焦点的输入框：键盘收下）。

### ST-154 [P1] 按键编辑框：出错时自动展开出错的那张；选中字符时输入框不跳
- **前提**：B0-设置。
- **操作**：全键盘里点 w；记下「添加」按钮的位置，点长按列表里一个字符，再看「添加」；点「下滑」的标题，选「文字」，不填；点「长按菜单」的标题（下滑收起）；点「确定」。
- **预期**：选中字符前后「添加」的位置一样，「设为首选」从淡变亮；点确定后对话框不关，「下滑」自己展开，文字框下写着错误；填上「好」再点确定，对话框关，w 的键角画着「好」。
- **JVM**：`PopupOverridesFragmentTest$Cards.theEditorsCardsOpenOneAtATimeEachSayingWhatIsSet`（出错的那张展开）、`PopupOverridesFragmentTest$Cards.nothingMovesAsAnItemIsSelectedOrATextChosen`（选中字符、选「文字」时不跳）。

### ST-155 [P2] 按键字符和快捷键：多选时卡片下面的勾选条是这块键盘全选
- **前提**：B0-设置。
- **操作**：点「多选」；看八张卡片；点「九键」卡片下面的勾选条；看提示；点「全键盘」卡片的名字，点 q；看两张卡片的勾选条；点「完成」。
- **预期**：多选后每张卡片下面多一条勾选框和「0/N」，整条能点，角上的数不画；勾了九键后写「已选 9 个」，九键那条是全选、「9/9」；换到全键盘点 q 后写「已选 10 个」，
  全键盘那条是半选、「1/26」，九键还是全选；完成后勾选条都不见了。
- **JVM**：`PopupOverridesFragmentTest$Cards.multiSelectsStripsChooseAKeyboardsKeysAllOrNone`。

### ST-161 [P1] 导入布局时用在拼音上，拼音用它打字
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-qwerty-1.0.layout`（a 键直接打出「哈哈」）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它，点 **导入**；在「现在就用在」里勾 **拼音**，点 **确定**；看卡片；到测试页用拼音点 a；看 **输入法 → 拼音 → 键盘**；再切到英文点 a。
- **预期**：「现在就用在」列出拼音、双拼、英文，和每个码表各一行（几个能用就列几个，只有一个时直接问「现在就用在 拼音 上吗？」）。卡片名字下写「用在：拼音」。拼音的 a 打出「哈哈」，键盘是导入的布局；拼音的 **键盘** 写「UAT 26 键（自定义）」。英文没选它，a 打出 a。
- **JVM**：`CustomKeyboardTest.aLayoutOfTheUsersIsDrawnInPlaceOfTheApps`。

### ST-162 [P1] 点卡片「用在…」：勾上、去掉
- **前提**：B0-设置；导入了 `uat-qwerty-1.0.layout`，导入后点了 **先不用**。
- **操作**：看 **输入法 → 拼音** 的 **键盘** 的选项；**外观 → 布局** 点「UAT 26 键」卡片，点底下提示条的 **用在…**；勾 **拼音**、**英文**，点 **确定**；到测试页用拼音点 a，再看拼音 **键盘** 的选项；回来再点卡片 **用在…**，去掉 **拼音**，点 **确定**；再用拼音点 a。
- **预期**：没用在输入法上时卡片下没有「用在：」，拼音的 **键盘**（和 ⋯ → 切键盘 同一份）里没有「UAT 26 键（自定义）」。点卡片上方预览换成它，底下出带 **用在…** 的提示条；「「UAT 26 键」用在」里有拼音、双拼、英文，用着的打勾。勾后卡片写「用在：拼音、英文」，拼音的 a 打出「哈哈」，拼音的 **键盘** 里有「UAT 26 键（自定义）」。去掉拼音后卡片写「用在：英文」，拼音换回全键盘（a 打 a）。
- **JVM**：`CustomKeyboardTest.anImportedLayoutIsOfferedOnlyWhereTurnedOn`（先不用的不在键盘选单里，勾上才有）。

### ST-163 [P1] 删掉正在用的布局：说清楚换回什么
- **前提**：B0-设置；导入 `uat-qwerty-1.0.layout` 时用在了拼音上。
- **操作**：**外观 → 布局** 长按「UAT 26 键」选 **删除**；看确认框，点 **确定**；到测试页用拼音点 a；看 **输入法 → 拼音 → 键盘**。
- **预期**：确认框写「删除「UAT 26 键」吗？拼音正在用它，删掉后拼音换回 全键盘。……」。删后卡片不见；拼音的 a 打 a，**键盘** 是全键盘。（基于 18 键的布局删掉后换回 18 键。）
- **JVM**：`CustomKeyboardTest.deletedWhileInUseEachInputMethodGoesBackToItsBase`、`ImKeyboardsTest`（afterDelete：有底稿换底稿，没有换全键盘）。

### ST-164 [P1] 正在用的布局文件不见了：画底稿，设置写「读不出」
- **前提**：B0-设置；导入 `uat-qwerty-1.0.layout` 时用在了拼音上；debug 构建（`run-as` 删文件）。
- **操作**：确认拼音的 a 打出「哈哈」；`adb shell run-as <包名> rm files/layouts/uat-qwerty.xml`；到测试页用拼音点 a；看 **输入法 → 拼音 → 键盘**。
- **预期**：文件删掉后拼音画全键盘（a 打 a），不崩；拼音的 **键盘** 写「uat-qwerty（读不出，暂用 全键盘）」，选择没被改掉（文件放回来就又用它）。（在 **键盘** 或 ⋯ 里选「全键盘」就存下全键盘，⋯ 里勾着的正是全键盘也一样；三个平台一样：JVM 测。）
- **JVM**：`CustomKeyboardTest.theKeyboardsListAndTheSettingsOfferItAndSayWhereItIsGone`（含选全键盘存下）、Rust `layout_page::the_full_keyboard_picked_over_a_layout_whose_file_is_gone_is_stored`（iOS 用它）、鸿蒙 `Layouts.test.ets` 的同一条、`CustomKeyboardTest.oneRefusedAsItIsReadDrawsItsBaseTheChoiceKept`（按这一版规则不合格的：字母键上放了底稿没有的命令，也画底稿）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：布局文件用 `run-as` 删掉，正式包不让。

### ST-191 [P1] 选着的布局读得出、这个输入法用不了：设置写「这里用不了」
- **前提**：B0-设置；英文的 **键盘** 选着自己的布局「我的」，这个布局读得出、画得出，但它是分组的（18 键改的），英文用不了。手机上走到这一步的路：英文用着一个 26 键的「我的」，后来导入了同一个 id 的分组布局把它替换了；或者恢复的备份里英文选着它。（双拼换成微软时，选着的 14 键布局不走这条：设置直接换成 18 键，见 `ImKeyboardsTest`。）
- **操作**：看 **输入法 → 英文 → 键盘**；到测试页用英文打字。
- **预期**：英文的 **键盘** 写「我的（这里用不了，暂用 全键盘）」，不写「读不出」；选择没被改掉（还是「我的」）；英文画全键盘，照常打字。
- **JVM**：`InputMethodSettingsScreenTest.aLayoutThatReadsButIsNotOfThisInputMethodIsSaidSo`（「这里用不了」、不是「读不出」、选择留着、画全键盘）；设备上不跑。

### ST-192 [P2] 26 键上合并出来的分组布局：按全键盘的样式、角标和长按画
- **前提**：B0-设置；网页布局编辑器从 26 键新建，把字母键合并成 18 键那样的分组，保存（文件里写 `based-on="qwerty"`、`family="grouped"`），导入手机，用在拼音上；主题里全键盘和 18 键的键样式不同。
- **操作**：在网页上看预览的键样式、角标；导入时看确认框；到测试页用拼音看键、长按一个字母分组键；看 **外观 → 布局** 这张卡片的预览。
- **预期**：手机上的键样式、角标、长按候选是全键盘（`qwerty`）的，和网页预览一致，不是 18 键的；只有跟键形有关的默认（分组键的键角、18 键 L 键的 `:`）按 18 键（它自己那一族）；确认框和网页检查里「… 是…的键，这里写的长按、角标、滑动不起作用」写的是全键盘；卡片预览和键盘画的一样。手机画不出它时退回 18 键（它自己那一族的底稿），不画带死分组键的全键盘。
- **JVM**：`CustomKeyboardTest.oneBasedOnABoardOfAnotherFamilyFallsBackToItsOwnFamilys`（样式和角标取 qwerty 的，键形默认（键角、18 键 L 的 `:`）取 k18 的，画不出时退回 k18）、`LayoutListFragmentTest.aCardBasedOnAnotherFamilysBoardIsPreviewedAsTheKeyboardDrawsIt`（卡片预览）、Rust `a_grouped_layout_on_the_twenty_six_keys_is_held_to_the_eighteen_but_told_of_its_own_base`（「是全键盘的键」）；网页那半是 node 测试 `web/theme-maker/test/engine.test.mjs`（a grouped layout on the 26 keys…；不在 `uat.py jvm` 读的结果里）；设备上不跑。

### ST-350 [P1] 从注音大千改的布局：导入后用在拼音，按注音打
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-zhuyin-1.0.layout`（从注音大千改来，ㄅ 和 ㄆ 对调）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它；看确认框；点 **导入**；问「现在就用在 拼音 上吗？」时点 **用**；看卡片在哪一段、下面写什么；到测试页用拼音看键盘第一行，点第一行最左边的键，再点回车；看 **输入法 → 拼音 → 键盘**。
- **预期**：确认框写「导入布局 UAT 注音？」和「能用在：拼音的键盘」；只问拼音（双拼、英文、码表用不了注音布局）。卡片在 **字母键盘** 段，下面写「用在：拼音」。拼音的键盘是导入的注音布局：第一行最左边是 ㄆ（App 的注音大千那里是 ㄅ），点了码行是 ㄆ，回车把 ㄆ 原样上屏，框里是「ㄆ」；拼音的 **键盘** 写「UAT 注音（自定义）」。
- **JVM**：`CustomKeyboardTest.aZhuyinLayoutIsDrawnOnTheZhuyinKeyboards`（注音大千、注音九键改的画在 App 注音键盘的位置，键按键上的符号打）、`a_zhuyin_board_is_typed_by_pinyin_and_lacks_its_symbols`（缺了注音符号、声调时提醒，要 0.7.3）；设备上照跑（真的文件选择、导入和真引擎的码行）。
- **设备**：模拟器。

### ST-360 [P1] 从乱序17 改的布局：方案是乱序17 时用在双拼，按它打；换方案时等着
- **前提**：B0-双拼，没导入过布局；**输入法 → 双拼** 的 **方案** 是"乱序17"；「下载」里有 `uat/fixtures/layouts/uat-luan17-1.0.layout`（从乱序17 改来，第一行头两个键 HP 和 Sh 对调）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它；看确认框；点 **导入**；问「现在就用在 双拼 上吗？」时点 **用**；看卡片在哪一段、下面写什么；到测试页用双拼看第一行头两个键，打 `njhb`；看 **输入法 → 双拼 → 键盘**；把 **方案** 改成"小鹤"，回测试页看键盘；再改回"乱序17"看键盘。
- **预期**：确认框写「导入布局 UAT 乱序17？」和「能用在：双拼的键盘」。卡片在 **字母键盘** 段，下面写「用在：双拼」。双拼的键盘是导入的布局：第一行最左边是 Sh、第二个是 HP（App 的乱序17 是 HP、Sh）；`njhb` 首选「你好」。双拼的 **键盘** 一行出现，写「UAT 乱序17（自定义）」，选项是「乱序17」和它。改成小鹤：键盘是 26 键；改回乱序17：又是导入的布局（Sh 在最左）。方案不是乱序17 时导入，不问用在哪里，提示「双拼方案是乱序17 时才能用「UAT 乱序17」」。
- **JVM**：`CustomKeyboardTest.aLuan17LayoutIsDrawnOnLuan17sBoard`（画在乱序17 的位置，别的方案下是全键盘）、`InputMethodSettingsScreenTest.aLuan17LayoutIsChosenUnderLuan17`（键盘一行的选项，换方案时选择留着）、Rust `layout_check.rs`（只给双拼、缺键提醒、要 0.7.3）；设备上照跑（真的文件选择、导入和真引擎）。
- **设备**：模拟器。

### ST-170 [P1] 导入数字键盘布局并用上：各种数字框都用它
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-number-1.0.layout`（1 键上写「壹」，打出的仍是 1；`pads="full phone"`，0.7.0 的写法，`phone` 算作 `full`）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它，看确认框，点 **导入**；问「现在就用作数字键盘吗？」时点 **用**；看卡片；到测试页普通框点 **123**，点「壹」；再到电话框、数字框，输入测试台的日期框看数字键盘。
- **预期**：确认框写「能用在：数字键盘」。导入后问「现在就用作数字键盘吗？」（不问用在哪些输入法），点 **用** 后提示「数字键盘现在用「UAT 数字」」，「UAT 数字」卡片在数字键盘段，下写「用在：数字键盘」。普通框点 123 出的数字键盘 1 键写「壹」，点了打出 1；电话框、数字框、日期框（各种数字框都用 123 那块，0.7.1 起电话、日期框也是）的数字键盘也是它，1 键写「壹」。
- **JVM**：`CustomPanelTest.aNumberBoardIsDrawnInEveryNumberField`、`CustomPanelTest.aNumberBoardIsMadeOnceForEveryField`、`CustomPanelTest.aBoardImportedForTheMergedPadsIsTheFullOnes`、Rust `an_older_copy_with_the_merged_pads_conditions_is_laid_out_as_the_apps_pad`、`KeyboardNamesTest`、`LayoutImportTest.theUatsPanelLayoutsAreTakenWithNoWarning`、`PanelLayoutsTest`。

### ST-171 [P1] 点卡片「数字键盘用这个」：换回内置的、再换上
- **前提**：B0-设置；导入了 `uat-number-1.0.layout`，导入后点了 **先不用**。
- **操作**：**外观 → 布局** 点数字键盘段的「UAT 数字」卡片，点提示条的 **数字键盘用这个**；到测试页点 **123** 看 1 键；回来点 App 自带的「数字」卡片，点 **数字键盘用这个**；再点 **123** 看 1 键。
- **预期**：没用上时卡片下没有「用在：」，App 自带的「数字」卡片下写「用在：数字键盘」。点「UAT 数字」后提示条写它的名字，带 **数字键盘用这个**；点了提示「数字键盘现在用「UAT 数字」」，它下面写「用在：数字键盘」，自带的那张不再写；123 的 1 键写「壹」。点自带的那张换回后 123 的 1 键写 1，「用在：数字键盘」回到自带的卡片下。
- **JVM**：`CustomPanelTest.aNumberBoardIsDrawnInEveryNumberField`、`PanelLayoutsTest.aPanelDrawsTheUsersOfItsFamilyWhereItIsDrawnTheAppsElse`。

### ST-172 [P1] 符号面板用自己的布局
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-symbols-1.0.layout`（返回键写「回去」，分类栏在右边、符号格子在左边）。
- **操作**：先到测试页点 **符** 打开一次自带的符号面板，点 **返回**；再导入它，问「现在就用作符号面板吗？」时点 **用**；看卡片；回测试页点 **符**，看面板；点「回去」。
- **预期**：自带的面板分类在左。卡片在符号面板段，下写「用在：符号面板」。再打开时符号面板的返回键写「回去」（没有「返回」），分类栏到了右边、符号格子在左边，都不压在键上；「回去」回到字母键盘。
- **JVM**：`CustomPanelTest.theSymbolPanelIsTheUsersAsItOpens`、`CustomPanelTest.aPanelOpenedBeforeHasItsCategoriesAndGridInTheNewBoardsSlots`、`LayoutImportTest.theUatsPanelLayoutsAreTakenWithNoWarning`。

### ST-173 [P1] 删掉正在用的数字键盘布局：换回内置的
- **前提**：B0-设置；导入 `uat-number-1.0.layout` 时点了 **用**。
- **操作**：**外观 → 布局** 长按「UAT 数字」选 **删除**；看确认框，点 **确定**；到测试页点 **123**。
- **预期**：确认框写「删除「UAT 数字」吗？数字键盘正在用它，删掉后换回内置的。」。删后卡片不见，自带的「数字」卡片下写「用在：数字键盘」；123 的 1 键写 1。（文件读不出时选择留着，先画自带的，卡片下写「用在：数字键盘（读不出，暂用内置的）」；选的文件不见了，自带的卡片下写「用在：数字键盘（选的布局不见了，暂用内置的）」：JVM 测。）
- **JVM**：`CustomPanelTest.oneRefusedAsItIsReadDrawsTheAppsTheChoiceKept`、`PanelLayoutsTest.thePanelsUsingALayoutGoBackOnTheAppsAsItIsDeleted`、`PanelLayoutsTest.aChoiceNotReadIsListedUnderItsPanelOneGoneOnTheAppsCard`、`CustomLayoutFilesTest.aBackupsFileIsRestoredOnlyAsTheLayoutItsNameSays`。

### ST-197 [P1] 导入缺键的布局：照样导入，要注意的地方写清楚
<!-- 063-layout-relax §2、§4 -->
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-nine-big-enter.layout`（设计里的样例「九键大回车」，只改了 id 和名字：右列没有 0，回车占右下两行）、`uat-k17-no-m.layout`（`uat-k17-1.0` 去掉 M 键）、`uat-symbols-no-grid.layout`（`uat-symbols-1.0` 去掉符号格子的槽）。
- **操作**：
  1. 导入 `uat-nine-big-enter.layout`，看确认框，点 **导入**，问用在哪时只勾 **拼音**；到测试页点「普通文本」框，按 64426，点「你好」；点大回车的下半；点 **123** 打 0。
  2. 导入 `uat-k17-no-m.layout`，看确认框，用在 **拼音**；到测试页看键盘，按 BN IO HJK A IO 打。
  3. 导入 `uat-symbols-no-grid.layout`，问「现在就用作符号面板吗？」时点 **用**；到测试页打几个字，点 **符**，点 ⌫，再点「回去」。
- **预期**：
  1. 确认框有两条提醒「没有数字键 0」「缺 ;、,、. 键，二笔不能用」，没有错误；导入后键盘就是这块：右列没有 0，回车占两行。64426 的候选第一个是「你好」，点了上屏；点回车下半换行；123 的数字键盘有 0，打得出 0。
  2. 确认框提醒「没有字母 m（密码框里也用这块键盘）」「缺 M 键，码表不能用」；键盘画的是这块 17 键（第 3 行 M 的地方空着），不是自带的 18 键；「你好」在前三个候选里。
  3. 确认框只提醒「没有符号格子的位置：没有符号可选」；面板上分类栏在，格子那块空着，什么都不盖在键上；⌫ 删掉一个字，「回去」回到字母键盘。
- **JVM**：`LayoutImportTest.theUatsLayoutsLackingKeysAreTakenAndTold`（三个文件导入、各只提醒少了什么）、`the_nine_keys_with_no_zero_are_taken_with_one_warning`、`what_a_board_lacks_is_told_once_and_taken`、`CustomKeyboardTest.oneLackingKeysIsDrawnAsItIs`、`GroupedKeyboardOwnGroupsTest.theSampleLackingALetterIsDrawnAsItIs`、`CustomPanelTest.aPanelWithoutTheGridHidesItAndItsKeysAreTapped`。

### ST-175 [P1] 升级到 0.6.1：正在用的主题带的 18 键放进 外观 → 布局，拼音换成它，看到的不变，提示一次
- **前提**：B0-设置，模拟器、debug 包，**跟随系统深色模式** 关；「下载」里有 0.6.0 的示例主题包「薄荷 17 键」（同 ST-74，脚本用 `lib/keyboard-scene/src/commonTest/data/mint-k17` 打包成 `uat-mint.theme`）；**输入法 → 拼音** 的 **键盘** 选「18 键」。
- **操作**：导入它（**一起导入** 去掉勾）并选用；`adb shell run-as <包名> rm no_backup/theme-layouts-listed`、`am force-stop <包名>`（等于从 0.6.0 升级后第一次启动）；看 **外观 → 布局**、**输入法 → 拼音 → 键盘**；到测试页点「普通文本」框看键盘上方；用拼音按 17 键的分组打 n i h a o。再 `am force-stop` 一次，回测试页。
- **预期**：第一次弹出键盘时提示「主题「uat-mint」带的17 键已放进 外观 → 布局，拼音正在用」，停约 4 秒，只这一次（再重启不再提示）。转换在后台，启动不卡；转完前弹出的键盘先是自带的 18 键，转完自己换成 17 键（布局页等转换和换选择都做完才列出，脚本在这之后才看选择和键盘）。主题带数字键盘时，数字键盘的选择同时换上，但要到下一次开始打字才用它（L5），第一次弹出的数字键盘可能还是自带的。转换中途应用被关，下次启动接着做（最多 3 次）。布局页有「uat-mint · 17 键」，卡片下写「用在：拼音」；拼音的 **键盘** 是「uat-mint · 17 键（自定义）」，键盘是 17 键（H、JK 一个键），和 0.6.0 用这个主题时一样，「你好」在前三个候选里。双拼选着 18 键时不换（17 键的分组双拼打不了，0.6.0 里双拼画的也是自带的 18 键；只在 JVM 上断言）。主题的那块缺 ⌫、回车、地球键或数字（比如 17 键少了 ⌫，0.6.0 不用它、画的是自带的）时只放进列表，拼音仍是「18 键」，不提示；只缺 ⇧ 的 26 键 0.6.0 照用，英文照样换上（只在 JVM 上断言）。缺字母的 26 键（比如删掉了 `q` 键，0.6.0 读不出那块、画的是自带的）也只放进列表、不换上、不提示；缺字母的 14 键、18 键 0.6.0 画的是它，照样换上（只在 JVM 上断言）。
- **JVM**：`ThemeLayoutsToListTest.atTheFirstStartThePacksBoardsAreListedAndThoseChosenSwitchedOnce`（放进列表、拼音英文码表换上、双拼不换、没在用的主题只放进列表、提示的字、只一次）、`aPacksBoardLackingKeysIsListedAtTheFirstStartNotChosen`（缺 ⌫ 的那块只放进列表、不换、不提示；只缺 ⇧ 的照样换）、`ThemeLayoutsToListTest.aPacksBoardLackingWhat060RefusedIsListedNotChosen`（缺字母的 26 键只放进列表、不换；按 Rust `what_lacking_060_refused_the_board_for_is_marked` 标出的 0.6.0 拒收的那块，缺字母的 14/18 键不算）、`ThemeLayoutsToListTest.aStartThatEndedInTheMiddleIsTriedAgainThreeTimesAtMost`（启动中途被杀，下次接着做并换上；第 3 次还没做完就放弃）、`aStartCountsItsTry`、`theStartListsOffTheMainThreadAndSwitchesOnItAfter`（后台转换、之后主线程换上；之间什么都没换、键名设置没拷、导入只等转换、这期间恢复记下的留给下次）、`aStartKilledBetweenItsListingAndItsSwitchSwitchesAtTheNext`（转完、换之前被杀，标记都没写，下次按记录的 id 换上）、`theSwitchIsPlannedOnTheSettingsAsItIsMade`（换时按当时的设置算）、`aPanelSetToALayoutGoneCountsAsNone`（数字键盘选的布局已删，按没选算）、`KotlinHostTest.theThemeLayoutsChosenAreToldOnce`（提示看到为止、只一次）、`EngineNoticesTest.newsUntilSeenSaysTheTimeItAsks`；ime-core `ThemeLayoutSwitchTest`（每个输入法换不换：显示的那块、双拼的分组、微软双拼没有 14 键、码表要额外键、数字和符号）；设备上走一遍重启、提示、布局页和打字。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：「升级后第一次启动」靠 `run-as` 删掉启动标记文件，正式包不让。

### ST-193 [P2] 升级时主题带的 18 键改了键名：在旧键上设的长按关闭、上滑跟着新键走
- **前提**：同 ST-175（0.6.0 的「薄荷 17 键」导入并选用、拼音的 **键盘** 是「18 键」），升级前先在 **按键 → 按键字符和快捷键** 的 18 键里：点 H，把 **长按菜单** 关掉，**上滑** 选「文字」填 `嗨`，确定；点 JK，把长按列表删到只剩 k，确定。
- **操作**：照 ST-175 升级（`rm no_backup/theme-layouts-listed`、`am force-stop`）；到测试页用拼音长按 17 键的 HJK，在 HJK 上向上滑；看 **按键字符和快捷键** 里「uat-mint · 17 键」的 HJK。
- **预期**：HJK（主题里写的是 18 键 H 的键名 `g18/h`，转成布局时改了名）带着 H 的设置：长按不弹出列表，上滑打出「嗨」，没设的下滑照旧；设置里 HJK 的 **长按菜单** 是关着的，**上滑** 是文字「嗨」。JK 的「只剩 k」不搬到 HJK 上（17 键没有 JK 键）。18 键自己的 H、JK 设置照旧留着，换回 18 键还是原样。
- **JVM**：`RenamedKeysTest.swipesAreCopiedEachWayApart`（上滑、下滑各自搬，没设的那个方向不搬，新键名已有用户自己的设置时不盖）、`ThemeLayoutsToListTest.theSettingsOfARenamedKeyAreCopiedUnderItsNewName`（主题包转成布局时改了名的键，旧键名的设置拷到新键名下，旧的留着）；升级在设备上的样子同 ST-175。

### ST-176 [P2] 跟随系统深色模式时浅色、深色主题都带 18 键：换上显示的那个，另一个只进列表
- **前提**：B0-设置，**跟随系统深色模式** 开，系统是浅色；浅色选主题包「day」，深色选主题包「night」，两个都带 `layouts/k18.xml`（名字分别是「日 17」「夜 18」）；**输入法 → 拼音** 的 **键盘** 选「18 键」。从 0.6.0 升级上来（或删 `no_backup/theme-layouts-listed` 后重启）。
- **操作**：弹出键盘看提示；看 **外观 → 布局** 和 **输入法 → 拼音 → 键盘**。
- **预期**：两块都在布局页（「day · 日 17」「night · 夜 18」）；拼音的 **键盘** 是「day · 日 17（自定义）」；提示两行：「主题「day」带的日 17已放进 外观 → 布局，拼音正在用」「深色主题「night」带的夜 18也在列表里，没有换上」。只一个主题带这块时，不管它在浅色还是深色那边，都换上它。
- **JVM**：`ThemeLayoutsToListTest.bothSlotsPacksOfOneBoardTheShownOnesChosenTheOthersToldOf`、ime-core `ThemeLayoutSwitchTest.both slots' packs with the same board, the shown one's switched in, the other's aside as Q15 has it`；设备上不跑。

### ST-177 [P1] 网页示例「17 键」：导入、用在拼音上，HJK 一个键打字
- **前提**：B0-设置，没导入过布局；「下载」里有 `web/theme-maker/examples/layouts/k17.layout`（网页键盘布局页「从示例开始」的 17 键原文件）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它，看确认框，点 **导入**；在「现在就用在」里勾 **拼音**，点 **确定**；到测试页用拼音看键盘；点 **HJK**、再点 **A**，看候选；点空格。
- **预期**：确认框「导入布局 17 键？」，能用在拼音、双拼的键盘，没有要注意的地方。「现在就用在」里有拼音和双拼。拼音的键盘第二行是 A、SD、FG、HJK、L 五个键（没有单独的 H、JK），第一、三行和 18 键一样；点 HJK、A 后预编辑是 ha、ja、ka 里的一个，有中文候选，空格上屏一个汉字。
- **JVM**：`each_checks_clean_where_it_says_it_is_used`、`each_drawn_in_every_form_as_held`（keyboard-scene，JVM 和 JS）、`GroupedKeyboardOwnGroupsTest`（自己分组的键盘把组告诉引擎）；网页：`test/layout-maker.test.mjs`（17 键的结构、从示例新建）。

### ST-178 [P1] 网页示例「AZERTY」：拼音、英文都用它
- **前提**：B0-设置，没导入过布局；「下载」里有 `web/theme-maker/examples/layouts/azerty.layout`。
- **操作**：导入它，「现在就用在」里勾 **拼音**、**英文**，点 **确定**；到测试页用拼音看键盘，点 N、I，看候选，点空格；切到英文，点 A、Z、N 后面的 **'**。
- **预期**：「现在就用在」列出拼音、双拼、英文，和每个码表各一行（五笔、仓颉、自然码、二笔、五笔拼音）。键盘第一行从左是 A Z E R T Y U I O P，第二行 Q S D F G H J K L M，第三行 W X C V B N 后面一个 **'**。拼音点 N、I 有中文候选，空格上屏汉字；英文打出 `az'`。
- **JVM**：`each_checks_clean_where_it_says_it_is_used`（拼音、双拼、英文、码表都能用，没有警告）、`each_drawn_in_every_form_as_held`（分体时第三行分成两半不缩小）；网页：`test/layout-maker.test.mjs`（AZERTY 的行，双拼、码表时出 `;` `*`）。

### ST-179 [P1] 网页示例「大按键数字键盘」：123、小数框、电话框都用它
- **前提**：B0-设置，没导入过布局；「下载」里有 `web/theme-maker/examples/layouts/big-number.layout`（不写 `pads=`：123 和各种数字框）。
- **操作**：导入它，看确认框，问「现在就用作数字键盘吗？」时点 **用**；到测试页普通框点 **123**，看键盘，点 1、2、⌫、5；再到小数框（`#decimal`）、电话框看数字键盘。
- **预期**：确认框写「能用在：数字键盘」。卡片下写「用在：数字键盘」。123 打开的是它：一行四个键（1 2 3 ⌫），回车竖着占两行，左下是 **符**、**返回**，没有 `=`、`,`；点 1、2、⌫、5 打出 15。小数框也是它，6 右边是 `.` 和 `-`；电话框也是它（0.7.1 起，回车占两行）。
- **JVM**：`each_checks_clean_where_it_says_it_is_used`、`each_drawn_in_every_form_as_held`（每种输入框各画一次）、`CustomPanelTest.aNumberBoardIsDrawnInEveryNumberField`；网页：`test/layout-maker.test.mjs`（大按键数字键盘的几何和 pads）。

### ST-180 [P2] 导入分体时分不成两半的布局：确认框警告这一行会整行缩小
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-split-1.0.layout`（26 键，`on-split="split"`，第一行 Q、W 写 `split="after"`，`split="halves"` 的这一行只剩 8 个键可分）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它，看确认框；点 **导入**，问「现在就用在」时点 **先不用**。
- **预期**：确认框标题「导入布局 UAT 分体？」，能导入（不是错误），「注意：」下面一条「分体时这一行在「360dp」有 8 个键，不是 9 或 10 个，分不成左右两半，只能整行缩小」（台湾正体同义）。导入后列表里有「UAT 分体」。网页键盘布局页打开这个文件，「问题」里同样有这条警告。
- **JVM**：Rust `a_split_row_that_cannot_be_halved_is_told`（JVM 和 JS：几个键、哪一行、只在分体的键盘、`split="after"` 不算、主题包的布局也警告）、engine-binding `LayoutImportTest.theUatsSplitRowThatCannotBeHalvedIsTakenWithAWarning`（这个文件的判定）、app `LayoutTextsTest`（每个检查结果都有说法）；网页 `test/layout-maker.test.mjs`（每个检查结果都有说法）。

### ST-185 [P1] 按键字符和快捷键：正在用的布局多一张卡片，同名键写「共用」
<!-- 061-custom-layout §9 (L6) -->
- **前提**：B0-设置；「下载」里有 `uat/fixtures/layouts/uat-names.layout`（18 键的 H、JK 并成 `HJK`，底排上面多一个打「哈」的键：文件里上滑写「哈哈」，长按写「嘿」，都不起作用）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它，点 **导入**，「现在就用在」只勾 **拼音**，点 **确定**；**按键 → 按键字符和快捷键**，看顶上的卡片；点「UAT 键名」；看 `WE`、`HJK`、`哈` 三个键；点 `WE`，看对话框顶上，取消；点 `哈`，看长按菜单和上滑。
- **预期**：卡片多出一张「UAT 键名」，在「功能键」前面。点它后下面画的是 17 键：`WE` 的下面写「共用」（在边框外，不压键的边框和下滑角标，这几行的行距跟着加；`HJK` 和同一行别的键一样高），`HJK`、`哈` 没有；`WE` 的对话框顶上写「和「18 键」共用：这里改了，那边的同名键也跟着变」；`哈` 的长按菜单是空的，上滑是默认的「长按首选」，不是文件里的「哈哈」；`HJK` 的长按菜单是 h、j、k。
- **JVM**：`PopupOverridesLayoutTabTest.aLayoutInUseHasATabOfItsOwnKeys`、`KeyShortcutPagesTest.aLayoutsTabIsMadeFromItsKeys`、`key_data_of.rs`、`SharedKeyTagTest`（26 键的窄键、最小的屏、字号 200%、横屏深色时「共用」都整个在键下面，功能键下面的名字也一样）。

### ST-186 [P2] 按键字符和快捷键：导入了没用的布局没有卡片
- **前提**：B0-设置；「下载」里有 `uat-names.layout`。
- **操作**：导入它，「现在就用在」点 **先不用**；**按键 → 按键字符和快捷键**，数顶上的卡片；回 **外观 → 布局** 点「UAT 键名」→ **用在…** 勾 **拼音**、**确定**；再看按键字符和快捷键；再去掉拼音，再看。
- **预期**：没用时还是十张（布局类的七张加「滑动列」「功能键」「宠物」），没有「UAT 键名」；用在拼音上后多出它；去掉后又不见。
- **JVM**：`PopupOverridesLayoutTabTest.aLayoutNotInUseHasNoTab`。

### ST-187 [P2] 画不全的提示：导入的布局按它的名字说
- **前提**：B0-设置；导入 `uat-names.layout` 时用在了拼音上；**外观 → 大小与样式** 的 **键盘高度** 拉到最低；**按键 → 滑动图标位置** 的下滑选「底部」。
- **操作**：**按键 → 按键字符和快捷键** 选「功能键」，点 ⌫，下滑选「文字」填「删掉这一整句话删掉这一整句话」，确定；看 ⌫ 下面的灰字。
- **预期**：画不全时说的键盘名是「UAT 键名」（如「UAT 键名：画不下，键上显示为……」，或几块键盘画得一样时不带键盘名），不是「18 键」也不是「自定义」。
- **JVM**：`SwipeFatesTest.aLayoutOfTheUsersIsNamedByItsName`。

### ST-188 [P1] 导入时提醒：布局里写的长按、滑动不起作用
- **前提**：B0-设置；「下载」里有 `uat-names.layout`（它的 `WE` 用 18 键的名字 `g18/we`，又写了下滑「我们」；`哈` 写了上滑「哈哈」和长按「嘿」）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它；看确认框；点 **导入**，「现在就用在」只勾 **拼音**，点 **确定**；到测试页用拼音在 `WE` 上下滑。
- **预期**：确认框能导入，要注意的地方里写「长按和滑动请在 App 里设：2 个键上写的不起作用」，会直接打出的文字只有「哈」。导入后 `WE` 下滑做的是 18 键 `WE` 的下滑（默认是快捷键），不打出「我们」；`哈` 上滑、长按都不打出别的。
- **JVM**：`LayoutImportTest.theUatsLayoutOfNamesIsTakenItsHeldKeyTold`、`what_a_file_writes_held_or_swiped_is_told_once`、`LayoutTextsTest`；用了自带键名又写了不同分组字母的另提醒「……长按跟它走，不按这里写的字母……」：`a_key_of_the_apps_name_is_the_apps_key_each_told_and_popups_too`。

### ST-189 [P1] 键盘布局网页：从 18 键新建，合并 H 和 JK，导入 App 后能打
- **前提**：电脑浏览器打开键盘布局页（Pages 站点的 https://sraw.github.io/youmo-ime/theme-maker/layout/，或照 ST-56 组装后的 `web/theme-maker/build/layout/index.html`）；手机上 B0-设置。
- **操作**：弹出的 **新建键盘布局** 里 **从内置键盘开始** 选 18 键，名字「我的 17 键」，id 先填 `k18`、在 id 框里按回车，看对话框；再把 id 改成 `my-k17`、按回车；预览里点 `H`，Shift 点 `JK`，在 **键** 页点 **合并成一个分组键**；看预览和下方 **问题**；**文件 › 保存 .layout**；把文件放到手机「下载」，**外观 → 布局 → + → 导入布局文件** 选它（同 ST-148），「现在就用在」点 **拼音**；到测试页，点新的 `HJK` 键，看候选。
- **预期**：id 是 `k18` 时按回车不新建，对话框不关，写着「App 自带的键盘或片段叫 k18，换一个」（回车就是点 **新建**，照样检查，不是 **取消**）；`my-k17` 按回车建成，顶栏名字是「我的 17 键」。合并后预览里 H 和 JK 成了一个键，写着 `HJK`，键盘还是分组键盘；问题里没有错误，保存出 `我的 17 键.layout`。App 收下它，字母键盘段多一张「我的 17 键（自定义）」；拼音打字时是这块键盘，点 `HJK` 后候选里有 h、j、k 开头的字（比如「好」「就」「可」），点别的键照 18 键打。
- **JVM**：web/theme-maker 的 `layout-maker.test.mjs`（`letter keys merged into a group key: the board grouped, every letter a group, checked clean`、`保存: errors keep it from being saved; …`）、`layout-smoke.mjs`（浏览器里新建（含 id 框按回车：`k18` 被拒、对话框不关，`my-k18` 建成）、合并、保存）；App 一侧 `LayoutImportTest`、`CustomLayoutsTest`；网页到 App 的整条路在电脑浏览器和设备上手工跑。

### ST-190 [P2] 键盘布局网页：有错不让存、有警告先问、草稿找回、打开 .theme；主题制作网页打开 .layout
- **前提**：电脑浏览器打开键盘布局页（同 ST-189）和主题制作页（同 ST-56）；`uat/fixtures/layouts/uat-names.layout`、`uat/fixtures/layouts/uat-old-group.layout`（UAT 17 键照 L8 之前的布局页写法，HJK 键显示的字写成 `{group:hjk}`，App 读不了）；示例主题「薄荷（动效）」的 `.theme`（主题制作页 **文件 › 新建…** 从示例里选它，再 **文件 › 保存 .theme**）；ST-72 的 `uat-layouts.theme`（带 `qwerty.xml`、`k18.xml` 两块 App 读得出的键盘和读不出的 `k14.xml`）。
- **操作**：
  0. 布局页从 26 键新建，改一个键；**文件 › 新建…** 选 18 键新建，点 ↶；把 `uat-names.layout` 拖到页面上，再点 ↶；重新拖一次，不改，重新载入页面。再新建一块 26 键，选中 w 把宽度改成 4，看「问题」，点那一条，再点 **把这一行压窄到放得下**。
  1. 布局页从 26 键新建；把一个键显示的字改成 17 个字，点 **文件 › 保存 .layout**；把它改回来，在 **源码** 里删掉 `a` 键那一行，再把一个键的宽度改得很窄，再保存。
  2. 改一处后不保存，重新载入页面。
  3. **文件 › 打开 .layout 或 .theme…** 选薄荷的 `.theme`。
  4. 主题制作页点预览上方的 **打开 .layout…**，选 `uat-names.layout`；再把 `uat-names.layout` 的 id 改成 `qwerty` 另存，用同样的办法打开。
  5. 布局页 **文件 › 打开 .layout 或 .theme…** 选 `uat-old-group.layout`；主题制作页预览上方的 **打开 .layout…** 也选它。
  6. 两个页面的 **设备** 都选「平板 10"」，不转横（布局页 **方向** 选竖，主题制作页不勾 **横屏**），看预览。
  7. 主题制作页 **文件 › 打开** `uat-layouts.theme`，**键盘** 先后选 26 键、18 键，看预览和 **问题**；布局页打开同一个 `.theme`，看列出的键盘。
- **预期**：
  0. 每次 ↶ 都回到改过一个键的那块 26 键；拖进来的打开了，浏览器没有离开页面；重新载入后问的草稿仍是那块 26 键（点 **恢复**）。宽度改成 4 时只列一条「第 1 行：太宽了…」，预览变淡、第 1 行红框，不是空白；点那一条光标到 w 的宽度；压窄后没有问题。点 **文件 › 保存 .layout**：第一次保存后列出安卓、鸿蒙、iPhone、电脑四种装法，正在用的那种展开，照着走能在 App 里找到每一步；再保存一次不再弹出，**文件 › 怎么装进手机…** 还能打开。
  0b. 新建「空白」：加 q、we 两个字母键，空位自己没了，键按加的先后从左往右排。字符键的框下面写着「输入什么就打什么；要跟着中英文变的逗号、句号，用「功能键」里的」；写 `？` 加一个，预览的 **输入法** 换成英文时键上还是 `？`；点 **跟着中英文变** 后换成英文是 `?`，换回拼音是 `？`；点 **只打「?」** 后都是 `?`。新建 26 键：选中一个键点 **复制**，右边多一个，id 不同；「行」里 **复制这一行**，下面多一行；从九键新建的，对第一行点 **复制这一行**，下面多一行、里面没有跨行的那一格，提示「复制了一行，在它下面（跨行的键没有复制）」，**问题** 里没有错误；26 键第一行的 **缩进** 填 0.5，再往这一行加一个字母键，提示「这一行已压窄，可以撤销」，缩进还是 0.5，没有「太宽了」；选两个字母键合并，再点 **拆成单个字母的键**，回到原来的样子，种类又是「字母」；一个新键的长按列表写 `， "Hi there"`，是两项；预览的 **输入法** 依次选五笔、仓颉（键上有字根）、二笔、乱序17、注音，都画得出来；**正在打字** 选「打了几个字母」，按键跟着变。「行」里列出现在不出现的键，点一个，「键」里用中文说什么时候出现。
  0c. 用手机浏览器（或把窗口缩到 390 宽）打开：**新建** 里每块键盘是小图，选中的有「已选」；六个标签在屏幕最下面，按钮手指点得准；点 **收起预览** 编辑区变大，再点展开；点 **更多预览选项** 出来其余下拉框；页面不能左右滑动。有 iPad、鸿蒙 4 的手机时各打开一次 **文件 › 怎么装进手机…**：展开的分别是 iPhone、安卓。
  1. 键上的字超过 16 个时不保存，**问题** 里有这条错误；改回后只有警告，列出「没有字母 a（密码框里也用这块键盘）」和键很窄的那条，点 **仍然保存** 才保存，存下的文件 `min-app` 是 0.6.3。
  2. 重新载入后问要不要 **恢复** 草稿，恢复后是改过的样子。
  3. 预览改按薄荷画，顶栏 **主题** 多一项「薄荷（动效）（打开的 .theme）」；主题包里带了自己的键盘布局的，同时列出那几块，可以从它开始（`layout-maker.test.mjs` 查）。
  4. `uat-names.layout` 打开后键盘一栏是「UAT 键名（uat-names.layout）」，预览画在这块 18 键分组键盘上；id 是 `qwerty` 的那份打不开，提示「id「qwerty」和 App 自带的键盘重名，App 不会导入它：换一个 id」。
  5. 布局页打开后提示「已打开 uat-old-group.layout；1 个分组键显示的字改成了大写字母（旧版页面写的 {group:…} 超过两个字母，App 读不了）」，那个键写着 `HJK`，**问题** 里没有错误，再保存的文件 App 能导入；主题制作页打开后预览画在这块键盘上，提示「1 个分组键显示的字是旧版布局制作页写的 {group:…}（超过两个字母，App 读不了），这里按大写字母画；在布局制作页打开再保存一次，App 才能导入」，不报某一行读不出。打开后留下的草稿已经改成大写字母，重新载入恢复时不再提示；只有 L8 之前的布局页留下、还写着 `{group:…}` 的草稿，恢复时提示「草稿已恢复；1 个分组键显示的字改成了大写字母（旧版页面写的 {group:…} 超过两个字母，App 读不了）」（设备上做不出这样的草稿，不看）。
  6. 平板竖拿也按横屏排：布局页写「800 dp 宽，按横屏排」；主题制作页的预览是横屏的键盘高度，主题里横屏的样式（`@landscape`、尺寸的第二个值）也按横屏用，和 App 在平板上一样。
  7. 26 键、18 键都按包里的那块画，**问题** 里没有把另一块当片段读不出的行；布局页列出这两块可以从它开始，读不出的 `k14` 写着原因，原因是中文（如「读不出来」），没有英文。
- **JVM**：web/theme-maker 的 `layout-maker.test.mjs`（`保存: errors keep it from being saved; …`、`a theme pack's boards are offered made layouts of the user's, …`、`the draft is the theme maker's, in the layout maker's own database`）、`layout-smoke.mjs`（保存、草稿找回、打开 .theme）、`maker.test.mjs`（`a .layout opened for the preview: …`，含 `qwerty` 等 App 自带 id 被拒；`the environment is the engine's: …`（平板竖拿按横屏）；`a pack's two boards the app still reads are each drawn as the pack's, its fragment where they include it`）、`layout-maker.test.mjs` 的 `group letters set: …`（旧版 `{group:hjk}` 打开、恢复时改写）和 `LM.refusal` 那几行（原因写成中文）、`layout-smoke.mjs`（平板竖拿「800 dp 宽，按横屏排」）、`panels-smoke.mjs`（预览上方的 打开 .layout…）；页面上的样子在电脑浏览器上手工看。

### ST-200 [P1] 百度皮肤：字号、粗细、角标颜色、按下时图标变色
- **前提**：B0-设置；脚本现做的百度皮肤 `uat-skin2.bds`（不放第三方皮肤）：字母字号是默认的 1.2 倍，粗体；角标是绿色；功能键的图标是白色的单色图，按下时变成黄色。
- **操作**：导入它并选用。在测试页看 26 键，按住退格。
- **预期**：
  - 字母比默认主题的大，而且是粗体；
  - 键角的小字是绿色；
  - 按住时，退格图标从白色变成黄色；
  - 确认框的「以下没有转过来」里没有「单个按键的字号」那一条。
- **JVM**：`SkinImportUatTest.baiduTextSizeWeightMarkAndPressedIconColorComeOver`（转出的 `theme.xml`：字母 `scale` 约 120%、`weight="700"`，角标绿色，功能键按下的 `icon-color` 是黄色，说明里没有字号）；设备上不跑。

### ST-201 [P1] 位图图标和按下换图标
- **前提**：B0-设置，**跟随系统深色模式** 关掉；脚本现做的 `uat-skin-icons.bds`：退格、Shift（三态各一张）、回车都是彩色的位图，按下时退格、Shift 各换成另一张图（Shift 的按下图只写在没上档的 Shift 上，皮肤里的写法就是这样）。
- **操作**：
  - 导入、选用；
  - 按住退格（导入后的**第一次**按下）；
  - Shift 点一下、再点两下，锁定时按住 Shift 看图标再松开；
  - 在多行的框（回车是换行）和搜索框里看回车；
  - 长按这个主题 → **信息**。
- **预期**：
  - 各个图标都是皮肤里的彩色图，不是 App 自带的线条图标；
  - 第一次按住退格就换成按下的那张图，不先闪自带的；
  - Shift 一次、锁定各是各的图；锁定时按住 Shift 仍是锁定那张，不闪出没上档时的按下图（按下图只在没上档时用；单次时按住也一样，只在 JVM 上断言：设备上按住超过长按时间就锁定了）；
  - 换行的回车是皮肤的那张；搜索框里是 App 自带的搜索图标（百度皮肤「搜索」那张这一版不转，主题只有 `enter` 这一张，别的动作照旧画自带的）；
  - 信息里主题格式那一行写需要 0.6.3。
- **JVM**：`SkinImportUatTest.rasterIconsAndThePressedIconAreTheSkins`（五个图标各是皮肤那张图的颜色、退格按下用 `content` 换成 `backspace-pressed`、`min-app="0.6.3"`）、Rust `shifts_pressed_picture_is_only_the_unshifted_ones`（Shift 有按下图时另写 `:shifted:pressed`、`:locked:pressed` 用单次、锁定的图）；设备上留作冒烟（`14-settings.py` 截图量退格、Shift、回车上皮肤图标的颜色，第一次按住退格量按下那张的颜色，锁定时按住 Shift 量锁定那张的颜色，信息里有 0.6.3）。

### ST-202 [P2] 工具栏、候选栏的位图图标
- **前提**：脚本现做的 `uat-skin-toolbar.bdi`：带 3 张能对上的工具栏图（表情、剪贴板、设置）和 1 张对不上的（「搜索」），每张都有 `Select` 版。
- **操作**：导入，看确认框；选用，展开工具栏，按住表情按钮。
- **预期**：
  - 确认框写「部分工具栏和候选栏的图标（1 个没对上）」；
  - 工具栏上表情、剪贴板、设置三个按钮是皮肤的图，其余是自带的；
  - 按住时还是常态那张图（按下的图这一版不转）。
- **JVM**：`SkinImportUatTest.toolbarIconsThatMatchComeOverAndTheRestAreCounted`；设备上不跑。

### ST-203 [P1] 加密的搜狗手机皮肤
- **前提**：B0-设置；`node web/theme-maker/tools/make-skin-fixtures.mjs <目录>` 做出的 `warm.ssf`（用公开密钥加密的容器）和 `warm-plain.ssf`（同一个皮肤的明文版），放进「下载」时改名 `uat-sogou-enc.ssf`、`uat-sogou.ssf`。
- **操作**：先后选这两个，看确认框；导入明文的那个并选用。
- **预期**：
  - 两次的确认框内容一样，导入后的样子一样；
  - 不出现「加密」两个字。
- **JVM**：`SkinImportUatTest.anEncryptedSogouSkinImportsLikeItsPlainCopy`（测试里用 `javax.crypto` 真加密；两个包转出的文件逐字节一样、确认框一样；截短的容器提示「这个搜狗皮肤读不出来……」）；设备上留作冒烟（`14-settings.py`，要 node）。

### ST-204 [P2] 搜狗皮肤带的字体
- **前提**：脚本现做的 `uat-sogou-font.ssf`：`TYPEFACE` 指向皮肤里的一个小字体（`web/theme-maker/test/testdata/tiny.ttf`）。另一份没有现成文件，只在 JVM 上现做（`every_case_converts_as_held` 里的皮肤）：字母键样式写 `TYPEFACE=gone.ttf`，皮肤里没有这个文件，只带符号键样式用的 `res_typeface/symbols.ttf`。
- **操作**：导入、选用，看 26 键；长按这个主题 → **导出**。再导入第二份，看确认框的「以下没有转过来」，选用，看 26 键，导出。
- **预期**：字母用这个字体画；导出的包里有这个字体。第二份（只在 JVM 上断言）：确认框的「以下没有转过来」列出字体（只有字体名、没有字体文件那一条）；字母用 App 的字体画，不拿皮肤里的 `symbols.ttf` 顶替；导出的包里没有 `<font>`、没有字体文件。
- **JVM**：`SkinImportUatTest.aSogouSkinsFontDrawsTheLettersAndIsExported`（`theme.xml` 有 `<font>`、按键用它，导出的包里有字体文件）、Rust `every_case_converts_as_held`（字母键指向 `gone.ttf`、皮肤里只有 `symbols.ttf`：没有 `<font>`，记下字体那条说明）；设备上不跑。

### ST-205 [P1] 皮肤的键位：默认不勾
- **前提**：脚本现做的 `uat-skin-layout.bds`：26 键之外还有一块九键（九键没画 0，0 的位置是表情键）。
- **操作**：导入，看确认框，**不改勾选**直接点 **导入**；再到 **外观 → 布局** 看。
- **预期**：
  - 确认框写「这个皮肤带 2 块键位：……」，**一起导入** 没有勾上；
  - 导入后布局列表里没有这两块，键盘还是 App 自带的键位；
  - 长按这个主题 → **信息**，最低版本没有因为键位变成 0.6.3。
- **JVM**：`SkinImportUatTest.skinLayoutsAreOfferedUncheckedAndLeftOut`（确认框列出两块、主题目录里没有 `layouts/`、`min-app="0.6.0"`）、`ThemeImportLayoutsTest.aSkinsKeyboardsAreOfferedUntickedAndLeftOut`（勾选框的初值）；设备上不跑。
- **iOS**：确认框里没有 **一起导入**，键位不带过来，「以下没有转过来」里写「按键的位置和大小」：`youmo-engine-ios` 的 `themes::layout_tests::a_skins_keys_are_said_to_be_left_out`。

### ST-206 [P1] 皮肤的键位：勾上以后
- **操作**：再导入一次 `uat-skin-layout.bds`，这次勾上 **一起导入**；到 **外观 → 布局**，给拼音选「uat 布局皮肤 · 26 键」。再切到英文、在网址框里看一次。
- **预期**：
  - 列表里出现「uat 布局皮肤 · 26 键」和「uat 布局皮肤 · 九键」；
  - 选上 26 键后，键的位置和宽度照皮肤，键缝不变；网址框里底行的键排得下，没有挤出屏幕；
  - 长按 Q、看键角，和自带的一样（跟着 App 走）；
  - 主题的最低版本是 0.6.3；
  - 皮肤的九键没画 0，九键照样列出，确认框「以下没有转过来」里有一行「九键里皮肤没画、布局里也没放——没有数字键 0」，不再另列「缺键」那行。
- **JVM**：`SkinImportUatTest.checkedSkinLayoutsAreListedAndKeepTheAppsKeys`（包里有 `layouts/qwerty.xml`、`min-app="0.6.3"`、布局里不写皮肤的长按和角标、经 `ThemeLayoutsToList` 后 `CustomLayouts.list` 按确认框的名字列出两块）、`ThemeSkinImportTest.aSkinsBoardsLackingKeysAreListedAsTheUsersOwnAndTold`（缺 0 的九键、缺 ⇧ 的 26 键照样列出，说明里各一行，最低版本 0.6.3）；各状态下每行的宽度由 `skin_corpus.rs` 查；设备上不跑（排在真机上的样子要用真实输入法做的皮肤，仓库里不放）。

### ST-207 [P1] 百度 `.bda`
- **前提**：脚本现做的 `uat-skin.bda`：紫色背景，青色键面，键面是九宫格图，带一个 GIF 资源。
- **操作**：导入、选用。
- **预期**：
  - 颜色、键面都对，键面的圆角没有被拉变形；
  - 确认框里没有「暂不支持」，列出「帧动画、GIF、Lottie 和视频」。
- **JVM**：`SkinImportUatTest.aBdaSkinImportsWithItsNineSliceFaces`（背景是紫色；键面图四周透明的边裁掉、按内框九宫格拉伸，中间是青色；说明里有帧动画）；设备上不跑。

### ST-208 [P2] 同文：用 include、patch 写的主题
- **前提**：脚本现做的 `uat-trime-include.zip`，里面有 `base.yaml` 和 `uat.trime.yaml`。后者只有 `__include: base:/` 和一个 `__patch`（把按键颜色改成红色），还引用了一个 `trime:/` 的东西。另一份像从 GitHub 下载的整个同文主题仓库：同样的 `base.yaml`、`uat.trime.yaml`，加上 `jsonnet/x.jsonnet` 和一个比 `uat.trime.yaml` 大、没有 `preset_color_schemes` 的 `big.trime.yaml`；这份没有现成文件，JVM 上分两半现做（带 `jsonnet/` 的同文主题在 `every_case_converts_as_held`，更大的没有配色的 `big.trime.yaml` 在 `every_case_converts_as_held`）。
- **操作**：导入第一份；再导入第二份。
- **预期**：
  - 能导入，按键是红色；
  - 说明里有「引用了同文自带或包里没有的配置（1 处）」；
  - 第二份（只在 JVM 上断言）也能导入，按键是红色：有 `jsonnet/` 但有同文的 `*.trime.yaml`，按同文主题读，不提示「仓输入法的皮肤暂不支持导入」；更大的没有配色的 `big.trime.yaml` 不占后面那份的读取上限，不提示主题坏了。
- **JVM**：`SkinImportUatTest.aTrimeThemeOfIncludesAndPatchesImports`、Rust `every_case_converts_as_held`（带 `jsonnet/` 的同文主题照样转，没有同文文件的才是仓输入法）、`every_case_converts_as_held`（每个候选主题文件各有自己的读取上限：前面更大的、没有配色的不让后面能用的判成坏的）；设备上不跑。

### ST-209 [P2] 深色版背景图
- **前提**：B0-设置；脚本现做的 `uat-skin-dark.bds`：`light/` 的背景是蓝色，`dark/` 的背景是黑色。
- **操作**：打开 **跟随系统深色模式**；导入、选用；把系统切到深色，再切回浅色。长按这个主题 → **导出**。
- **预期**：深色时背景是黑色，浅色时是蓝色，切换时不闪出别的图；导出的包里两张背景图都在。
- **JVM**：`SkinImportUatTest.theDarkPictureIsDrawnInDarkModeAndExported`（`<picture variant="dark">`、深色版的样子用 `board-dark.png`、浅色版用 `board.png`、导出的包里两张都有）；深浅色切换在设备上（`14-settings.py` 量 g、h 之间的背景色）；切换时不闪要人看。

### ST-210 [P2] 画成图片的字母
- **前提**：脚本现做的 `uat-skin-letters.bds`：26 个字母各有正常、按下两张图。
- **操作**：导入、选用；按住 Q；切到手写再切回来；换到九键。
- **预期**：
  - 字母键显示皮肤的图，没有和 App 自己画的字母叠在一起；
  - 按住 Q 时换成按下的那张；
  - 换到九键，是 App 画的字母，颜色是皮肤的。
- **JVM**：`SkinImportUatTest.letterStickersReplaceTheLettersOnTwentySixKeysOnly`（26 个字母各有 `st-<字母>.png`、`st-<字母>-p.png`，贴纸只写在 `qwerty/<字母>` 上，`min-app="0.6.3"`）；贴纸的画法、手写时跟着字一起淡由 `sticker.rs`、`StickerCacheTest` 查；设备上不跑。

### ST-211 [P2] 讯飞 `.it`
- **前提**：脚本照商店的结构现做的 `uat-skin.it`（顶层目录、`theme_info.ini`、`480/`、`720/`）：深蓝背景，白色的字，按下时键面变亮。
- **操作**：导入、选用；按住一个字母。
- **预期**：
  - 颜色、键面都对，按下时变亮；
  - 说明里有「深色版（皮肤只有一套……）」「按键的位置和大小」。
- **JVM**：`SkinImportUatTest.anIflytekSkinImportsWithItsFacesAndColors`（名字取 `theme_info.ini` 的、字是白色、键面和按下的键面是皮肤的颜色、说明两条）；设备上不跑。

### ST-212 [P1] 主题制作网页：导入别的输入法的皮肤
- **前提**：电脑上的浏览器（新版 Chrome）打开主题制作页（同 ST-56）；样本用脚本现做，不放第三方皮肤：`node web/theme-maker/tools/make-skin-fixtures.mjs <目录>`，得到 `sea.bds`（百度，26 键）、`warm.ssf`（搜狗，用公开密钥加密的容器）、`warm-plain.ssf`（同一个皮肤不加密）、`warm-in.zip`（zip 里套着 `warm.ssf`）、`lotus.cskin`；再把 `sea.bds` 截掉后半截改名 `cut.theme`。
- **操作**：
  1. 先在 DevTools › Performance 把 CPU 降速调到 20×（样本小，不降速时转换远不到 2 秒）；页面一打开弹出 **新建主题** 时，点 **打开文件…** 选 `sea.bds`。看完第 1 条预期后把降速关掉。
  2. 看顶上的提示条；勾上 **带上皮肤的键位**，**文件 › 保存 .theme**；撤销一步；再 **文件 › 新建…** 选内置 Nord，然后撤销回来。
  3. 依次把 `warm.ssf`、`warm-plain.ssf`、`warm-in.zip` 拖到页面上。
  4. 打开 `lotus.cskin`、`cut.theme`。
  5. 点提示条的 **知道了**。
  6. 把第 2 步存下的 `.theme` 导入手机（**外观 → 主题 → 新增主题 → 导入主题文件**），和在手机上直接导入 `sea.bds`（勾上键位）比较。
- **预期**：
  1. 转换时 **新建主题** 关掉，页面不能点；超过 2 秒显示「正在转换……」（盖在最上面）。转好后提示「已从皮肤转成主题」，预览是皮肤的样子，**问题** 里没有错误。
  2. 提示条写「从别的输入法的皮肤转换而来。以下没有转过来：」和几条说明（文字和手机上导入时一样），还写「这个皮肤带 1 块键位：26 键……」，**带上皮肤的键位** 默认没勾。勾上后存下的包里有 `layouts/qwerty.xml`，`theme.xml` 里有 `min-app="0.6.3"`；撤销后勾选框跟着取消；换成 Nord 后提示条不见了（勾选框不会把皮肤的键位加进 Nord），撤销回皮肤那份后提示条又出现。
  3. 三个搜狗样本转出来一样，图片都在，提示里没有「部分图片读不出来」那条。
  4. `lotus.cskin` 提示「打不开这个文件：仓、元书输入法的皮肤 暂不支持导入」；`cut.theme` 提示的是主题文件自己的错（「文件不完整，可能没下载完：重新下载再打开」），不提皮肤。
  5. 提示条收起，之后编辑也不再出现；再打开一个皮肤时重新出现。
  6. 手机上导入后和直接导入皮肤的一样（键位放进 **外观 → 布局**）。
- 旧浏览器（没有 `DecompressionStream`、`OffscreenCanvas` 或 WebCrypto）打开皮肤时提示「这个浏览器不能导入皮肤，请用新版 Chrome、Edge、Firefox 或 Safari」：`skin-import.test.mjs` 查，不在浏览器上做。
- **JVM**：web/theme-maker 的 `skin-import.test.mjs`（每个样本能转能打开、加密版和明文版一样、键位默认不勾、勾上带 `layouts/qwerty.xml` 和 0.6.3、报错文字和 App 一样、坏的 `.theme` 不当皮肤、旧浏览器的提示）、`maker.test.mjs`（打开和保存补 `min-app`、位图图标和贴纸的包存得下）、`panels-smoke.mjs`（headless Chrome 走拖放：新建里打开时对话框关掉、提示条、勾选框、保存的包、撤销、换成内置主题后提示条不见、加密的搜狗皮肤、`.cskin`、坏的 `.theme`）；第 1 步的「正在转换……」和第 6 步导入手机在电脑浏览器加设备上手工跑。

### ST-213 [P1] 皮肤转出的主题：普通的照旧写 0.6.0，用了新东西的写 0.6.3，旧版 App 拒收后者
- **前提**：一台模拟器，先卸掉幽默输入法，再 `adb install` v0.6.2 release 的 arm64 APK（GitHub Releases 的 v0.6.2）并导入文字包；ST-212 的样本 `sea.bds`（键位不勾时只用 0.6.0 就有的写法）和 `warm.ssf`（有深色版背景图，要 0.6.3）。在主题制作网页上分别打开这两个，键位不勾，**文件 › 保存 .theme**，再 `adb push` 到模拟器的 `/sdcard/Download/`。
- **操作**：在 0.6.2 上从 **外观 → 主题 → 新增主题 → 导入主题文件** 导入这两个 `.theme`。
- **预期**：
  - 网页存下的 `sea` 包 `min-app="0.6.0"`，`warm` 包 `min-app="0.6.3"`（勾上 `sea` 的键位时也是 0.6.3，见 ST-212）。
  - 0.6.2 上 `sea` 的能导入，样子和 0.6.3 一样；`warm` 的被拒，提示需要更新的版本；主题列表不变。
- **JVM**：web/theme-maker 的 `skin-import.test.mjs`（`sea.bds` 转出 0.6.0、`warm.ssf` 转出 0.6.3、勾上键位 0.6.3）；App 一侧 `SkinImportUatTest.plainConversionsKeepMinApp060AndNewOnesWrite063`（普通转换照旧写 `min-app="0.6.0"`，用了位图图标的写 `0.6.3`；导出后在版本名 0.6.2 下前者收下、后者拒收并提到 0.6.3）；装 0.6.2 的那一半只能在设备上（安装、降级）手工跑。

### ST-214 [P2] 暂不支持的格式给出明确提示
- **前提**：脚本现做 4 个文件：一个手心形状的 zip（`skin.json` 加 `light/res/skin.proto`）、一个 Gboard 形状的 zip（`metadata.json` 加 `style_sheet_md2.css`）、一个 `x.cskin`、一个只有 `AndroidManifest.xml` 和 `resources.arsc` 的 `x.apk`。另两个没有现成文件，只在 JVM 上现做（`every_case_converts_as_held` 里的）：一个顶层是两对同名的 `Ink.zip`、`Ink` 和 `Moss.zip`、`Moss`（Gboard 主题合集的样子）的 zip；一个百度皮肤 `.bds`，顶层多了一对同名的 `x` 和 `x.zip`（别的格式的皮肤里带着的）。
- **操作**：逐个导入。
- **预期**：前四个分别提示「手心输入法的皮肤暂不支持导入」「Gboard 的主题暂不支持导入」「仓、元书输入法的皮肤暂不支持导入」（`.hskin` 也是）「安装包（APK）里的主题暂不支持导入」；没有一个提示「只能导入主题文件和……」；主题列表不变。两对同名 zip 的那个提示「Gboard 的主题暂不支持导入」、带 `x`、`x.zip` 的百度皮肤照常导入（这两个只在 JVM 上断言）。带 `jsonnet/` 的同文主题仓库按同文导入，见 ST-208。
- **JVM**：`SkinImportUatTest.unsupportedSkinsSayWhichAndAreNotImported`、Rust `every_case_converts_as_held`（顶层成对的 `<名字>.zip` 和同名文件是 Gboard 主题合集，别的格式的皮肤里带着的不算；带 `jsonnet/` 又有同文 `*.trime.yaml` 的是同文）；设备上不跑。

### ST-215 [P2] 网页做宠物
- **前提**：B0-设置；脚本现画两组帧图（idle 紫、typing 红，见 [MN-28](19-motion-notices.md)）。
- **操作**：主题制作网页打开内置主题，在「宠物」面板加 idle 和 typing 两组帧，点 typing 的「播放」；导出，导入手机并选用，在「普通文本」框按一个字母；看主题信息里的最低版本。再在面板里给 delete 选一张 1024×384、每帧 128 px 的方格图（8 列 3 行），看帧数和每行几帧；把帧数改成 5；把 **位置** 先设成键盘角上、调 **对齐** 和 **偏移**，再改成候选栏右边，看面板，看源码里的 `<pet>`；给 delete 换一张 384×64 的一行方格图。
- **预期**：面板的预览里 typing 播一遍回到 idle；导出的包 `min-app="0.6.3"`；手机上有宠物，按字母时它变成 typing。方格图选上后写「24 帧」、每行 8 帧；帧数改成 5 后每行几帧跟着变成 5；改成候选栏右边后对齐和偏移那几行不见了，`<pet>` 上没有 `align`、`offset-x`、`offset-y`；换成一行方格图后重新数成 6 帧、每行 6 帧。这一段脚本不跑：node 上断言（下面的测试），浏览器里手工看一遍。
- **JVM**：web/theme-maker 的 `pet.test.mjs`（面板写出的 `<pet>` 引擎读得出、超限的帧图存盘时报错、导出 `min-app` 是 0.6.3、新状态的一列或网格帧图也能加、换图时重猜帧数、调低帧数时列数跟着降、切到候选栏右边时去掉 align/offset、预览照 PetMachine 的规则播（`showing`）且连点两次「播放」只播一条）；导入手机那一半在设备上（`14-settings.py` 用 node 跑网页的面板代码做出这个包）；预览的播放在浏览器里人工看一眼。

### ST-247 [P2] 网页做宠物：站在键盘上面
- **前提**：B0-设置；同 ST-215 的两组帧图。
- **操作**：主题制作网页打开内置主题，在「宠物」面板加 idle 帧，**位置** 先选键盘左下角、把偏移调成往上；再改成 **站在键盘上面**，看面板，看源码里的 `<pet>`；把「往下沉」拉到最大，给「被点了」「被拖着」各选一张帧图；导出，导入手机并选用，看主题信息里的最低版本和键盘。
- **预期**：选站在键盘上面后，位置下面只剩「哪一边」「往里挪」「往下沉」三行（往下沉 0–32 dp），动作里多了「被拖着」（「被点了」哪个位置都有）；`<pet place="above">` 上没有底部的对齐、没有往上的偏移（左下角成了 `align="top-start"`，默认的右下角不写）；导出的包 `min-app="0.7.0"`；手机上宠物站在键盘上面（同 MN-34）。
- **JVM**：web/theme-maker 的 `pet.test.mjs`（站在键盘上面：存成 min-app 0.7.0、去掉底部对齐和往上的偏移、往下沉 32 dp 和被点了、被拖着的帧图读得出）；面板上的三行在浏览器里手工看，手机上那一半看 MN-34。

### ST-216 [P2] 带动画的 PNG（APNG）图标照样导入，只画第一帧
<!-- dev/review/063-pending-decisions.md P19 -->
- **前提**：B0-设置，**跟随系统深色模式** 关掉；脚本现做的 `uat-apng.theme`：内置 Nord 的主题（同 MN-28 用的那份），加 `<meta min-app="0.6.3"/>` 和 `<icon name="backspace" src="icon-backspace.png"/>`，`icon-backspace.png` 是两帧的 APNG（第一帧红、第二帧蓝，每帧 0.5 秒，循环）。
- **操作**：导入、选用，在「普通文本」框看退格键，隔 1 秒再看一次。
- **预期**：导入时不报错、不提示图片格式不对；退格键上是红色的方块（第一帧），两次都是红的，不变蓝（不播动画；见 docs/theme-format.md 的 `<icon>` 一节）。
- **JVM**：Rust `a_png_with_an_ac_tl_chunk_still_reads_drawn_by_its_first_frame`（带 acTL 的 PNG 照样读出大小、不算动画、不报问题）；设备上跑（`14-settings.py` 用 Pillow 现做 APNG，截图量退格键上的颜色）。

### ST-217 [P2] [共用] 键面占满了包的皮肤照样导入，放不下的图标、字母图片用 App 自带的
- **前提**：没有现成文件，只在 JVM 上现做（Rust `every_icon_and_sticker_fits_the_pack_with_or_without_key_faces`）：26 键里 24 个字母键各有常态、按下两张 512×512 的键面图（共 48 张，按导入上限算约 50 MB），另带 App 认得的每一个按键和工具栏图标（常态、按下各一张）和 26 个画成图片的字母。
- **操作**：导入，看确认框；选用，看 26 键和工具栏。
- **预期**：能导入，不提示主题太大；48 张键面都在，字母键画皮肤的键面；包里放不下的图标和字母图片不写进主题，确认框「以下没有转过来」里列出放不下的那几类（「部分按键图标（读不出或太大，用了本输入法自带的）」「部分工具栏和候选栏的图标」「部分画成图片的字母（只取了颜色）」中拿掉了哪类就列哪类，至少一类），这些键和工具栏画 App 自带的图标，字母照常写字（这一句 JVM 不断言：放不下的图标没有写进主题，画的时候就用自带的，和别的缺图标的主题一样）；整个主题包在导入上限里（300 个文件、64 MB）。键面、字体、声音先算进包里，剩下的地方依次放深色背景图、常态图标、按下的图标、字母图片，放不下的从后面拿掉。
- **JVM**：Rust `every_icon_and_sticker_fits_the_pack_with_or_without_key_faces`（先有 48 张最大的键面：键面全在，文件数和字节都在包的上限里，放不下的记进说明，不拒绝导入；没有键面时图标和字母图片都放得下）、`what_the_pack_has_no_room_for_is_left_out_in_its_order_and_told_of`（按深色背景图、常态图标、按下的图标、字母图片的顺序放，放不下的各记一条说明）；设备上不跑（脚本不做这么大的皮肤）。

### ST-196 [P2] 开发者「清空剪贴板数据库」连收藏一起清
- **前提**：B0-设置，复制「公园」并收藏。
- **操作**：**开发者 → 清空剪贴板数据库**，看确认框，点确定；打开剪贴板面板看两页。
- **预期**：确认框写「剪贴板数据库将会被完全清空，包括收藏。继续吗？」；确认后最近和收藏都空了。
- **JVM**：`DeveloperUatTest.clearingTheClipboardDatabaseTakesTheFavouritesToo`；设备上不跑。
- **鸿蒙、iPhone**：在 **设置 → 剪贴板与表情 → 剪贴板** 点 **全部清空**，确认框写「删除剪贴板的全部内容，收藏和分类也在内？删了不能恢复。」；手工。

### ST-218 [P1] 「滑动列」卡片：九键列加 `#`、排到第 2 位、标「不转中文标点」，再恢复默认
- **前提**：B0-设置，拼音九键，开着中文标点。
- **操作**：**按键字符和快捷键**，看卡片的顺序，点 **滑动列**；点「九键」那一行，勾输入框旁的 **不转中文标点**，加 `#`，长按 `#` 拖到第 2 位，确定；在测试 App 里九键没打字时滑左列点 `#`。回来点「九键」那一行，点 **恢复默认**。再点「数字键盘」那一行，看有没有 **不转中文标点**、**使用变量** 和 **设为首选**，把项删光；最后打开 14 键的 QW，长按一项。
- **预期**：**滑动列** 卡片在 **功能键** 前面，大卡片一类一行（九键、九键英文、数字键盘、网址、邮箱，0.7.1 起没有电话、日期时间），每行写名字和前六项；改过九键后那一行描边，卡片右上角写 1（读屏念「改过 1 类」）；键盘上 `#` 在第 2 位，键帽下边写「原样」，中文标点下打出 `#`。恢复默认后描边和角上的数没了，键盘上是 `, . ? ! … 、 : ~ @`。数字键盘那一类有 **使用变量**，没有 **不转中文标点** 和 **设为首选**；删光时 **确定** 是灰的，写「至少留一项」。长按列表（QW）里的项只点不拖。⋮ 的 **全部恢复默认** 连滑动列一起恢复，提示上的 **撤销** 连滑动列一起撤回；多选时滑动列卡片没有勾选条；↶ 不撤滑动列。
- **JVM**：`PopupOverridesFragmentTest$ScrollLists.theScrollListsAreACardBeforeTheFunctionKeysARowEach`、`.onlyTheNineKeysListsOfferNotConvertingAndNoneLeftCannotBeKept`、`.aLongPressEditorsItemsAreNotHeld`、`.aListIsPutBackAloneOrWithEverythingByResetAll`、`.undoAfterResetAllBringsTheScrollListsBackToo`；拖动本身（`View.startDragAndDrop`）Robolectric 发不出，排序规则见 engine-binding `RustListEditorTest.aDraggedItemGoesWhereItIsDropped`；键盘上打出的样子在设备上看。

### ST-219 [P1] 数字键盘列加命令「复制」和文字 `copy`
- **前提**：B0-设置，测试 App 的普通文字框里有一段选中的字。
- **操作**：**按键字符和快捷键 → 滑动列**，点「数字键盘」那一行，点 **加命令…** 选 **复制**，再在输入框里加 `copy`，确定；在测试 App 里点 123，滑左列点复制的图标；换到密码框，点 123 再点它；回到普通框点 `copy`。
- **预期**：编辑框和大卡片里命令画的是复制的图标（读屏念「复制」），文字 `copy` 是另一项，两项都在；键盘上点图标复制了选中的字，在密码框里不执行；点 `copy` 打出 `copy`。
- **JVM**：`PopupOverridesFragmentTest$ScrollLists.aListsItemsAreAddedDeletedAndACommandAdded`（加命令、加文字、删一项、存下、卡片写改过 1 类、↶ 不可用）；键盘上点了执行、密码框里不执行在设备上看。

### ST-220 [P1] 改网址那一类，只在网址框里生效；电话框用数字键盘那一类
<!-- dev/design/063-number-pad-t9；0.7.1 起没有电话那一类（071-plan M4） -->
- **前提**：B0-设置。
- **操作**：**滑动列** 里把「网址」那一类改成只有 `/` `.io`，「数字键盘」那一类加 `;`；在测试 App 的网址框里点 123（网址框里九键或数字键盘的列）看列，点 **返回** 回到字母（不点的话，键盘没收起时换到普通框还是数字键盘）；在普通文字框里点 123 看列；在电话框里看列。
- **预期**：网址框里的列是 `/ .io`；普通框的数字键盘列是 `+ - * / % , : ( ) # ;`；电话框里的列和普通框的一样（最后是 `;`）。
- **JVM**：`ScrollColumnMenuTest.aPhoneFieldsColumnOnTheNineKeysIsTheNineKeysOwn`（电话框里返回到九键，左列是九键自己那一类，和普通框一样）；设置这边见 ST-218、ST-219；改过的类别在设备上跑。

### ST-221 [P1] 布局里的横向滑动列
- **前提**：B0-设置，`uat/fixtures/layouts/uat-qwerty-scroll.layout`（26 键底排上面一条横的 `scroll list="nine"`，`show="6"`）。
- **操作**：**外观 → 布局** 导入它，看确认框；选用；左右滑那一条，点一项；在网址框、电话框里看（电话框里点 返回 到 26 键）；空格上滑动。
- **预期**：确认框照常，预览里那一条的标点都在它的底色里（不列 `min-app`；文件写 0.6.3，只有更旧的版本会拒收），能导入；那一条能左右滑，点了照中英文标点打出；网址框里换成网址那一类，电话框里还是它自己的九键那一类（0.7.1 起没有电话那一类）；空格滑动照常。
- **JVM**：预览里的字号：Rust `number_pads.rs` 的 `a_low_rows_marks_are_no_higher_than_its_face`；别的没有（布局和键盘在 A、B）；集成分支上在模拟器上跑。

### ST-264 [P1] 从 0.7.0 升级或恢复 0.7.0 的备份：电话、日期时间两类去掉，别的改动还在
- **前提**：装 0.7.0 的正式包；**滑动列** 里给「电话」加 `;`、给「数字键盘」加 **复制**；**备份全部**。
- **操作**：覆盖安装这一版，打开 **按键 → 按键字符和快捷键 → 滑动列** 看卡片，在测试页的电话框里看左边一列；再把数字键盘那一类恢复默认，从刚才的备份恢复，再看一遍。
- **预期**：升级后卡片列五类（九键、九键英文、数字键盘、网址、邮箱），没有电话、日期时间，写改过 1 类，数字键盘那一类还有 **复制**；电话框的左边一列是数字键盘那一类（有 **复制**，没有 `;`）；没有报错提示。从 0.7.0 的备份恢复后一样，恢复成功。
- **JVM**：ime-core `ScrollListStoreTest.theListsMergedAwayAreDropped`（读到电话、日期时间两行时去掉，别的照读）；0.7.0 写的设置和备份在设备上手动，发版时跑。

### ST-222 [P2] 备份、恢复后改过的滑动列还在
- **前提**：B0-设置，**滑动列** 里改过「数字键盘」那一类（加了 **复制**）；**备份全部**。
- **操作**：把数字键盘那一类恢复默认，再从这份备份恢复；看 **滑动列** 和键盘。
- **预期**：恢复后数字键盘那一类又有 **复制**，卡片写改过 1 类。
- **JVM**：`BackupUatTest.aBackupBringsTheScrollListsChanged`（`scroll_lists` 跟着设置进备份、恢复回来）；设备上不跑。

### ST-223 [P2] 搜「网址」：打开滑动列，网址那一行闪一下
- **前提**：B0-设置。
- **操作**：点 🔍，输入「网址」，点「滑动列 · 网址」（下面写「虚拟键盘 › 按键字符和快捷键」）那条；返回，再搜「滑动列」，点「滑动列」那条。
- **预期**：第一条打开按键字符和快捷键，选中的是 **滑动列** 卡片，下面「网址」那一行闪一下（按下的样子，半秒多就恢复），不打开它的编辑框；第二条打开同一页，滑动列卡片闪一下。什么都没改。
- **JVM**：没有（`SettingsPagesTest.everyTappableTextOnAHandPageIsSearched` 只查页上有字的都搜得到，不查点了打开哪一行）；设备上跑，同 ST-165。

### ST-224 [P1] 键盘布局网页：滑动列页加一列，导入 App 后画出来
- **前提**：同 ST-189（电脑浏览器打开键盘布局页；手机上 B0-设置）。
- **操作**：**新建键盘布局**，**从内置键盘开始** 选 18 键，id 填 `my-k18-scroll`；在预览里点第一行的 `Q`，到 **滑动列** 页点 **加一列**，**类别** 选数字、**方向** 选横、**显示几项** 填 5；看预览；**文件 › 保存 .layout**，用文本编辑器看文件里的 `<meta>`；照 ST-189 导入手机，「现在就用在」点 **拼音**，到测试页看键盘，左右滑那一列、点一项。再新建一块，从 26 键开始，点第一行的 `Q`，看 **滑动列** 页。
- **预期**：18 键 `Q` 的左边多了一列，横着露出 5 项数字那一类（`+ - * / %`），能左右滑；保存的文件写 `min-app="0.6.3"`；App 收下它，拼音打字时那一列在 `Q` 左边、横着露出 5 项，点一项打出它。26 键第一行分成两半，**加一列** 是灰的，并写着放不了的原因。
- **JVM**：web/theme-maker 的 `layout-maker.test.mjs`（`滑动列: added where it can go, its options written, saved with min-app 0.6.3; 加一列 off where the app has none`）；App 一侧 `CustomKeyboardTest.aLetterLayoutsHorizontalColumnShowsTheFieldsListAndTypesIt`；网页到 App 的整条路在电脑浏览器和设备上手工跑。

### ST-225 [P2] 数字键盘布局的滑动列是别的类别：完整的数字键盘缺 `-` 时提醒
- **前提**：B0-设置，没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-number-nine-column.layout`（App 的数字键盘，`pads="full phone datetime"`（0.7.0 的写法，都算作 `full`），左边的滑动列写 `list="nine"`）。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它，看确认框。
- **预期**：确认框只有一条提醒「数字键盘缺 -：数字框里打不出来（比如金额的负号、小数点）」（九键那一类没有 `-`，`.` 有键）；`pads=` 里的 `phone`、`datetime` 不提醒（App 当作 `full` 读，只有网页编辑器提示一句）；照样能导入。
- **JVM**：engine-binding `LayoutImportTest.theUatsNumberBoardWithANineColumnIsToldItsFullPadLacksTheMinus`；规则见 Rust `a_scroll_column_holds_what_a_pad_lacks`；设备上不跑。

### ST-226 [P1] 升级到 0.6.3：每个输入法的键盘选单只留下正在用的导入布局
- **前提**：装着 0.6.2，**外观 → 布局** 里有一个主题带的「uat-layouts · 主题 18 键」和自己导入的 `uat-qwerty-1.0.layout`；拼音选着主题 18 键，英文选着 uat-qwerty，双拼是 App 的全键盘。
- **操作**：覆盖安装这一版，打开测试页点「普通文本」框；拼音、英文、双拼下各点 **⋯ → 切键盘** 看列表；看 **外观 → 布局** 两张卡片下写的「用在：」。
- **预期**：拼音的列表是 App 自带的加上「uat-layouts · 主题 18 键（自定义）」（打勾）；英文的是自带的加 uat-qwerty（打勾）；双拼只有自带的。主题 18 键的卡片写「用在：拼音」，uat-qwerty 的写「用在：英文」。各输入法正在用的键盘没变。
- **JVM**：engine-binding `OfferedLayoutsTest.anUpgradeKeepsEachInputMethodsCurrentOneAlone`（每个输入法只留正在用的那个，换回自带键盘的不留）、app `AppPrefsTest.theLayoutsOfferedAreEachInputMethodsCurrentOneTillAnyIsStored`（第一次启动写一次、直接启动时只读不写、存过的照旧）；0.6.2 装好再升级的那半发版时在设备上手动跑。

### ST-227 [P1] 主题带的布局导入后不进键盘选单；用在… 勾上才有，取消就没有
- **前提**：B0-设置，没导入过布局；「下载」里有带 `layouts/` 的主题（同 ST-72 的 `uat-layouts.theme`）。
- **操作**：**主题 → 新增主题** 选它，**一起导入** 勾着，点 **导入**；回测试页用拼音点 **⋯ → 切键盘** 看列表；到 **外观 → 布局** 点「uat-layouts · 主题 18 键」→ **用在…**，勾 **拼音**、点 **确定**，再看 ⋯ → 切键盘；再点 **用在…**，取消 **拼音**、勾 **双拼**，点 **确定**，看拼音和双拼的 ⋯ → 切键盘。
- **预期**：导入后拼音的列表只有 App 自带的键盘，布局页的卡片下没有「用在：」。勾上拼音后列表里有「uat-layouts · 主题 18 键（自定义）」并打着勾（拼音换成了它），卡片写「用在：拼音」。第二次 **用在…** 里拼音勾着；取消拼音、勾双拼后，拼音换回 18 键、列表里没有它；双拼的列表里有它并打着勾，卡片写「用在：双拼」。
- **JVM**：app `ThemeImportLayoutsTest.aPacksLayoutsTakenAreOnForNoInputMethod`（导入后不给任何输入法打开，⋯ → 切键盘 里没有；备份留下的同 id 也关掉）、`LayoutListFragmentTest.useForTurnsOnWhatIsTickedAndOffWhatIsNot`（勾上换上、取消换回改自的键盘）、`CustomKeyboardTest.anImportedLayoutIsOfferedOnlyWhereTurnedOn`；设备上手动看一遍（主题导入后的 ⋯ → 切键盘）。

### ST-228 [P1] 重新导入同一个布局：只问还没打开的输入法，「先不用」不动正在用的
- **前提**：B0-设置；导入了 `uat-k18-swapped-1.0.layout`，「现在就用在…」只勾了 **拼音**。
- **操作**：把同一个文件（或改了名字的新版）再导入一次，点 **导入**；问「现在就用在 双拼 上吗？」时点 **先不用**；看拼音、双拼的 ⋯ → 切键盘。
- **预期**：导入后提示「已更新 …，拼音 照常用它」；只问双拼（拼音已经打开），点 **先不用** 后拼音照样用它、列表里有它，双拼的列表里没有它，键盘不变。
- **JVM**：app `LayoutListFragmentTest.importedAgain`；设备上不跑。

### ST-229 [P2] 恢复 0.6.2 的备份：每个输入法只留下备份里正在用的；恢复 0.6.3 的备份带着打开的
- **前提**：B0-设置；一份 0.6.2 做的备份（拼音选着某个导入布局），一份这一版做的备份（某个导入布局用在… 给拼音、英文都打开，拼音正在用）。
- **操作**：从 0.6.2 的备份恢复，看各输入法的 ⋯ → 切键盘；再从这一版的备份恢复，看英文的 ⋯ → 切键盘。
- **预期**：0.6.2 的备份恢复后，拼音列表里只有备份里正在用的那个导入布局，别的输入法没有；这一版的备份恢复后英文的列表里也有它（打开的跟着备份走）。备份里打开着、但文件没能恢复的布局，之后再导入同一个 id 时不算打开。
- **JVM**：`AppPrefsTest.theLayoutsOfferedAreEachInputMethodsCurrentOneTillAnyIsStored`（没存过时恢复后第一次启动按正在用的写）、`LayoutListFragmentTest.aFreshFileUnderAnIdLeftOnIsOnNowhere`；整个设置文件随备份走（`keyboard_layouts_offered` 和别的设置一样）；设备上手动，发版时跑。

### ST-230 [P1] 新应用装着基础语音包，导入增强语音包
- **前提**：B0-设置，导入了文字包和基础语音包（v4）；手机或模拟器 arm64、有 dotprod，内存够。
- **操作**：**资源包 → 导入资源包**，选 `youmo-voice-enhanced-v1.youmopack`；看确认框，点替换。导入完看资源包页、**语音输入** 页的 **语音包**；回测试页点麦克风和长按空格说话。
- **预期**：确认框写明会替换现在的基础语音包；装好后语音包那一行写「语音包（增强）」带版本和大小，**语音输入 → 语音包** 写「当前：增强语音（Fun-ASR-Nano）」；麦克风和长按空格都能说话上屏。**关于 → 第三方库许可证** 列 Fun-ASR-Nano-2512 和 Qwen3-0.6B（Apache-2.0，写明本项目改过），不再列 X-ASR 和 LibriSpeech。
- **JVM**：`VoiceEngineSwitchTest.thePackRowSaysWhichVoiceAndForTheEnhancedOneHowThisPhoneKeepsUp`、`.theLicencesNameTheInstalledPacksModelsAndEitherWithoutOne`；确认框和卡片另有资源包页的测试。

### ST-231 [P1] 增强语音包换回基础语音包
- **前提**：ST-230 之后（装着增强语音包）。
- **操作**：导入基础语音包 `youmo-voice-basic-v4.youmopack`，看确认框，点替换；看资源包页和 **语音输入 → 语音包**，说一句话。
- **预期**：确认框写明会替换现在的增强语音包；装好后是「语音包（基础）」，**语音输入 → 语音包** 写「当前：基础语音（X-ASR）」；说话照常（X-ASR 的出字）。增强包占的空间释放。
- **JVM**：`VoiceEngineSwitchTest.theReadyPacksEngineRunsAndAFormatOnePackIsXasrs`；导入和确认另有资源包页的测试。

### ST-232 [P1] 旧应用（0.6.x）导入增强语音包
- **前提**：装 0.6.3 的正式包，导入了文字包和基础语音包。
- **操作**：导入 `youmo-voice-enhanced-v1.youmopack`。
- **预期**：拒收，提示要更新应用；基础语音包不动，语音照常能用。
- 发版时手工跑（要旧版正式包）。

### ST-233 [P1] 新应用导入 format 1 的基础语音包
- **前提**：B0-设置，没有语音包。
- **操作**：导入 `youmo-voice-basic-v4.youmopack`（format 1，manifest 里没有 engine；0.6.x 发布的 v2、v3 也一样）。
- **预期**：当作基础语音包装上，「语音包（基础）」，**语音输入 → 语音包** 写「当前：基础语音（X-ASR）」，说话照常。
- **JVM**：`VoiceEngineSwitchTest.theReadyPacksEngineRunsAndAFormatOnePackIsXasrs`。

### ST-234 [P2] 同一种语音包导入更旧的版本
- **前提**：装着基础语音包 v4。
- **操作**：导入同一种的较旧版本：基础语音包 v2（增强语音包现在只有 v1，没有更旧的可导）。
- **预期**：照现有的「已装更新版」先问要不要替换（ST-82），返回算保留。
- **JVM**：`RustPackShelfTest`；资源包页的测试。

### ST-235 [P1] 导入增强语音包中途杀掉应用
- **前提**：装着基础语音包。
- **操作**：导入增强语音包，进度走到一半时 `adb shell am force-stop <包名>`；再打开应用，看资源包页，说一句话。
- **预期**：还是原来的基础语音包，语音能用；临时文件不留着占空间，再导入一次照常。
- **JVM**：`RustPackShelfTest`。

### ST-236 [P1] 空间不够时导入增强语音包
- **前提**：装着基础语音包；手机剩余空间不到约 1.4 GB（模拟器可以用一个大文件占满）。
- **操作**：导入增强语音包。
- **预期**：在删任何东西之前拒收，说要多少空间、现在有多少；原来的语音包不动，语音能用。
- **JVM**：`RustPackShelfTest`。

### ST-246 [P1] 用不了增强语音的手机导入增强语音包：拒收，什么都不改
- **前提**：装着基础语音包；一台 `hw.ramSize=4096` 的 arm64 模拟器（内存不到 6 GB）。
- **操作**：**资源包 → 导入资源包**，选 `youmo-voice-enhanced-v1.youmopack`；看提示；看资源包页的语音包那一行，回测试页说一句话。
- **预期**：拷贝之前就拒收，提示「youmo-voice-enhanced-v1.youmopack 是增强语音包：要 6 GB 或更大内存的手机才能用。没有改动任何包。」；语音包那一行还是「语音包（基础）」，版本不变，语音照常。另两种拒收要手工找设备：处理器缺 ARMv8.2 点积和半精度（「这台手机的处理器缺少它要的指令（ARMv8.2 点积和半精度），用不了。」），不是 arm64 的安装包（x86_64 模拟器：「这个安装包载入不了它的运行库（只有 arm64 版带），用不了。」），提示末尾一样是「没有改动任何包。」。
- **JVM**：`DeviceEngineSupportTest.onlyTheEnhancedEngineAsksForTheCpuAndMemory`、`PackImportsTest.theBasicAndEnhancedVoicePacksAreSaidApartWithWhatIsReplaced`（三种拒收的提示）；设备上手工跑（要小内存的 AVD）。

### ST-237 [P1] 上滑、下滑卡片的「显示成文字」：只有选了快捷键时能勾，能撤销
- **前提**：B0-设置，**按键 → 按键字符和快捷键**。
- **操作**：点 c，展开 **下滑**（命令：复制）；看 **显示成文字**；点 **空**，再点回命令，勾上 **显示成文字**，确定；看卡片上的 c；点右上角撤销。
- **预期**：**显示成文字** 在「命令：复制」下面，默认不勾；选「空」时它是灰的，「空」「文字」不挪位置；勾上确定后 c 算改过（描主题色），页面上 c 的下滑画「复制」；撤销后回到图标、c 不算改过。界面是英文时，命令选笔画（Stroke: …）它也是灰的。
- **JVM**：`PopupOverridesFragmentTest$Cards.aCommandsWayCanBeDrawnAsTextOnlyACommands`、`PopupOverridesFragmentTest$Cards.aCommandWithNoNameCannotBeDrawnAsText`；设备上不跑。

### ST-238 [P2] 翻转上下滑、选预设：显示成文字跟着命令走
- **前提**：B0-设置；c 的下滑勾了 **显示成文字**。
- **操作**：**按键字符和快捷键** 下面点 **翻转上下滑**，回测试页看 c；再选 **预设** 里的「上滑长按首选、下滑快捷键」。
- **预期**：翻转后 c 的上滑是复制、仍画「复制」；选预设后所有键的命令都画回图标。
- **JVM**：engine-binding `RustKeyPageTest.theMarkAndTheLabelGoWithTheirCommandWhenFlipped`（单键翻转、全部翻转、取消勾选、预设）；设备上不跑。

### ST-239 [P2] 备份恢复带着「显示成文字」；退回 0.6.3 命令还在、画图标
- **前提**：B0-设置；c 的下滑勾了 **显示成文字**，做一份备份。
- **操作**：重置后从备份恢复，看 c；再装 0.6.3、恢复同一份备份，看 c、下滑 c。
- **预期**：恢复后 c 仍画「复制」；0.6.3 上 c 画复制的图标，下滑照样复制，没有崩溃、没有别的键变样。
- **JVM**：ime-core `SwipeSlotsTest.aCommandDrawnAsTextIsStoredOnALineOfItsOwn`（命令那一行和 0.6.3 写的一样，记号单占一行且不以 .up/.down 结尾，去掉记号行读出的是同一个命令；`key_swipes` 和别的设置一样随备份走）、`SwipeSlotsTest.theMarkOfAnythingButACommandIsDropped`；设备上 0.6.3 那半发版时手动。

### ST-243 [P1] 「显示成文字」下面的「显示为」：提示是短名，勾上才能写，不挪位置
- **前提**：B0-设置，**按键 → 按键字符和快捷键**。
- **操作**：点 c，展开 **下滑**（命令：复制）；看 **显示成文字** 下面那一行；勾上 **显示成文字**，在 **显示为** 里写「拷」，看收起的卡片标题；确定，看页面上的 c；再点 c，取消勾选，确定。
- **预期**：**显示为** 一直在 **显示成文字** 下面，框里灰色提示是「复制」；没勾时整行是灰的、点不进去，勾上后能写；勾上、写字时「空」「文字」不挪位置。卡片标题写「命令：复制（显示为「拷」）」（前后的空格、换行不显示；窄屏上放不下时后面截成「…」）；点 **换** 改成别的命令时字留着、提示跟着变。确定后页面上 c 的下滑画「拷」。取消勾选确定后 c 回到图标、不算改过，再勾上时框是空的。换成英文界面、命令选笔画时这一行也是灰的，在中文界面写过的别名留着、确定也不丢，键上画笔画的图标。读屏摸到框时念「显示为」。
- **JVM**：`PopupOverridesFragmentTest$Cards.aCommandDrawnAsTextTakesTheUsersOwnLabel`（换命令、去勾再勾也在这里）、`$Cards.aLabelOnACommandThisLanguageDoesNotNameIsGreyedAndKept`；设备上 `uat.py run ST-243` 截卡片、页面，去勾确定、再勾看框空，英文界面那半只在 JVM 上。

### ST-244 [P2] 别名存在单独一行：旧数据照读，旧版本照样能用
- **前提**：B0-设置；c 的下滑勾了 **显示成文字**、**显示为** 写「拷」；m 的下滑是文字「我的邮箱是 s@x.y」、**显示为** 写「邮箱」；做一份备份。
- **操作**：重置后从备份恢复，看 c、m；单键翻转 c、m，**翻转上下滑**；再装只认「显示成文字」的 0.7.0 测试包 2 和 0.6.3，分别恢复同一份备份看 c、m。
- **预期**：恢复后 c 仍画「拷」、m 画「邮箱」；翻转后别名跟着换边。测试包 2 上 c 画「复制」，0.6.3 上画复制的图标；两个版本上 m 都画「我的…」、下滑打出整段文字；没有崩溃、没有别的键变样。没写过别名的旧设置升级后照旧。
- **JVM**：ime-core `SwipeSlotsTest.aLabelIsALineOfItsOwnThatOlderBuildsSkip`（别名单占一行 `full/c.up.label`、转义，去掉这一行读出的是显示成文字的命令，再去掉 `.look` 是原来的命令，没有 `.label` 的旧数据照读）、`SwipeSlotsTest.aLabelOfACommandNotAsTextOrOfNeitherOrBlankIsDropped`（长按首选、空的别名丢掉）、engine-binding `RustKeyPageTest.theMarkAndTheLabelGoWithTheirCommandWhenFlipped`；设备上旧版本那半发版时手动。

### ST-245 [P1] 文字的「显示为」：键上画别名，换成命令、空不带过去
- **前提**：B0-设置，**按键 → 按键字符和快捷键**。
- **操作**：点 m，展开 **下滑**，选 **文字**，写「电子邮件」；看文字框下面那一行；在 **显示为** 里写「邮箱」，看收起的卡片标题；确定，看页面上的 m；再点 m，下滑改选 **命令**，勾 **显示成文字**，看 **显示为**，确定，看 m。
- **预期**：选 **文字** 后文字框下面出 **显示为** 一行（「空」「文字」不挪），提示是整个「电子邮件」，卡片最下面说「画不下，键上显示为「电子…」」，写了「邮箱」后那句没有了；卡片标题写「文字：电子邮件（显示为「邮箱」）」，窄屏上放不下时后面截成「…」；确定后页面上 m 的下滑画「邮箱」。改选命令后文字的那行收起，命令的 **显示为** 是空的，确定后 m 画命令的短名，不画「邮箱」。读屏摸到框时念「显示为」。
- **JVM**：`PopupOverridesFragmentTest$Cards.aTextsAliasStaysWithTheTextAlone`；设备上 `uat.py run ST-245` 截卡片、页面看。

### ST-252 [P1] 主题制作网页：在安卓手机的 Chrome 里打开 App 导出的 .theme
- **前提**：安卓手机（新版 Chrome）打开 Pages 站点上的制作页（或按 [测试页](README.md#测试页) 用 `adb reverse` 转发本机组装好的页面）；手机里有一个 App 导出的主题（**外观 → 主题 → 长按自己的主题 → 导出**，文件名如 `微信输入法_.theme`），还有一张照片和一段超过 64 MB 的视频（手机录一分钟左右就有）。
- **操作**：
  1. **文件 › 打开文件…**，在系统的文件选择里找到那个 `.theme`，选它。
  2. 再 **文件 › 打开文件…**，选那张照片。
  3. 点预览上方的 **打开 .layout…**，选那个 `.theme`；再打开布局制作页的 **打开文件…**，选那个 `.theme`。
  4. 主题制作页 **字体** 的 **上传字体…**、**按键音** 的 **选文件…** 各选那张照片。
  5. 主题制作页 **文件 › 打开文件…**，选那段视频。
  6. 预览上方的 **打开 .layout…** 选那段视频；再在布局制作页的 **打开文件…** 选那段视频。
- **预期**：
  1. 文件选择里 `.theme` 不是灰的，能选；选了打开成那个主题，预览和手机上一样。
  2. 照片也能选，选了提示「打不开这个文件：这是一张图片：想用它做背景，点「新建」›「选照片…」」，原来的主题不动。
  3. 主题制作页提示「打不开这个布局：这是主题包（.theme），不是 .layout 布局文件」；布局制作页打开主题，弹出用哪块键盘的选择。
  4. 字体提示「不是 TrueType 或 OpenType 字体（App 只收 .ttf、.otf）」，按键音提示「<文件名> 用不了：只能用 .ogg、.wav 或 .mp3」；选图片的按钮（键面图片、贴纸、图标、预览图）的文件选择只列图片。
  5. 马上提示「打不开这个文件：文件太大或文件太多，超过了 App 的限制」（不先把视频读进来，页面不卡），原来的主题不动。
  6. 主题制作页马上提示「打不开这个布局：文件 <字节数> 字节，布局最大 128 KB」，键盘还是原来那块；布局制作页马上提示「打不开 <文件名>：文件太大或文件太多，超过了 App 的限制」，原来的布局不动；两页都不卡。
- **JVM**：没有；由 `node --test` 查：`skin-import.test.mjs` 的 `no picker filters by a suffix Android has no type for`、`a file picked that is neither a theme nor a skin is refused in words the toast shows`；`panels-smoke.mjs` 在无头 Chromium 里经 **打开文件…** 打开导出的 `.theme`、照片得提示，超过 64 MB 的视频和超过 32 MB 的字体不读就拒，**打开 .layout…** 选的大文件只读开头 64 KB 多一个字节就按大小拒；`layout-smoke.mjs` 在布局制作页 **打开文件…** 一个超过 64 MB 的 zip，不读就按大小拒；安卓的文件选择本身只能在手机上看，这一条在手机上手工跑。

### ST-260 [P2] [共用] 主题按组给注音键上色：声母、介音、韵母、声调
- **前提**：B0-注音全键盘；网页主题制作做一个主题，加上 `<style select="zhuyin/*.initial" fill="#e53935"/>`、`<style select="zhuyin/*.tone" fill="#1e88e5"/>`、`<style select="zhuyin-nine/*.tone" fill="#43a047"/>`，导出后在 **外观 → 主题** 里导入、选用。
- **操作**：看注音全键盘；再换成 B0-注音九键看。
- **预期**：全键盘上 21 个声母键（ㄅ … ㄙ）是红的，ˇ ˋ ˊ ˙ 四个声调键是蓝的，介音 ㄧ ㄨ ㄩ 和韵母键还是原来的颜色；注音九键左边一列 ˉ ˊ ˇ ˋ 是绿的，别的键不变。
- **JVM**：Rust `each_class_of_the_full_board_is_its_group_alone`、`the_nine_keys_tones_are_a_class_their_mixed_groups_none`（全键盘每个 class 正好选中那一组的键，四组合起来 41 个键；九键只有声调键有 class；别的键盘没有这几个 class）；画出来的样子在设备上看。

### ST-261 [P1] 有背景图的主题，键盘下面的导航栏接着键盘最下面的颜色
- **前提**：B0；**外观 → 主题** 里新建一个自定义主题，背景用一张上浅下深（最下面一行明显不是主题底色）的图片，选用；再准备一个网页主题制作做的主题（从 Material 新建，只加一张同样上浅下深的背景图，`keyboard` 的填充保持纯色，导出后导入）；手机用三键导航（系统设置里），另在三星 One UI 7（Android 15）或 ColorOS/OxygenOS 的手机上各做一次。
- **操作**：
  1. 用第一个主题（键盘透出背景图），点测试页的「普通文本」框，截图，看键盘最下一排键下面那条导航栏。
  2. 换成第二个主题（背景图上盖着纯色键盘底），同样截图。
  3. 第二个主题时在 **外观 → 大小与样式 → 键盘底部边距** 选「多」（不跟随主题），再截图。
  4. 还是第二个主题，**键盘两侧边距** 选「宽」（不跟随主题），再截图，看键盘左右两条边距一直到底下两个角。
  5. 键盘开着，用 adb 切导航方式：`adb shell cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.gestural`，看导航栏那一条；再 `… navbar.threebutton` 切回三键，再看。（手工）
- **预期**：
  1. 导航栏那一条和键盘最下面一行的背景图连着（能画到导航栏下面的手机上背景图一直铺到底；系统自己上色的手机上是背景图最下面一行的平均色，截图量导航栏中间和键盘最下一行，相差不超过 8/255 每个通道），看不出一条色带。
  2. 导航栏那一条是键盘底的那个纯色（和键盘最下一行一样，相差不超过 8/255），不露出背景图下面的深色；导航栏按钮是黑是白看导航栏这条的颜色。
  3. 底部边距那一条也是同一个纯色，键和导航栏之间没有一条背景图。
  4. 左右两条边距也是键盘底的那个纯色（相差不超过 8/255），一直到底角，没有竖着露出的背景图。
  5. 切过去、切回来，键盘不用收起再打开，导航栏那一条的颜色和按钮（手势条）的深浅马上跟着变对，和第 2 步一样。
  换成没有背景图的主题，导航栏是键盘的底色；主题里写了 `navbar` 的 `color` 时导航栏是那个颜色（底部边距仍是键盘底色）。
- **JVM**：app `NavigationBarManagerTest.aBarReadAnewIsEvaluatedOnlyAfterAnEvaluation`（窗口边距变了要重读导航栏）；ime-core `NavbarTintTest`（系统什么时候自己给导航栏上色；主题的 `navbar` 颜色优先，其次键盘最下面的填充色盖在下面的东西上（半透明的按透明度混），再次背景图最下一行的平均色、键盘底色；底部边距和导航栏那一条只在底下露出的不是这个颜色时才铺）；keyboard-scene `WindowLooksTest.theKeyboardsBottomIsTheOneColourItsFillLaysThere`（纯色、渐变、九宫格图片、透出背景图各取什么）；app `WindowThemeTest.overAPictureTheKeysFillGoesOnUnderTheBar`（背景图 + 纯色键盘底：底部边距、两侧边距一直到底角、导航栏那条是这个纯色，按钮跟着它变白；键盘透出背景图时不铺）、`WindowThemeTest.overAPictureSeenThroughTheBarFollowsItsBottomRow`（透出背景图时系统上色用的是这个主题自己的背景图最下一行）、`WindowThemeTest.theKeysAreDrawnEndingOnTheColourUnderThem`（渐变的键盘底画到最下面正好是导航栏和边距用的那个颜色）、`PictureHostTest.theBottomRowIsReadWhicheverViewPlacesTheBasesBlurFirst`（哪个视图先把背景图模糊放上去，最下一行都读得到）。真机上颜色画对没有在设备上看；切导航方式后重新上色只在设备上手工看。

### ST-262 [P2] 主题制作网页：键盘在预览上方直接选，有乱序17
- **前提**：电脑浏览器打开 `web/theme-maker/build/index.html`（`./gradlew :lib:keyboard-scene:youmoEngine` 后跑 `node web/theme-maker/tools/assemble.mjs --engine` 组装出来，或用 Pages 站点上的制作页），从 Material 新建；再在手机 Chrome（或把窗口调到 360 px 宽）里打开一次。
- **操作**：看预览上方那一排；依次点 **注音**、**注音九键**、**乱序17**、**26 键**；点 **换手机看** 看对话框里有什么。
- **预期**：预览上方一排是 26 键、九键、14 键、18 键、乱序17、注音、注音九键、笔画、数字、符号、打开 .layout…，点哪个预览就画哪块、那一项高亮（乱序17 画的是 3 行 6 键、键面 HP、Sh、Zh 的那块）；窄屏上这一排一行放不下时左右滑，页面本身不横向滚动；**换手机看** 对话框里不再有「键盘」。
- **JVM**：没有；由 `node --test web/theme-maker/test/maker.test.mjs`（`the environment is the engine's: every board and form builds`，含乱序17）和 `panels-smoke.mjs`（`the keyboards over the preview, 注音 and 乱序17 among them`、360 px 下页面不超宽）查，这一条在浏览器上手工看样子。

### ST-263 [P2] 主题制作网页：一次选几个键、选一组键上色
- **前提**：同 ST-262 打开制作页，从 Material 新建；点预览上方的 **注音**，打开 **按键** 页（App 自带的注音布局分好了组：`initial`、`medial`、`final`、`tone`，见 ST-260）。
- **操作**：
  1. 点 ㄅ，再按住 Shift 点 ㄉ、ㄆ；上面按下的是 **只改 1、2、q**，键面选纯色红。
  2. 点 **加选**（变成按下的样子），再点 ㄉ；再点 ㄆ，再点 ㄅ（最后剩的那一个）；再点 **加选** 关掉，点 ㄇ。
  3. 点 **更多…**，范围选 **一组键**，**哪一组** 选 **韵母**，键面选纯色蓝。
- **预期**：
  1. 选中的三个键在预览上有蓝框，下面写着选中的三个键；**更多…** 里「源码里写成」`zhuyin/1, zhuyin/2, zhuyin/q`，三个键都变红，别的键不变。
  2. 加选开着时点 ㄉ 把它去掉（剩两个），点 ㄆ 再去掉一个（只剩 ㄅ）；点最后剩的 ㄅ 它仍选中，「选中的键」仍写它，范围不回到全部键；关掉后点 ㄇ 只选中它一个。
  3. 范围里有「一组键」，选了出现「哪一组」，列出 声母（21 个键）、介音（3 个键）、韵母（13 个键）、声调（4 个键）等，韵母键都有蓝框；写成 `zhuyin/*.final`，这些键都变蓝；导入 App 后注音键盘上也是这些键蓝。没分组的键盘（如 26 键只有地球键的 `alt-text`）范围里只按布局写了的组列。
- **JVM**：`node --test web/theme-maker/test/form.test.mjs`（`the 按键 panel: its range, scene and state make the select=`：几个键一项一个、`<board>/*.<class>`，引擎读得了）、`maker.test.mjs`（`a board's keys by class are its drawn layout's, and <board>/*.<class> styles those keys`、`a key tapped is picked alone; with 加选 or Shift it is added or dropped, the last one staying picked`）；`panels-smoke.mjs` 在无头 Chromium 里 Shift 点、加选去掉；导入 App 后的样子要在设备上看。

### ST-265 [P1] 主题里写在部位后面的状态：导入时提醒写 min-app="0.7.1"，照样导入
- **前提**：B0-设置，**跟随系统深色模式** 关掉；`uat/fixtures/theme-state-after/theme.xml`（内置 Nord 改名 `uat-state-after`，符号面板选中的分类写成 `<style select="picker categories:selected" fill="#404040" color="#ffffff"/>`，没有 `<meta>`）打成包放进「下载」：`cd uat/fixtures/theme-state-after && zip -X /tmp/uat-state-after.theme theme.xml && adb push /tmp/uat-state-after.theme /sdcard/Download/`；再拷一份，把这一行的 `select` 改成 0.7.0 也认的 `picker:selected categories`，`name` 改成 `uat-state-before`，同样打成 `uat-state-before.theme` 放进「下载」。
- **操作**：
  1. **主题 → 新增主题** 导入 `uat-state-after.theme`，看确认框，点 **导入**，选用它；回测试页点 **符**，在左边点「箭头」。
  2. 同样导入 `uat-state-before.theme`，看确认框。
  3. 电脑浏览器打开主题制作页（同 ST-262），**文件 › 打开文件…** 先后打开这两个 `theme.xml`，各 **文件 › 保存 .theme**，解开看存下的 `theme.xml`。
- **预期**：
  1. 确认框里「注意：」下面有一行「· line 8: the theme uses what 0.7.1 added, which an older app refuses or draws wrong: write min-app="0.7.1"」，点 **导入** 照样导入；符号面板左边亮着的「箭头」是深灰 #404040 的底、白字（量截图相差不超过 8/255）。
  2. 确认框里没有这一行（没有别的提醒时没有「注意：」）。
  3. 第一个存下的 `theme.xml` 里有 `<meta min-app="0.7.1"/>`（或 `<meta>` 带 `min-app="0.7.1"`）；第二个没有 `min-app`。
- **JVM**：Rust `a_state_after_the_part_needs_the_newest`、`a_state_after_the_part_is_found_in_any_listed_selector`（部位后面带状态的写法要 0.7.1，`picker:selected categories` 不要）、`PanelLooksTest.thePickerATheme`（两种写法一样读）；`node --test web/theme-maker/test/maker.test.mjs`（`a state written after the part gets min-app 0.7.1 (0.7.0 refuses the whole theme for it); the 0.7.0 spelling nothing`）；确认框和面板上的颜色在设备上手工看。

### ST-266 [P1] 主题：三个色标的渐变键盘底，色标画在写的位置
- **前提**：B0-设置，**跟随系统深色模式** 关掉；`uat/fixtures/theme-three-stops/theme.xml`（内置 Nord 改名 `uat-three-stops`，`<style select="keyboard" fill="linear(90deg, #ff0000 0%, #00ff00 50%, #0000ff 100%)"/>`）打成包放进「下载」：`cd uat/fixtures/theme-three-stops && zip -X /tmp/uat-three-stops.theme theme.xml && adb push /tmp/uat-three-stops.theme /sdcard/Download/`。三键导航的模拟器一台，另在三星 One UI 7（Android 15）这样由系统给导航栏上色的手机上做一次。（`web/theme-maker/examples/gradient` 的「晚霞」只有 0% 和 100% 两个色标，修前修后画得一样，看不出这一条。）
- **操作**：**主题 → 新增主题** 导入它，选用；回测试页点「普通文本」框，截图，看键缝里露出的键盘底和键盘下面的导航栏；电脑浏览器在主题制作页 **文件 › 打开文件…** 打开同一个 `theme.xml`，看预览。
- **预期**：键盘底从左到右是红 → 绿 → 蓝：最左边红，正中间是纯绿（#00ff00，量截图键盘最下一行中间相差不超过 8/255），最右边蓝；不是只看得到红蓝两头、绿挤在一边或没有绿；和制作页的预览一样。导航栏那一条是正中间的绿（系统给导航栏上色的手机上也是绿，相差不超过 8/255），导航栏按钮跟着它的深浅变色。
- **JVM**：app `WindowThemeTest.theKeysAreDrawnEndingOnTheColourUnderThem`（同一个渐变：画出来的键盘最下一行中间就是导航栏和边距用的 #00ff00）、Rust `a_gradients_stops_are_placed_as_the_theme_writes_them`（渐变的色标换成 0..1、按 CSS 的次序夹住）；画出来的样子在设备上手工看。

### ST-267 [P1] 鸿蒙：导入、使用和删除主题
- **前提**：B0，鸿蒙。
- **操作**：**设置 → 外观 → 主题 → ＋ → 导入主题文件**，选一个图标不合要求的主题包（`theme-sounds-icons`，backspace.svg 换成 `bad/no-fill.svg`）；再选好的，点 **导入**；点它的卡片；回主页点输入框；回主题页长按它，点 **删除**，再点 **删除**。
- **预期**：坏的说「导入错误」和原因，列表里没有它；好的先说名字再导入，列表里有它；键盘用它画（空格上有星）；删掉后列表里没有它，Pixel 标着「使用中」。

### ST-281 [P1] 鸿蒙：恶意的主题文件一个个被拒，什么都没留下
- **前提**：B0，鸿蒙。
- **操作**：**设置 → 外观 → 主题 → ＋ → 导入主题文件**，依次选四个做坏的 `.theme`：带 `../../evil.txt` 的、字体是乱码的（`hand.ttf`）、解开 300 MB 的（压缩炸弹）、里面没有 theme.xml 的；回主页点输入框。
- **预期**：每个都说「导入错误」和原因，列表里一个导入的主题都没有；键盘照常出来（Pixel）。

### ST-275 [P1] 鸿蒙：开源软件许可
- **前提**：B0，鸿蒙。
- **操作**：**设置 → 关于 → 开源软件许可**；点拆字数据那一行；返回；滚到底。
- **预期**：列表里有表情、拆字、笔顺、手写模型、onnxruntime 和 Rust 库，手写模型和安卓一样有手写识别模型几行：「…用 Make Me a Hanzi 的笔画（来自文鼎字体）和开源字体训练」、「…Make Me a Hanzi 没有的字用 AnimCJK 的笔画（来自文鼎字体）」，和 OFL-1.1 下的三款训练字体 全字库正楷体、霞鹜臻楷 Slab GB、朱雀仿宋（`app/licenses/credits.json`）；点一行看到它的许可全文；返回回到列表原来的位置。

### ST-336 [P1] 鸿蒙：关于页的隐私政策
- **前提**：B0，鸿蒙。
- **操作**：**设置 → 关于**，点 **隐私政策**；返回。
- **预期**：关于页最上面一行链接是「隐私政策」（和 Android 关于页一样排第一）；点它离开本应用，系统浏览器打开隐私政策：应用市场上架的包打开 AppGallery 托管的隐私声明（AppGallery Kit `privacyManager.getAppPrivacyMgmtInfo()` 给的链接）；查不到时（模拟器、没上架的包，隐私托管不支持模拟器）打开 https://github.com/Sraw/youmo-ime/blob/main/PRIVACY.md；返回回到关于页。打不开时提示网址，不闪退。关于页的版本一行是「幽默输入法 <版本>」，不写「测试版」。
- **鸿蒙**：单测 `harmony/entry/src/test/PrivacyLink.test.ets` 的 `theHostedStatementElseGitHubs`（托管的隐私声明；调用出错、没有托管、只有用户协议、链接为空时退回 GitHub）；托管链接只能在真机上的上架包里看。

### ST-405 [P1] iOS：关于页的 ICP 备案号
- **前提**：B0，iOS。
- **操作**：**关于**，滑到页面最下面。再用带备案号的包（`project.yml` 的 `YoumoICPNumber` 填了号；测试包用启动参数 `-icpNumber 京ICP备12345678号-1A`）打开 **关于**，滑到最下面，点那一行。
- **预期**：没填备案号时，「反馈问题」下面什么都没有。填了时最下面居中一行小字「ICP备案号：京ICP备12345678号-1A」，点它离开 App，Safari 打开 https://beian.miit.gov.cn/ 。键盘里没有这一行，也没有任何能打开网页的地方。
- **iOS**：`ios/tools/sim-test.sh` 的 testAboutFilingNumber；有没有、写法由单测 AboutTests 断言。

### ST-407 [P2] iOS：关于页的源代码指向这一版的标签
- **前提**：App Store 的包（`ios/tools/release.sh sign` 出的，提交上有标签 `ios-v<版本>-<构建号>`，已推到 GitHub）。
- **操作**：**关于**，看「源代码」一行，点它。
- **预期**：写着「LGPL-2.1-or-later，这一版的标签 ios-v…」，版本和构建号同最上面的版本号；Safari 打开 GitHub 上那个标签的源代码。没有标签的测试包只写「LGPL-2.1-or-later」，打开仓库首页。
- **iOS**：单测 AboutTests 的 testTheSourceIsTheTagsOfThisBuild；包里的标签对不对由 `ios/tools/release-check.py` 看，推没推由 `release.sh upload` 看；打开网页发版时手工看。

### ST-406 [P1] 鸿蒙、iOS：加密的搜狗皮肤导入不了，说清楚
- **前提**：B0，鸿蒙或 iOS；「下载」（iOS 是「文件」）里有一个加密的搜狗手机版皮肤（`.ssf`，文件开头 4 个字节是 `Skin`；没有现成的就用 `printf 'Skin\001\000\000\000' > a.ssf; head -c 32 /dev/urandom >> a.ssf` 做一个），和一个没加密的 `.ssf`（里面是 zip）。防解包的百度皮肤（内容没加密，只是 zip 的标记改乱了）和真加密的 zip 由 Rust 测试现做。
- **操作**：设置 → **外观** → **主题** → **新增主题 → 导入主题文件**，选加密的那个；再选没加密的那个。
- **预期**：加密的：iOS 提示「这个搜狗皮肤是加密的，导入不了：请换一个皮肤」，鸿蒙提示「这个搜狗皮肤是加密的，这里导入不了。可以先在网页的主题制作页里转成 .theme，再导入」，主题列表不变，没有留下文件，不闪退。没加密的照常转换、导入。防解包的百度皮肤照常导入；里面有文件真加密了的，提示「皮肤里有加密或用读不了的方式压缩的文件」。安卓上加密的搜狗皮肤照常导入（ST-203），防解包的见 ST-736。
- **iOS**：单测 ThemesTests 的 testAnEncryptedSogouSkinIsRefused；Rust `youmo-themes` 的 `an_encrypted_sogou_skin`（不开 `sealed-skins` 时的拒收和这句话）；防解包的和真加密的 zip：`youmo-skin-zip` 的 `a_skin_spoiled_against_unpacking_is_read`、`an_encrypted_entry_is_still_refused`。鸿蒙：没加密的读得出图片由 ffi-ohos 的 `tests/callbacks.rs` 守着，其余手工照做。

### ST-337 [P1] 鸿蒙：功能键的上滑、下滑能改，不闪退
- **前提**：B0，鸿蒙。
- **操作**：**设置 → 按键 → 按键字符和快捷键 → 功能键**，点 **空格**；展开 **下滑**，选 **命令：全选**，点 **确定**；再点空格，选 **空**，确定。
- **预期**：点功能键打开它的对话框（标题写「空格」，只有上滑、下滑两张卡，没有长按字符），不闪退；确定后空格带框，「功能键」标签写「改过 1」，底下「已修改 · 撤销」；改回空后不再带框。功能键没有长按字符，库给的编辑状态是 null，页面当作没有（之前当成有，读 null 的 first 闪退）。

### ST-655 [P1] 鸿蒙：改键、设宠物手势、再改键，三样都在
- **前提**：B0，鸿蒙；正在用的主题带宠物。
- **操作**：**按键字符和快捷键** 里把 q 的上滑改成文字 uat；不离开这一页，点 **宠物** 标签，把 **轻点** 设成复制；回 **全键盘** 把 w 的上滑改成文字 two；回到输入框上滑 q。再打开这一页，点 **全部恢复默认**、确定、**撤销**，把宠物的 **双击** 设成粘贴。
- **预期**：q、w 改的和宠物的轻点都在，q 上滑打出 uat；撤销以后再选双击，轻点还是复制。
- **单测**：`harmony/entry/src/ohosTest/ets/harness/KeySwipes.test.ets` 的 `theSwipePagesSettingsFollowItsDoor`。

### ST-656 [P2] 鸿蒙：主题的大按键图片，圆角和边不画歪
- **前提**：鸿蒙；主题的按键图片比屏幕上的键大几倍，写了九宫格的边。
- **操作**：用上它，看字母键和空格的四角。
- **预期**：图片缩小读进来后，四角仍按图片自己的边切，大小和安卓一样。
- **鸿蒙**：harness `CommonHarness/aPictureDecodedSmallerIsCutAtTheSameCorners`。

### ST-694 [P1] 鸿蒙：主题的按键图片和背景图，按过的键松开后还在
- **前提**：鸿蒙；主题的按键是图片，键盘背景也是图片，写了松开时的过渡（`transition`）；**键盘动效** 开着。
- **操作**：九键上快速打几个字，按住一个键再松开，按 ⌫。
- **预期**：每个键松开后，按键图片和后面的背景图都是原来的样子，不会剩一块纯色的方块；点编码以后整个键盘重画时也不少图。
- **鸿蒙**：harness `CommonHarness/imagesAreWholeAfterAPressFadedOne`。

### ST-720 [P1] 导入的布局：键点按写成命令或 code:
- **前提**：B0-设置；一个 26 键改的布局，把逗号键换成一个自己的键（`id="cmd"`，不写 `shortcut=`；自带的打字键上写命令，这个布局用不了），它的 `send` 依次改成 `ime-picker`、`quickphrase`、`unicode`、`newline`、`shortcut:select_all`、`code:U+00E9`，每次导入都用在拼音上；框里有「字」。
- **操作**：每个布局上先点 ⇧，再点那个键。
- **预期**：依次是：弹出选输入法的菜单；进快速输入；进 Unicode；换行；选中「字」；打出 é（⇧ 点亮着也是 é，不是 É）。iPhone 的键盘不能全选，那一个改用 `shortcut:cursor_left`，光标左移。
- **JVM**：`SceneKeyDefTest.eachWordIsTheActionTheOldKeysHad`；Rust `a_tap_runs_what_the_layout_format_says`。
- **鸿蒙**：harness `BoardsHarness/anImportedLayoutsCommandsAreTapped`。
- **iOS**：harness 测试 testAnImportedLayoutsCommandsAreTapped（KeysUatHarnessTests）。

### ST-721 [P2] 导入的布局：横着的滑动列
- **前提**：B0-设置；数字键盘改的布局，滑动列写 `direction="horizontal"`、`width="40"`、`show="3"`，用在数字键盘上。
- **操作**：点 **123**，看滑动列；左右拖它；点其中一项；长按一项看菜单。
- **预期**：几项并排，一次看见三个，左右滑，松手停在整格；点哪项打哪项；长按的菜单开在那一项上。
- **JVM**：`CustomKeyboardTest.aTouchInTheColumnIsItsAloneAndTheSpaceStillMovesTheCursor`。
- **鸿蒙**：harness `BoardsHarness/anImportedLayoutsScrollListMayGoAcross`（读得出方向）；画在哪、拖动、点按：`uat.py run --platform harmony --ids ST-721`（模拟器上导入 `uat-qwerty-scroll.layout`）。
- **iOS**：harness 测试 testAnImportedLayoutsScrollListMayGoAcross（KeysUatHarnessTests）。

### ST-338 [P1] 鸿蒙：性能档位等选项很长的行，选项放在标题下面
- **前提**：B0，鸿蒙。
- **操作**：**设置 → 通用输入**，看 **性能档位**；点它选 **中档**；再看 **候选词注音**，和 **输入法** 页五笔的 **按键显示**。
- **预期**：性能档位的标题和说明「档位越高越准，也越费电」一行一行横着排，选项（「自动：根据 CPU 性能推荐（本机：…）」等）在它们下面，不再把标题挤成一个字一行；选中档后写「中档：每次按键按整句通顺程度重排」。选项短的行（候选词注音「关闭」）照旧放在右边。

### ST-310 [P1] 鸿蒙：通用输入里关掉联想下一个词、简拼，键盘跟着变
- **前提**：B0，鸿蒙（自带的文字包就行）。
- **操作**：点「多行」框，打 n i h a o，选「你好」；设置 → 通用输入 · 中文输入法 关掉 **联想下一个词**，回来再打一次；再打开它。打 z g；设置 → 通用输入 · 拼音 关掉 **简拼**，回来再打 z g；再打开简拼。
- **预期**：开着时选了「你好」后栏上有联想词，关掉后没有；简拼开着时 z g 的候选前五个里有「中国」，关掉后没有。

### ST-311 [P1] 鸿蒙：性能档位写着本机的档位，「按偏到键中间也纠」跟着简拼
- **前提**：B0-双拼，鸿蒙。
- **操作**：打开设置 → **通用输入**，看它的几节和 **性能档位**；到 **输入法** 页看 **双拼** 一节的 **按偏到键中间也纠**；回通用输入关掉 **简拼**，再看双拼那一项；再打开简拼。
- **预期**：有「通用输入」的所有输入法、手写、中文输入法、拼音四节，联想下一个词、空格上屏联想词、表情候选、自带的日期时间、性能档位、候选词注音、纠错、中英混输、拆字、简拼都在；性能档位写「自动：根据 CPU 性能推荐（本机：X）」，X 是本机定成的低、中或高（按本机处理器定）；简拼开着时「按偏到键中间也纠」是灰的、关着，说明写「先在 通用输入 → 拼音 里关掉简拼才能开…」；关掉简拼后能点。

### ST-312 [P1] 鸿蒙：大小与样式页存下选的档位
- **前提**：鸿蒙，新装。
- **操作**：设置 → 外观 → **大小与样式**；**键盘高度** 选「很高」，**按键圆角** 选「大圆角」；退出再进来；两项改回「跟随主题」。
- **预期**：新装时键盘高度、两侧边距、底部边距和按键样式四项都是「跟随主题」；再进来时键盘高度是「很高」、按键圆角是「大圆角」。

### ST-313 [P1] 鸿蒙：学习备份页由键盘列出，自动备份能关
- **前提**：B0，鸿蒙，新装。
- **操作**：设置 → 词库与短语，看 **自动备份**；点 **学习备份**；回主页点输入框，再进学习备份；关掉自动备份，再打开。
- **预期**：自动备份默认开，说明写「每 7 个打字日存一份…」；开键盘前学习备份页写「还没用键盘打过字：打几个字再回来」；开过键盘后写「<12月16日 09:05> 更新」和「还没有备份」，「退回恢复前」是灰的；自动备份关掉后再进设置还是关着。

### ST-314 [P1] 鸿蒙：基础词库页
- **前提**：B0，鸿蒙，新装。
- **操作**：设置 → 词库与短语 → **基础词库**；手动：点 **导入词库**，选一个搜狗 .scel 或 .txt 词库，确认「并入基础词库」；再点它，关闭、开启、删除。
- **预期**：页上有「内置词库」（常用词和近几年的新词，随应用更新 · 只读）、「还没有并入过词库。」和「导入词库」（支持 .txt、.dict 和搜狗 .scel 文件）。手动部分：确认框写词库类型和词数；导入后列出「<名字>」「已开启 · N 个词」，下次打开键盘能打出里面的词；关闭后写「已关闭」，删除前问「删除词库「<名字>」？」。

### ST-315 [P1] 鸿蒙：英文词库
- **前提**：B0，鸿蒙。
- **操作**：设置 → 词库与短语 → **英文词库**；点 ＋ 加「youmo」，再加「you mo」；回主页点输入框；再进英文词库；点 youmo 的 **忘掉** 并确认；回主页点输入框，再进英文词库。
- **预期**：开过键盘后列出「youmo」「不再自动改」，没有「恢复自动改」（自己加的词没有这一项，打出来的才有）；标题下写「「you mo」只能是字母，中间可以有撇号或连字符」；忘掉后写「还没有英文词」。英文一节也有「英文词库」一行，进的是同一页。

### ST-316 [P1] 鸿蒙：码表设置里没有「调频」「恢复码表顺序」
- **前提**：B0-五笔，鸿蒙；**输入法** 里再加上 **笔画**。
- **操作**：设置 → **输入法**，看 五笔 一节，再从头看到尾有没有 笔画 一节。
- **预期**：五笔一节到「显示编码提示」为止，没有「调频」「恢复码表顺序」；没有笔画一节。

### ST-317 [P1] 鸿蒙：导入词库问并入哪个词库，重名时改为并入用户词库
- **前提**：B0，鸿蒙。
- **操作**：设置 → 词库与短语 → **导入和导出词库** → **导入词库**，选一个 3 个词的 `uat-并入测试.txt`；选 **并入基础词库（推荐）**；进 **基础词库**；回去再导入同一个文件，点取消。
- **预期**：导入时问「并入哪个词库？」，写读出的格式和词数，两项的说明照安卓；并入后基础词库页列出「uat-并入测试」「已开启 · 3 个词」；同名再导入时问「基础词库里已有名为「uat-并入测试」的词库。改为并入用户词库吗？」，按钮是「并入用户词库」。

### ST-318 [P1] 鸿蒙：按键字符和快捷键改一个键的上滑，撤销
- **前提**：B0，鸿蒙。
- **操作**：设置 → **按键** → **按键字符和快捷键**；全键盘页点 q，上滑选 **文字**，填「uat」，确定；回主页点输入框，在 q 上往上滑；再进这一页，点底下提示条的 **撤销**；回输入框再在 q 上往上滑。
- **预期**：q 的键带框，右上角写「uat」，底下出现「已修改 · 撤销」；改后上滑打出「uat」，撤销后上滑打出长按首选「1」。

### ST-319 [P1] 鸿蒙：按键字符和快捷键的翻转上下滑、多选、预设
- **前提**：B0，鸿蒙。
- **操作**：进 **按键字符和快捷键**，点 **翻转上下滑**；回输入框在 e 上往下滑；回到这一页点 **多选**，点 e，点 **设为空**、选 **全部**（四个方向）；点 **完成**，点 **预设**，选「上滑长按首选，下滑快捷键」并确定。
- **预期**：翻转后 e 下滑打出「3」；多选时写「已选 1 个」；设为空后 e 带框；预设后 e 不再带框、全键盘页没有「改过」，右上角的 **撤销** 可点。

### ST-320 [P1] 鸿蒙：按键字符和快捷键改长按字符，全部恢复默认
- **前提**：B0，鸿蒙。
- **操作**：进 **按键字符和快捷键**，点 q；长按菜单的输入框填「★」点 **添加**（加完就选中），点 **设为首选**，确定；回到输入框在键盘上 q 上滑；再进这一页点右上角 **全部恢复默认** 并确定。
- **预期**：添加后长按菜单写「首选 ★ · 共 N 个」；确定后 q 的键带框（主题的强调色）、长按首选 ★ 画在键上（读屏念「改过 q」和 ★）；确定后回到输入框，键盘上 q 上滑打出「★」（键盘读 key_lists，角标同）；全部恢复默认问「将所有按键的长按字符和滑动列恢复为内置默认值？」，确定后 q 不再带 ★。

### ST-321 [P1] 鸿蒙：按键字符和快捷键的滑动列
- **前提**：B0，鸿蒙。
- **操作**：进 **按键字符和快捷键**，点 **滑动列** 卡片，点 **数字键盘** 一行；填「§」点 **添加**，点 **加命令…** 选 **复制**，确定；回到输入框切数字键盘点右边那一列的「§」；再进滑动列点数字键盘一行，点 **恢复默认**。
- **预期**：编辑页写「共 N 项」，加了以后多两项；确定后数字键盘一行带框，行里能看到前几项；恢复默认后不再带框。改滑动列不算撤销的一步（右上角撤销仍不可点，同安卓）。确定后回到输入框切数字键盘，右边那一列末尾有「§」和「复制」，点「§」打出「§」（键盘读 scroll_lists）。

### ST-322 [P1] 鸿蒙：按键字符和快捷键的对话框折叠卡、变量预览、拖动排序
- **前提**：B0，鸿蒙。
- **操作**：进 **按键字符和快捷键**，点 q；点 **上滑** 卡片的标题，选 **文字**，填「$year年$yaer」，勾 **使用变量**；再把文字里的「$yaer」改成「$month」；取消。点 **滑动列** 卡片，点 **数字键盘** 一行，按住第一项拖到第三项上松手；取消。
- **预期**：对话框打开时只有 **长按菜单** 展开，**上滑**、**下滑** 收起，标题旁写这一项现在是什么（同安卓 FoldCard）；点上滑后长按菜单收起、上滑展开，**命令** 那一行旁边的 **换** 整个在卡片边框里，不伸出去。勾使用变量后写「现在打出：<今年>年」，下面红字「不认识 $yaer，会被去掉；要打出 $ 就写 $$」（同安卓 TextVariableHelp）；改成「$month」后红字没了，「现在打出」跟着变成今年的年月。拖动后第一项挪到第三项的位置，其余的顺序不变（同安卓长按拖动）。

### ST-323 [P1] 鸿蒙：按键字符和快捷键的键由引擎画、按键位宽度排，笔画有自己的标签页
- **前提**：B0-笔画，鸿蒙。
- **操作**：进 **按键字符和快捷键**，看全键盘页；再点 **笔画** 标签卡。
- **预期**：键是键盘主题画的键（和键盘上一样的底色、角标），每个键在键盘上的位置和宽度：第二行 a 比第一行 q 往右错开半个键左右，空格行的键不按格子平分（同安卓 KeyCaps、PageRowPlaces）。加了笔画输入法就有 **笔画** 标签卡（同安卓：乱序17 在双拼用乱序17 时有，自定义布局用着时各有一张），里面是笔画键盘的键。

### ST-324 [P1] 鸿蒙：按键字符和快捷键说画不下的上下滑
- **前提**：B0，鸿蒙，手机竖屏，键盘大小默认。
- **操作**：进 **按键字符和快捷键**，点 j，展开 **下滑** 卡片选 **文字**，打「现在怎么样了」，**显示为** 也填「现在怎么样了」，停一下；点 **确定**，看页面键下面；点撤销。
- **预期**：停一下后下滑卡片最下面一行灰字说键上实际画成什么（如「竖拿显示为图标，横拿显示为「现在…」」；竖拿横拿一样时一句「画不下，键上显示为…」；几种开着的输入法的键盘说法不同时前面带键盘名，同安卓 SwipeFates）；确定后页面键下面有「j 下滑：」同一句，回键盘看 j 上画的和说的一样；撤销后这句没了。看的是所有开着的输入法的键盘（安卓 SwipeFates.Page），大小同键盘（编码行嵌在键盘里时算上它，紧凑时同键盘一样小字）。只打长文字不填显示为时，键上先截成「现在…」再画，画得下，安卓鸿蒙都不说画不下（q 上滑「你好你好你好你好」同理）。

### ST-332 [P1] 鸿蒙：编码行「输入框里（实验性）」
- **前提**：B0，鸿蒙。
- **操作**：设置 → 外观 → **大小与样式**，**编码行** 选 **输入框里（实验性）**，看弹出的说明，点 **确定**。
- **预期**：先弹说明「拼音带着下划线直接出现在输入框里，选了字才换成字。…」（同安卓 code_row_in_field_note），取消则不改；确定后编码行写「输入框里（实验性）」，设置 `code_row_style` 为 InField；键盘侧见 KB-316。

### ST-333 [P2] 鸿蒙：剪贴板「去除链接中的跟踪参数」
- **前提**：B0，鸿蒙。
- **操作**：设置 → **剪贴板与表情** → **剪贴板**，看 **粘贴后回到键盘** 下面一行；点它的开关。
- **预期**：一行「去除链接中的跟踪参数」，说明「复制的链接存入剪贴板历史前，按 ClearURLs 规则清理。不改动系统剪贴板。」，默认开；点了关掉，设置 `clipboard_clear_urls` 为 false；「记录剪贴板历史」关着时变灰（同安卓 enableUiOn）。

### ST-334 [P2] 鸿蒙：五笔显示全部字根时，按键字符和快捷键说字根占了位置
- **前提**：B0-五笔，鸿蒙；五笔的 **按键显示** 选 **全部字根**（`engine/Wubi/KeyLabels` = `Roots`）。
- **操作**：进 **按键字符和快捷键**，点 j，展开 **下滑** 卡片选 **文字**，打「好」，停一下；点 **确定**，看页面键下面。
- **预期**：下滑卡片最下面一行灰字、页面键下面「j 下滑：」都说「字根占了位置，键上不显示（滑动照常有效）」，不说「画不下」；拼音、英文的全键盘照常画，所以前面带五笔那块键盘的名字（同安卓 SwipeFates：字根只占全键盘的字母键，紧凑时不显示字根）。

### ST-330 [P1] 鸿蒙：导入主题前先照键盘画一遍
- **前提**：B0，鸿蒙，新装。
- **操作**：设置 → 外观 → 主题 → ＋ → 导入主题文件，选 `uat-sounds-icons` 夹具打成的 `.theme`（`uat/fixtures/theme-sounds-icons`，浅色和深色两版），确认框里点 **导入**。
- **预期**：点 **导入** 后先转一会儿圈，主题出现在列表里；系统日志 `theme trial: 58 boards drawn` 说两版各画了 29 次键盘（四种键盘平常和按住、横竖屏、大写锁定、符号锁定、九键打字中、八种回车），之外还有长按列表和按键气泡；画不出来的主题（键盘会退回默认主题的那种）提示「这个主题画不出来」，不进列表。

### ST-331 [P1] 鸿蒙：键盘连着两次在画主题时退出，就用默认主题，App 说一次
- **前提**：B0，鸿蒙，新装；UAT 包（README「鸿蒙上跑」主要的一轮那种）。
- **操作**：导入 `uat-sounds-icons` 主题并选用，回首页看键盘；强停应用，用 `aa start … --ps uat theme-ended --ps theme user:uat-sounds-icons` 留下键盘连着两次画它时退出的记号，再强停；打开 App，点输入框看键盘；再强停、打开 App；点输入框看键盘；进主题页再选它，回首页看键盘。
- **预期**：选用后空格上有红星；留下记号后第一次打开键盘就是默认主题（没有红星），不会再画一次它；之后打开 App 弹一次「主题 uat-sounds-icons 上次显示时出错，已换回默认主题」，键盘仍是默认主题；主题页里它还在，再选它键盘又画出红星。

### ST-325 [P1] 鸿蒙：网址和邮箱
- **前提**：B0，鸿蒙。
- **操作**：设置 → 通用输入一节 **网址和邮箱**；点 **邮箱后缀**，在底下的框里填「Company.COM」点 **添加**，再填「company.com」点 **添加**；返回；点 **记住打过的邮箱地址** 的开关。
- **预期**：页面上 **邮箱后缀** 下写「@qq.com  @163.com …」，**网址后缀** 下写「.com  .cn …」，**记住的邮箱地址** 下写「还没有」（同安卓 AddressSettingsFragment）。邮箱后缀页列出各项（带 @），加了以后末尾多「@company.com」，再加同一个时框下红字「不是可用的后缀，或者已经有了」；返回后邮箱后缀一行末尾有「@company.com」。开关关掉后设置 `address_remember` 为 false。记住的地址点一个问删除、末尾「全部清空」问「删掉记住的全部 N 个地址？」；键盘侧学地址见 HM-KB 的用例。

### ST-339 [P1] 鸿蒙：不是域名的后缀加不进去
- **前提**：B0，鸿蒙。
- **操作**：设置 → **通用输入** → **网址和邮箱** → **邮箱后缀**，在底下的框里填「not a domain」点 **添加**；返回，点 **网址后缀**，填「a b」点 **添加**。
- **预期**：两次都在框下红字「不是可用的后缀，或者已经有了」，列表不多出一行（不会出现「@null」「null」），框里的字还在（同安卓 AddressSettingsFragment 拒收不是域名的）。

### ST-326 [P1] 鸿蒙：按键字符和快捷键的宠物卡、插入变量
- **前提**：B0，鸿蒙（内置主题，没有宠物）。
- **操作**：进 **按键字符和快捷键**，点 **宠物** 标签卡；再点 **全键盘**，点 q，点 **上滑** 卡片标题，选 **文字**，勾 **使用变量**，点 **插入变量**，选 `${year}`；取消。
- **预期**：宠物卡写「轻点、双击、划一下宠物做什么…」和「当前主题没有宠物：换成带宠物的主题后才用得上」，三行 **轻点**、**双击**、**划一下** 都写「不做什么」、变淡点不了，**宠物位置恢复默认** 变淡（同安卓 PetActionsCard）。换成带宠物的主题后点一行出命令列表（不做什么 + 宠物能做的命令），选了以后那一行带框、标签卡写「改过 1」，全部恢复默认会清掉。插入变量列出 26 个变量（名字、说明、现在打出什么，同安卓 TextVariableHelp），选 `${year}` 后上滑的文字框末尾多「${year}」，下面写「现在打出：<今年>」。

### ST-327 [P2] 鸿蒙：按键音音色、按键音音量、宠物可以站到键盘上面
- **前提**：B0，鸿蒙。
- **操作**：设置 → 声音与振动，看 **按键音音色**、**按键音音量**；设置 → 外观 → **大小与样式**，关掉 **宠物可以站到键盘上面**。
- **预期**：按键音音色两项「跟随主题」「系统」，默认跟随主题；按键音音量 0–100，0 时写「系统默认」；按键音设成禁用时这两行变灰（同安卓 InputFeedbacks）。宠物开关默认开，关掉后设置 `pet_above` 为 false，键盘上的宠物待在候选栏右边。

### ST-335 [P2] 鸿蒙：振动强度
- **前提**：B0，鸿蒙。
- **操作**：设置 → 声音与振动，看 **振动强度**；选 **强**，回到输入框打 a；再回设置看这一行，选回 **系统默认**。
- **预期**：振动强度四项「系统默认」「轻」「中」「强」，默认系统默认；选强后这一行写「强」，按键照常打字（模拟器没有马达，振不振要真机）；按键时振动设成禁用时这一行变灰（同安卓 InputFeedbacks）。每一档都是短促的单击，不再有一段持续的振动：系统默认先用华为键盘自己的 `haptic.virtual_keyboard.sharp`，没有就用 `haptic.grade.normal.strength3`，再没有用 `haptic.effect.sharp`（强度 60）、HD 触感的瞬态单击、10 ms 的短振；轻、中、强从 strength2/3/5 起，依次退到 sharp 40/60/100、瞬态、8/12/16 ms；长按高一档，最后是 `haptic.effect.hard`；滑到位、长按的键里移动选中是更轻的 `virtual_keyboard.soft`。每个效果机器有没有，在选了档位时问一次（日志 `buzz level`），被拒过的不再试。
- **JVM**：无；鸿蒙 ArkTS 单元测试 `FxSettings.test.ets` 的「each level buzzes by a chain of short clicks」「the first a device has is played」「a buzz is made as its kind says」；设备上照跑设置页这几步。
- **真机**：要在真机上摸：每档轻重分得开、不发嗡、和系统键盘差不多脆；长按比按键重；在列表里移动选中是轻的一下；没有马达的机器不报错、照常打字。

### ST-341 [P1] 鸿蒙：从键盘打开设置，底下的页不透出来
- **前提**：B0，鸿蒙；App 停在首页（幽默输入法、开始使用、试一试、资源包、设置），切到别的应用。
- **操作**：在别的应用里点一个输入框，点键盘的 ⚙ 打开设置；马上上滑回到桌面再点 App 图标，看设置页；返回首页，再点 **设置**，看一次；深色模式下再做一遍。在设置里点 **网址和邮箱**、**按键字符和快捷键**、**主题**、**学习备份**，每页都看一眼，返回。
- **预期**：每次看到的设置页只有设置自己的字和行（输入法、双拼键盘、英文键盘……），底下首页的「幽默输入法」「开始使用」（或「已经可以用了」）「试一试」「资源包」不透出来、不叠在一起；每个页都有自己的底色（深色时是深色），翻页、半路切走再回来都一样。
- **设备**：模拟器和真机上各手工照做（翻页半路切走的时机，脚本掐不准；键盘打开 App 的页，App 只认自己的 uid）。

### ST-342 [P1] 鸿蒙：在网页上制作打开浏览器，打不开时给网址
- **前提**：B0，鸿蒙；装着浏览器。
- **操作**：**主题 → 新增主题 → 在网页上制作（做好后回到这里导入）**，看打开了什么，返回；**布局 → 新增布局 → 在网页上做布局**，同样看；**关于 → 隐私政策** 也点一次。
- **预期**：三处都用浏览器打开对应的网页（主题制作页 https://sraw.github.io/youmo-ime/theme-maker/，布局制作页 …/theme-maker/layout/，隐私政策）。浏览器打不开时（没有浏览器，或系统不让拉起）不是没反应：弹出「打不开浏览器」，写着网址，点 **复制网址** 后提示「已复制」，剪贴板里是那个网址。
- **设备**：手工照做（打不开的那一支要停用浏览器才看得到）。

### ST-343 [P2] 主题制作页在太旧的浏览器里只说换浏览器
- **前提**：一个运行不了主题制作页绘制引擎的浏览器（版本低于 Chrome/Edge 97、Firefox 113、Safari 16.4，或开着会禁用 WebAssembly 的模式，如 iPhone 的锁定模式）。
- **操作**：用它打开主题制作页 https://sraw.github.io/youmo-ime/theme-maker/ 和布局制作页 …/theme-maker/layout/。
- **预期**：两页都只有一行「这个浏览器运行不了绘制引擎（WebAssembly）：请换新版的 Chrome、Edge、Firefox 或 Safari 打开……」；不出现「这个页面没有带绘制引擎：./gradlew …」那句开发用的提示（那句只在没带引擎构建的页面上出现）。
- **设备**：手工照做；两句话怎么选由 `tools/assemble.mjs` 的 `NO_ENGINE` 设的 `youmo-engine-left-out` 定。

### ST-344 [P1] 鸿蒙：布局页的卡片、导入、用在…、信息、导出、删除
- **前提**：B0，鸿蒙，没导入过布局；「下载」里有 `uat/fixtures/layouts/` 的 `uat-qwerty-1.0.layout`、`uat-qwerty-1.1.layout`、`uat-qwerty-bad.layout`，和 `web/theme-maker/examples/layouts/big-number.layout`（数字键盘）。
- **操作**：设置 → **外观** → **布局**，看三段卡片；点 **+ → 导入布局文件** 选 `uat-qwerty-bad.layout`；再导入 `uat-qwerty-1.0.layout`，看确认框，点 **导入**，在「现在就用在」里勾 **拼音**，**确定**；看「UAT 26 键」卡片下面一行；导入 `uat-qwerty-1.1.layout`，看确认框，点 **导入**，问「现在就用在」（还没用上的双拼、英文这些）时点 **先不用**；点「UAT 26 键」，点 **用在…**，去掉拼音，**确定**；长按它看 **信息**，再 **导出** 到「下载」；导入 `big-number.layout`，问用作数字键盘时点 **用**；点 App 自带的「数字键盘」卡片，点 **数字键盘用这个**；最后长按「UAT 26 键」选 **删除**，看确认框，**删除**。
- **预期**：字母键盘段是 26 键、18 键、14 键、九键（App 自带的，长按没有菜单），数字键盘、符号面板段各有 App 自带的一张，下面写「用在：数字键盘」「用在：符号面板」。坏的那个弹出「这个布局导入不了」，列出问题，列表不变。1.0 的确认框标题「导入布局 UAT 26 键？」，有预览、作者、版本、能用在哪的键盘，键盘不支持的动作写「鸿蒙版还不支持这些键的动作：…」；导入后提示「已导入 UAT 26 键」，卡片下写「用在：拼音」，拼音打字用它。1.1 的确认框写「替换已有的『UAT 26 键』1.0 → 1.1」，导入后提示「已更新 UAT 26 键，拼音 照常用它」，「现在就用在」里只列还没用它的输入法（没有拼音），点先不用后卡片下仍写「用在：拼音」、拼音仍用它，列表里仍只有一张。用在…里去掉拼音后卡片下那一行没了，拼音回到原来的键盘。信息里有作者、版本、能用在哪；导出的文件名是 `UAT 26 键.layout`，内容和 1.1 一样。用作数字键盘后提示「数字键盘现在用「…」」、数字框里是它；点自带的数字键盘用这个后换回内置的。删除的确认框写「删除「UAT 26 键」吗？给它的键设的长按、上下滑留着，再导入同一个布局就回来。」（正在用时还写谁换回什么），删后卡片不见。改动在下次打开键盘时生效。
- **设备**：手工照做（要往鸿蒙的「下载」里放文件、用系统的文件选择）；规则和每句话由 Rust `ffi-ohos` 的 `layout_page::tests`、`youmo-board` 的 `layout_page` 测试查。

### ST-345 [P1] 鸿蒙、iOS：要更新版本的布局导入不了
- **前提**：B0，鸿蒙或 iOS，没导入过布局；「下载」（iOS 是「文件」）里有 `uat/fixtures/layouts/uat-qwerty-newer.layout`（`uat-qwerty-1.0` 加 `min-app="99.0.0"`）。
- **操作**：设置 → **外观** → **布局** → **+ → 导入布局文件**，选 `uat-qwerty-newer.layout`。
- **预期**：弹出「这个布局导入不了」，问题里写「需要幽默输入法 99.0.0 或更新（min-app）」；没有确认框，列表不变，没有留下布局文件。安卓的发布包同样拒收，开发包不查 `min-app`（同 ST-85）。
- **设备**：手工照做（iOS 可用 App 的启动参数 `-importLayout <文件>` 跳过文件选择）；拒收由 Rust `youmo-scene` 的 `layout::user` 测试 `a_layout_newer_than_this_build_is_refused` 断言，已在手机上的这种布局不画、哪个键盘都用不上由 `ffi-ohos` 的 `a_layout_for_a_newer_app_is_read_with_its_problem_and_not_drawn` 断言；安卓的拒收由 ime-core `LayoutImportTest` 里 min-app 0.6.2 那条查。

### ST-346 [P1] iOS 15：三处要输入文字的小框
- **前提**：B0，iOS 15 的模拟器。
- **操作**：打开 **快速输入** 的 **新建目录** 和 **改名**、**网址和邮箱** 后缀的 **添加**、**九键按键字母** 里一个键的字母；各输一点字点 **确定**，再打开一次点 **取消**；后缀里输一个已有的和一个不合格的。
- **预期**：每处弹出带标题和输入框的小表单；**确定** 存下并关掉，**取消** 什么都不存；后缀已有或不合格时 **确定** 是灰的。（iOS 16 起是带输入框的提示框，由 UI 测试 nineField、suffixField、quickFolderName 查。）
- **iOS**：手工照做（要 iOS 15 的模拟器）。

### ST-347 [P2] iOS：名字带「:」的主题导出
- **前提**：B0，iOS；导入一个名字是 `a:b` 的主题（如 uat-zip 那个 .theme 的拷贝，把名字改成 `a:b`；名字带 `/`、`\` 的导入时就拒绝，提示「a/b 不能用作这里的主题名」）。
- **操作**：长按这个主题，选 **导出**；再把导出的文件导入一次。
- **预期**：弹出系统的分享面板，文件名是 `a_b.theme`；再导入这个文件照常能导入。
- **iOS**：`ios/tools/sim-test.sh unit` 的 ThemeExportTests（名字 `a:b` 导出成 `a_b.theme`，再导入照常；末尾的点去掉）；分享面板手工看。

### ST-348 [P1] 鸿蒙：邮箱后缀拖动排序后左滑删除，删掉的是滑的那一行
- **前提**：B0，鸿蒙；邮箱后缀是默认的（第一个 @qq.com，第二个 @163.com）。
- **操作**：设置 → **通用输入** → **网址和邮箱** → **邮箱后缀**，在底下的框里依次添加 a1.com、a2.com、a3.com；长按「@a3.com」拖到最上面；把第二行往左滑，点 **删除**；再把新的第二行往左滑，点 **删除**；把最后一行往左滑，点 **删除**；返回。
- **预期**：拖完第一行是「@a3.com」；第一次删掉的是「@qq.com」，第二次是「@163.com」，第三次是「@a2.com」，别的行都还在、顺序不变（最后一行是「@a1.com」）；返回后 **邮箱后缀** 一行以「@a3.com」开头，没有 @qq.com、@163.com、@a2.com。
- **设备**：手工照做，或脚本按 id `addresses-item-<i>` 滑、`addresses-delete-<i>` 点。

### ST-349 [P2] 鸿蒙：按键滑动的命令里没有撤销、重做；别的手机备份带来的说明鸿蒙上用不了，滑了当点按
- **前提**：B0，鸿蒙。另备一份安卓的备份，里面 q 上滑是「撤销」、右滑是「重做」，**滑动方向** 勾了 **右**。
- **操作**：设置 → **按键** → **按键字符和快捷键** → 点 q → 上滑 → **命令**，看列表，不选。再恢复那份安卓备份，回到这个列表看；到「普通文本」框打 a，看 q 键，在 q 上上滑；清空，在 q 上往右滑。最后把 q 的上滑、右滑恢复默认，**滑动方向** 的右关掉。
- **预期**：恢复前列表里没有「撤销」「重做」；恢复后 q 上滑的列表里有「撤销」，打着勾，下面有灰字「鸿蒙上用不了，滑了当点按」，别的命令没有灰字。q 上不画撤销、重做的图标；在 q 上上滑打出 q（框里是「aq」或候选按 q 继续），没有撤销任何东西；往右滑也打出 q，不重做。
- **设备**：手工照做。

### ST-290 [P1] iOS：按键页和工具栏按钮
- **前提**：B0，iOS。
- **操作**：设置 → **按键**；把 **长按延迟** 改成 **长**；点 **工具栏按钮**，点 **快速输入** 选 **展开后显示**；回到试打字框，点栏左边的 ›；再回 **工具栏按钮** 点 **恢复默认**，按住 **快速输入** 拖到「平时」左半边。再停在这一页切到别的 App，在键盘上长按展开栏里的一个按钮放到右边，切回来拖动另一个按钮。
- **预期**：按键页有 工具栏按钮、键面（按键时弹出显示字符、中文键盘字母大小写）、长按和滑动（长按延迟、上滑、下滑）、空格和语言键（滑动空格移动光标）；工具栏按钮页上面是「平时」「展开后」两行栏，下面是面板和已隐藏；放上快速输入后栏上有 **快速输入**；恢复默认后它又在面板里；拖到「平时」后在左边；切回来时页上已是刚改的样子，拖动另一个以后它仍在右边。
- **iOS**：`ios/tools/sim-test.sh` 的 testToolbarPage；在键盘上改过之后再改：ToolbarEditTests，切回来重读手工看。

### ST-291 [P1] iOS：声音与振动、剪贴板与表情、在键上划
- **前提**：B0，iOS。
- **操作**：设置 → **声音与振动**，**振动强度** 选 **强**，**按键时振动** 选 **禁用**；设置 → **剪贴板与表情**，**默认表情肤色** 选一个；设置 → **通用输入**，**在键上划** 选 **笔画/声调筛选**，再选 **关**；**候选词注音** 选 **拼音**。
- **预期**：振动禁用时振动强度变灰；剪贴板与表情页有 **剪贴板** 和 **默认表情肤色**；**筛选灵敏度** 只在选了笔画/声调筛选时出现，**首页至少几个单字** 一直在；各项回到这一页仍是选的那个。
- **iOS**：`ios/tools/sim-test.sh` 的 testSoundAndSharedPages。

### ST-292 [P1] iOS：键盘大小与按键样式
- **前提**：B0，iOS。
- **操作**：设置 → **外观** → **大小与样式**；键盘高度选 **很高**，两侧边距选 **窄**，底部边距选 **多**，按键圆角选 **大圆角**；**编码行** 选 **高一点** 再选回 **矮一点**；退出再进来；都改回 **跟随主题**。
- **预期**：三个大小默认是 **跟随主题**，底部边距没有「贴底」；**编码行** 默认 **矮一点**，只有 **矮一点**、**高一点** 两项，没有「输入框里」；退出再进来还是选的档位。从安卓恢复来的「输入框里」显示成 **矮一点**，没改过就照旧存着。
- **iOS**：`ios/tools/sim-test.sh` 的 testLookPage；恢复来的值：SettingValuesTests.testTheCodeRowsTwoHeights。

### ST-399 [P2] iOS：「外观」页的分组；每种输入法的设置页都能进「通用输入」
- **前提**：B0，iOS；浅色、深色各看一遍。
- **操作**：设置 → **外观**，看整页，点 **大小与样式** 返回，点 **在网页上做主题**；设置 → **输入法**，点 **拼音**、**笔画**，各点最下面的 **通用输入设置**。
- **预期**：外观页标题是「外观」，上面几行和别的设置页一样是圆角白底的组（深色时是深灰），每张主题卡上边对齐；制作页用浏览器打开；笔画没有自己的设置，页面不是空白，也有 **通用输入设置**，点进去是「通用输入」页。
- **iOS**：`ios/tools/sim-test.sh` 的 testSoundAndSharedPages（通用输入设置）；外观页看截图。

### ST-352 [P1] 笔画筛选方式总是显示；备份恢复带着它
- **前提**：B0-设置。
- **操作**：打开 **通用输入**，**在键上划** 是「关」时看；改成 **笔画/声调筛选** 再看，把 **笔画筛选方式** 选「逐字」；改回「关」；照 ST-120 把九键 3 的上滑设成「笔画：撇」再看。然后 **备份全部**，把 **笔画筛选方式** 改回「首字」，从刚才的备份恢复。
- **预期**：**笔画筛选方式** 三种时候都在（展开候选底栏的笔画不开笔画/声调筛选也能用）；**首页至少几个单字** 也一直在（展开候选底栏的筛选也按它排）。恢复后 **笔画筛选方式** 又是「逐字」。
- **JVM**：`InputMethodSettingsScreenTest.theStrokeRowsAreThereWhileStrokesAreDrawn`（显示条件）；它存在引擎的设置文件里（`EngineOptionsTest` 的 ini），备份恢复同 PR-10。
- **设备**：手工。

### ST-515 [P1] 三种筛选各有一项方式，三个平台一样；备份恢复带着
- **前提**：B0-设置；安卓、鸿蒙、iPhone 都看。
- **操作**：打开 **通用输入**，看 **笔画筛选方式**、**声调筛选方式**，各点开看选项；**辅助码** 是「关」时看它下面，改成「自然码」再看，点开 **辅助码方式**。把三项都改成「任意字」，**备份全部**，三项改回默认，从备份恢复。
- **预期**：三项的选项都是「首字」「逐字」「任意字」，说明各有一句例子；没动过时依次是首字、逐字、首字。**声调筛选方式** 紧跟在 **笔画筛选方式** 后面，一直都在；**辅助码方式** 只在开了辅助码时出现。恢复后三项又都是「任意字」。
- **JVM**：`InputMethodSettingsScreenTest`（显示条件、默认值）、`EngineOptionsTest`（不认识的值当默认）。
- **设备**：手工。

### ST-340 [P1] iOS：按键音音色和音量，键盘动效、禁用动画、宠物可以换边站
- **前提**：B0，iOS；选用测试主题 `fx-corner`（带按键音、宠物和按键动效，见 MN-62）。
- **操作**：设置 → **声音与振动**：按键音设成 **禁用** 看下面两行；设成 **启用**，按键音音色选 **系统**，在框里按一个字母；音色改回 **跟随主题**，按键音音量调到 80，再按一个字母。设置 → **外观** → **大小与样式**，看最后一节；关掉 **宠物可以换边站**，回到框里看宠物；关掉 **键盘动效**，点 W；都改回。
- **预期**：声音与振动页在按键音下面有 **按键音音色**（跟随主题 / 系统，默认跟随主题）和 **按键音音量**（0 是系统默认）两行，按键音禁用时两行变灰；音色选系统时放系统的键盘声，跟随主题时放主题的声音、照 80 的音量放。大小与样式页最后一节「动效和宠物」有 **键盘动效**（开）、**禁用动画**（关）、**宠物可以换边站**（开，就是安卓的「宠物可以站到键盘上面」）；关掉后宠物待在候选栏右边；键盘动效关掉后按键不缩不沉（同 MN-73）。写在 key_sound_source、button_sound_volume、keyboard_motion、disable_animation、pet_above，和安卓同一个键，键盘下一次弹出时照新的。
- **iOS**：`ios/tools/sim-test.sh` 的 unit（SettingValuesTests.testEveryRowIsASettingOfIos：五行都是共用设置表里 iOS 的设置）；页面和声音手工看。

### ST-293 [P1] iOS：邮箱、网址和只能打英文的框也是幽默输入法
- **前提**：B0，iOS。
- **操作**：在邮箱框、网址框、ASCII 框里各点一下，按空格。
- **预期**：三个框里出来的都是幽默输入法的键盘（不被系统换成别的键盘），空格打进框里。
- **iOS**：`ios/tools/sim-test.sh` 的 testAsciiFields。

### ST-294 [P1] iOS：主题带的布局加进布局列表
- **前提**：B0，iOS；一个 layouts/ 里有布局的主题文件。
- **操作**：设置 → **外观** → **导入主题文件**，选它，点 **导入**；再导入一次；打开设置 → **布局**。
- **预期**：导入前的说明里写着这个主题带 1 个布局；布局列表里有它，只有一份（第二次导入替换了第一次的）；没有自动用上。
- **iOS**：`ios/tools/sim-test.sh` 的 unit（ThemesTests.testAThemesBoardsBecomeTheUsersLayouts）。

### ST-295 [P1] iOS：按键字符和快捷键（长按字符、上滑下滑、预设、多选、滑动列、撤销）
- **前提**：B0，iOS。
- **操作**：设置 → **按键** → **按键字符和快捷键**；点全键盘的 q，下滑选 **文字** 填「莫猴」，长按菜单里添加 ä，点 **确定**；返回再进来，点右上的 ↶；点 **多选**，选 a、s，**设为空** → **两个都**，**完成**；**预设** → **上滑长按首选，下滑快捷键** → **确定**；点 **滑动列** 标签，点 **九键**，选中第一项点 **删除**，**确定**。
- **预期**：页面有全键盘、九键、14 键、18 键、注音九键、注音全键盘、数字键盘、功能键和滑动列几个标签；q 改完后带框，读作「下滑 莫猴」，底下出「已修改 · 撤销」；离开再回来 ↶ 仍可点，撤销后 q 不再带框；a、s 设为空后带框、没有下滑；预设后所有键回到预设，不再带框；九键一行写着「已修改」。设置写在 key_swipes、key_lists、scroll_lists 里（键盘读长按字符和滑动列归 IOS-KB）。
- **iOS**：`ios/tools/sim-test.sh` 的 testSwipeKeysPage。

### ST-296 [P1] iOS：网址和邮箱（后缀列表、记住的邮箱地址），成对输入开关
- **前提**：B0，iOS；键盘在邮箱框里记住过 zhang@qq.com。
- **操作**：设置 → **通用输入**；看「所有输入法」一节；点 **网址和邮箱**；点 zhang@qq.com → **删除**；关掉再打开 **记住打过的邮箱地址**；点 **邮箱后缀**，点 ＋ 填「@Company.com」→ **确定**；把 @qq.com 向左滑动删掉，点底下的 **撤销**，再删一次；返回；再进 **邮箱后缀**，右上 ⋯ → **重置** → **确定**。
- **预期**：「所有输入法」里有「括号和引号成对输入，光标停在中间」开关和 **网址和邮箱**（说明「网址框、邮箱框里候选栏给的建议」）；页面顶上是排序说明，邮箱后缀一行列出 @qq.com @163.com …，网址后缀一行列出 .com .cn …；删掉后「记住的邮箱地址」下写「还没有」，有地址时末尾是 **全部清空**（问「删掉记住的全部 N 个地址？」）；开关离开再回来仍是关的；填的后缀变成 company.com 排在最后，已有的或不是域名的「确定」点不了；删掉后底下出「已移除 @qq.com」和 **撤销**，撤销后 @qq.com 回到原来的第一位、条消失（同安卓的提示条）；返回后邮箱后缀一行没有 @qq.com、有 @company.com；重置后回到默认 7 个。设置写在 address_email_suffixes（一行一个）、address_remember，记住的地址在 App Group 的 `addresses` 里，键盘下一个邮箱框就按新列表给。
- **iOS**：`ios/tools/sim-test.sh` 的 testAddressPage。

### ST-351 [P1] 主题按输入法分开设：同一块 26 键，英文的 g 红、拼音的照旧
- **前提**：B0-设置；`uat/fixtures/theme-im-key/theme.xml`（内置 Nord 改名 `uat-im-key`，多一行 `<style select="@im=english qwerty/g" fill="#ff0000"/>`）打成包放进「下载」：`cd uat/fixtures/theme-im-key && zip -X /tmp/uat-im-key.theme theme.xml && adb push /tmp/uat-im-key.theme /sdcard/Download/`。
- **操作**：**外观 → 主题 → 新增主题 → 导入主题文件** 选 `uat-im-key.theme`，点它用上；回测试页点「普通文本」框，看 g 键；点地球键换到英文，再看 g 键。
- **预期**：拼音下 g 键和旁边的 f、h 一个颜色（Nord 的键色）；换到英文后同一块 26 键上只有 g 是红的。主题只改了样子，g 的长按、角标两边一样。鸿蒙、iOS 上码表名（`@im=wubi`）和各双拼方案（`@im=shuangpin`）也这样选中（Rust `scene_typed`，cargo test）。

### ST-370 [P1] 辅助码的选项；导入码表后 形 按它筛，坏文件不动原来的
- **前提**：B0-设置；`uat/fixtures/aux-sample.txt`（三行：`镇=qq`、`真=qw`、`针=zz`）、`aux-tabs.txt`（制表符隔开的 `镇 qq`、一行两个码的 `真 qw qv`、空格隔开的 `针 zz`）和一个不是文本的文件推到「下载」。
- **操作**：**通用输入**，看 **拼音** 一段的 **辅助码**；选「导入的码表」，看下面多出的一行；点 **导入辅助码码表** 选 `aux-sample.txt`；回测试页打 zhen 点 **形** 打 q；再回设置导入那个不是文本的文件，最后导入 `aux-tabs.txt`。
- **预期**：**辅助码** 默认「关」，选项是 关 / 自然码 / 魔然 / 墨奇码 / 鹤形 / 虎码首末 / 五笔 86 前两码 / 五笔 98 前两码 / 导入的码表（iPhone 没有魔然；文字包不到 v5 时中间六种见 PY-431）；这一行的说明以「不适用：拼音 · 九键、双拼 · 九键、拼音 · 注音九键、拼音 · 注音全键盘。」结尾；选「导入的码表」后下面出 **导入辅助码码表**，说明「还没有导入…」。导入后提示「导入了 3 个字（3 个码），0 行读不懂跳过了」，说明变成「已导入 3 个字…」。打 zhen 点 形 打 q 只留「镇」「真」，「针」没了。导入坏文件提示「没有导入：…」，说明还是「已导入 3 个字」。导入 `aux-tabs.txt` 提示「导入了 3 个字（4 个码），0 行读不懂跳过了」。选「关」后候选栏没有 **形**，**首页至少几个单字** 一直在，不跟着辅助码。
- **JVM**：`RustAuxCodeTest`（导入、计数、坏文件留着原来的）；Rust `aux_code` 的 `a_tab_or_spaces_separate_too_and_a_line_has_several_codes`、`an_import_into_a_directory_replaces_the_last_and_a_failed_one_leaves_it`、`an_imported_table_is_read_from_the_user_directory_as_an_input_starts`。
- **设备**：脚本。

### ST-371 [P2] 导入的辅助码码表跟着「备份全部」走：有就换掉手机上的，没有就不动，撤销换回来
- **前提**：B0-设置。
- **操作**：导入一个辅助码码表后 **备份全部**；手机上再导入另一个，从刚才的备份恢复，再 **撤销上次恢复**；换一个没导入过码表的手机做的备份恢复。
- **预期**：恢复的确认框里有「辅助码码表」一行；恢复后用的是备份里的码表，撤销后回到恢复前手机上的；备份里没有码表（0.7.3 以前的，或做备份的手机没导入过）时手机上的码表不动；恢复前手机上没有码表的，撤销后码表也没了。安卓自己的备份里码表只带一份。
- **JVM**：`PortableRestoreTest.theAuxCodeTableGoesOnceAsItsOwnItemAndABackupWithoutOneLeavesThePhones`（安卓的备份里只带一份、恢复换上、撤销换回、没有码表的备份不动手机上的）；Rust `backup` 的 `the_aux_code_table_replaces_the_phones_and_the_undo_brings_it_back`、`a_backup_without_the_aux_code_table_leaves_the_phones`、`an_aux_code_table_put_on_a_phone_without_one_goes_with_the_undo`、`a_file_is_in_the_backup_once`；设备上不跑。

### ST-372 [P1] 在文件管理器里用幽默输入法打开资源包、备份：按内容认，名字和类型不管
- **前提**：B0-设置（debug 包）。往「下载」推：这一版的文字包（`.youmopack`）、它的一份不带扩展名的副本 `youmo-text-noext`、`uat/fixtures/userwords.txt`、一个写了几行字的 `notes.md`；在 **备份与恢复** 点 **备份全部**，存到「下载」。推完的每个文件让 MediaStore 收进去：`adb shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/<文件名>`（B、E 查不到 id 时重启模拟器再查）。
- **操作**：A：在文件管理器（模拟器上是「文件」，三星是「我的文件」）里点 `.youmopack`，选 **幽默输入法** 打开，点 **确定**。B：同一个文件用不带名字的 MediaStore 地址、`application/octet-stream` 类型打开：`adb shell content query --uri content://media/external/file --projection _id --where "_display_name=\'youmo-text-noext\'"` 查出 id，`adb shell am start -a android.intent.action.VIEW -d content://media/external/file/<id> -t application/octet-stream --grant-read-uri-permission -p <包名>`，点 **确定**。C：在文件管理器里点刚才备份的 `.youmobackup`，选幽默输入法打开，看确认框后点 **取消**。D：在文件管理器里点 `userwords.txt`，选幽默输入法打开，看完点取消。E：照 B 的命令查出 `notes.md` 的 id，用同样的 `am start`（`application/octet-stream`）打开。
- **预期**：A、B：都弹「您想导入这个资源包吗？」，确定后打开 **资源包** 页，那一行显示正在导入和进度，结束后结果框说「…vN 已经导入过，没有变化」（或「已导入 vN」）。C：打开 **备份与恢复** 页，弹出和「从备份恢复」选了它一样的确认框。D：照旧问「您想导入这个词库吗？」。E：提示「不是能导入的文件」，什么都不问。设备上不做、只在 JVM 上断言的：地址里没有名字、内容也不是资源包或备份的同样提示「不是能导入的文件」；第一个条目不对的 `.youmopack`、`.youmobackup` 按名字交给资源包、备份的导入，由它说哪里不对；上次恢复还没做完时打开备份，只打开 **备份与恢复** 页，不重启。
- **Rust**：`a_file_is_told_by_its_first_entry_then_its_name`、`a_dictionary_is_told_by_its_name_alone`（`youmo-backup` 的 `opened_file`，三个平台共用：先看第一个条目、再看名字）。
- **JVM**：`DictionaryIntentFilterTest.aNamelessContentUriOfNoKnownTypeIsOpenedToo`（没有名字、`application/octet-stream` 的 `content:` 地址也给应用）、`OpenedFilesUatTest.aPackOpenedFromAFileManagerIsAskedAboutAndImportedOnThePacksPage`、`OpenedFilesUatTest.aBackupOpenedFromAFileManagerOpensTheBackupPageWithIt`、`OpenedFilesUatTest.aWordListOpenedIsStillAskedAboutAsADictionary`、`OpenedFilesUatTest.aFileOfNoImportsNameIsSaidNotToBeImportable`、`OpenedFilesUatTest.aBackupOpenedWhileARestoreIsPendingOnlyOpensTheBackupPage`。
- **设备**：模拟器上手工跑（A、C、D 要点文件管理器，B、E 照上面的命令）。

### ST-390 [P2] 主题制作网页：空格上显示输入法名、自己写的字、图标或不显示
- **不在 0.7.x 跑**：0.8.0 起有这一项；只在电脑浏览器上手工跑（导入 App 那一步在模拟器或真机上）。
- **前提**：电脑浏览器打开 `web/theme-maker/build/index.html`（`./gradlew :lib:keyboard-scene:youmoEngine` 后跑 `node web/theme-maker/tools/assemble.mjs --engine` 组装出来，或用 Pages 站点上的制作页），从一个内置主题新建。
- **操作**：打开 **更多 › 字和图标** 页，**哪部分** 选「主字」，先选 **全部键** 看一眼，再点 **更多…**，**范围** 选「空格」；**空格上显示** 选「自己写的字」，把字改成 `空格 · 幽默`，点别处；再选「图标」，图标选 `language`；再选「不显示」；再把 **输入法** 选「英文」，**空格上显示** 选「自己写的字」写 `你好`；打开 **源码** 看样式，再回 **字和图标**。最后 **文件 › 保存 .theme**，在 App 的 **外观 → 主题 → 新增主题 → 导入主题文件** 导入并选用，在测试页拼音、英文下各看空格。
- **预期**：范围是「全部键」时没有 **空格上显示**，只有一行灰字，说先点一下空格或把范围选成「空格」；选「空格」后它在最上面，默认「不设（输入法名）」。改字后预览的空格上马上是「空格 · 幽默」，源码里是 `<style select="key.space label" space-content="text(空格 · 幽默)"/>`；选图标后空格上画地球图标；选「不显示」后空格上什么字都没有；最后一步源码里多一条 `@im=english key.space label` 的样式，回到 **字和图标** 时 **空格上显示** 仍是「自己写的字」「你好」。写进括号或超过 32 个字时提示「空格上的字…」，不改。导入 App 后英文键盘的空格上是「你好」，拼音的空格照第一条样式（「不显示」那一步之后是空的）。
- **JVM**：没有；表单的值和引擎读出、画出的一样由 `web/theme-maker/test/maker.test.mjs`（`node --test`，「空格上显示」三条）查，表单在浏览器里由 `panels-smoke.mjs` 跑过。

### ST-380 [P0] 鸿蒙：首页列出开始使用的两步，做完的打勾
- **前提**：B0，鸿蒙，自带文字包的包（幽默输入法已打开并是当前输入法）。
- **操作**：收起键盘，看首页；截图；UAT 包再往「试一试」框里放一段 100 多字的英文。
- **预期**：最上面是图标、「幽默输入法」和一句说明，右上角是设置按钮；下面「已经可以用了」一栏两步（在系统设置里打开幽默输入法、选作当前输入法）都打了勾，没有「去系统设置」按钮；「试一试」框；「资源包」一栏写「随应用自带，v…（… MB）」和语音包状态，文字包旁边没有「删除」；导入了语音包的，它旁边的「删除」是红字小按钮、不和主按钮一样重；底部「设置」一行有 ›。没有调试用的回显（UAT 包另有「App 收到」和邮箱、网址、数字框，正式包没有；「App 收到」只占一行，长的在卡片里截成 …，框不往下挪）。看图：不挤、不截断，内容不压在状态栏下。不带文字包的测试包是三步，最前面多一步「导入文字包」，也打了勾；文字包一行写「文字包 v…（… MB）」，旁边有「删除」。

### ST-381 [P0] 鸿蒙：设置首页按安卓的分类，每页有标题栏和返回键
- **前提**：B0，鸿蒙。
- **操作**：首页右上角点设置；截图；依次点每个分类，看标题，交替用标题栏的返回键和系统返回回来；在通用输入页截图。
- **预期**：设置首页一张卡片，11 行依次是 输入法、通用输入、词库与短语、外观、按键、语音输入、声音与振动、剪贴板与表情、实体键盘、备份与恢复、关于，每行有彩色图标、一句说明和 ›；点进去标题栏写的就是这一行的名字，左边有返回键；两种返回都回到设置首页。通用输入页分「所有输入法」「手写」「中文输入法」「拼音（全拼、双拼、九键）」四张卡片，组名在卡片上方。

### ST-382 [P1] 鸿蒙：深色模式下 App 各页是深色的
- **前提**：B0，鸿蒙；用 UAT 包的 `--ps uat look --ps dark on` 让 App 按深色画，再在系统「设置 → 显示和亮度」里选「深色」（键盘跟的是系统，不是 App）。
- **操作**：首页、通用输入、词库与短语、剪贴板与表情、剪贴板页、关于各截一张，再点输入框截键盘；最后 App 改回跟随系统、系统改回浅色。
- **预期**：每页底色是深的（截图中位亮度低于 100），字是浅的；提示条是暗黄底浅黄字，不是亮黄条；卡片比底色稍亮；键盘按「跟随系统深色模式」换深色主题（屏幕最下四分之一中位亮度也低于 100）。看图：没有白底白字、黑底黑字。

### ST-383 [P1] 鸿蒙：系统字号调大，App 页的字跟着变大
- **前提**：B0，鸿蒙；用 UAT 包的 `--ps uat look --ps font 1.45`（等于系统字号调到 1.45 倍，App 最多跟到这里）。
- **操作**：通用输入、设置首页、首页各截一张，外观页滚到「宽屏时窄键盘旁边」截一张；通用输入里「在键上划」选笔画/声调筛选，滚到「筛选灵敏度」截一张；大小与样式、实体键盘、语音输入各截一张；再点输入框截键盘；最后改回 1。
- **预期**：页面标题比 1 倍时高 1.15 倍以上；长行换行不截断，长选项（性能档位、外观里「两侧符号栏（键盘居中）」那几行）挪到标题下面，标题不被挤成窄的一列；筛选灵敏度、大小与样式、实体键盘、语音输入的长选项也在标题下面；设置首页的说明能看全。看图：候选栏和按键上的字不溢出。

### ST-384 [P1] 鸿蒙：词库各页空着时说明这里放什么、怎么加
- **前提**：B0，鸿蒙，新装。
- **操作**：先进一次「手动添加的词」、回首页点输入框（词库各页的列表是键盘在页面问过之后、下一次开键盘时写的，之前只写「还没用键盘打过字」）；再设置 → 词库与短语，依次进 手动添加的词、固定的词、自定义短语、常用词、英文词库，各截一张。
- **预期**：每页中间一个灰色图标，下面写「还没有…」和一句怎么加（比如自定义短语写「添加一条：打一个缩写，出一段话…」），不是一片空白。

### ST-385 [P1] 鸿蒙：上次识别和测速收在 关于 → 诊断
- **前提**：B0，鸿蒙。
- **操作**：设置 → 语音输入，截图；设置 → 关于 → **诊断**，截图。
- **预期**：语音输入页没有「上次识别」「测速」；诊断页标题「诊断」，只有这两行，没有怎么开始说话等语音设置。

### ST-386 [P1] 鸿蒙：生僻字屏蔽总开关关着时，各组写「打开后屏蔽」
- **前提**：B0，鸿蒙，新装（总开关默认关）。
- **操作**：设置 → 词库与短语 → **生僻字屏蔽**，截图。
- **预期**：总开关关着时，四组下面写「打开后屏蔽 N/总数」、勾是灰的；打开后写「已屏蔽 N/总数」、勾是蓝的。

### ST-387 [P1] 鸿蒙：展开的折叠屏上 App 页居中，不是拉长的手机版
- **前提**：B0，鸿蒙 Mate X7 模拟器展开（屏宽 1800 px 以上；直板机上记「在别处跑」）。
- **操作**：首页、设置 → 通用输入各截一张，再点输入框截键盘。
- **预期**：内容最宽约 600 vp、居中，两边是底色；「在键上划」的选项不贴在屏幕最右（右缘在屏宽 93% 以内）；键盘比例正常。

### ST-388 [P1] 鸿蒙：点麦克风说话的三个状态
- **前提**：B0，鸿蒙，`UAT=1` 的测试包。B0 的重置会清掉语音包和麦克风授权，所以脚本自己导入语音包（`HARMONY_VOICE_PACK` 或 `app/build/packs/` 里最新的；都没有时记「在别处跑」），用一段录音代替麦克风。
- **操作**：点输入框，点工具栏的麦克风截图，3 秒后截图，再点一下麦克风，3 秒后截图。
- **预期**：键盘上写着在准备或在听，状态不挡输入框；结束后键盘还在，没有残留的「识别中」；提示条在键盘上方，不盖工具栏。

### ST-389 [P1] 鸿蒙：深色模式下「按键字符和快捷键」页的按键格子和底部操作栏是暗的
- **前提**：B0，鸿蒙；UAT 包的 `--ps uat look --ps dark on`。
- **操作**：设置 → 按键 → **按键字符和快捷键**，截图；点 q 打开它的编辑，截图；取消；最后改回跟随系统。
- **预期**：页上每个按键格子、底部「多选 / 撤销」那条操作栏、编辑里长按字符的每一格（选中的那格是强调色，除外），各自的中位亮度都低于 100（量的是这些格子自己的区域，不是整张图）；格子里的字是浅的。看图：没有白格子、白条。

### ST-392 [P1] 鸿蒙：首页「换输入法」选了幽默，「选作当前输入法」当场打勾
- **前提**：B0，鸿蒙；幽默输入法已打开，当前输入法换成系统的（`ime -s` 系统输入法）。
- **操作**：看首页；点「换输入法」，在系统的列表里点幽默输入法；不离开首页，看「选作当前输入法」那一步。
- **预期**：换走以后首页「选作当前输入法」没打勾、下面有「换输入法」，标题是「开始使用」；选了幽默以后不用离开首页，这一步就打勾，「换输入法」不见了，标题变成「已经可以用了」（首页听着系统的输入法切换，不只在页面重新显示时查）。

### ST-391 [P1] 鸿蒙：输入法没打开时「去系统设置」打开系统设置的「输入法」页
- **前提**：B0，鸿蒙；幽默输入法在系统里关掉（`ime -d`）。
- **操作**：回到首页，点「在系统设置里打开幽默输入法」下面的「去系统设置」，截图；返回；最后重新打开幽默输入法。
- **预期**：首页「在系统设置里打开幽默输入法」没打勾，下面有「去系统设置」；点了直接打开系统「设置」的「输入法」页（地址 `set_input`；不认识的地址会打开一张空白页），列着幽默输入法，不是「系统」页的那一列；同时提示「打开幽默输入法；页面是空的就返回，到「设置 → 系统 → 输入法」」（`set_input` 只在模拟器上核过，真机不认时是空白页，提示不说「在这里」，照样能用）。打不开时提示「请自己到「设置 → 系统 → 输入法」」。

### ST-393 [P1] 鸿蒙：从子页回来，设置里那一行的说明跟着变
- **前提**：B0，鸿蒙。
- **操作**：设置 → 词库与短语，看「生僻字屏蔽」一行；点进去打开总开关，返回，再看这一行；设置 → 外观 → 主题，换一个主题，返回，看「主题」一行；大小与样式 →「编码行」选「输入框里（实验性）」，在问的框里点取消，看这一行。
- **预期**：不用重新打开设置页：「生僻字屏蔽」从「关」变成已屏蔽的字数；「主题」写着新主题的名字；「编码行」回到原来的选项，不停在「输入框里」。

### ST-394 [P2] 鸿蒙：两指手势里安卓才有的命令写明用不了
- **前提**：B0，鸿蒙；恢复一份安卓备份，其中「两指上滑」设成了「撤销」。
- **操作**：设置 → 按键 → **手势**，看「两指上滑」；点进去看列表；返回，点「两指下滑」。
- **预期**：那一行写「撤销（鸿蒙上用不了）」，不是「新版本的命令」；列表里标签上面、「无」下面有打了勾的「撤销（鸿蒙上用不了）」；点「两指下滑」时列表直接停在「面板」那个标签，打着勾的「打开 ⋯ 面板」看得见。

### ST-395 [P1] 鸿蒙：按键字符页的编辑框在键盘上方，不被顶出屏幕
- **前提**：B0，鸿蒙。
- **操作**：App 从最近任务里划掉；九键左边一列长按 → **编辑这一列…**，点添加的输入框，截图；返回，从设置 → 按键 → **按键字符和快捷键** 点 q，展开上滑、选文字，点输入框，截图。
- **预期**：两次键盘弹出后，标题和「确定」「取消」都还在屏幕里，内容缩在键盘上方；没有整页被推到状态栏下面。

### ST-396 [P2] 鸿蒙：工具栏按钮页开着时在键盘上改了按钮位置，回来能看到，分屏时也不被盖掉
- **前提**：B0，鸿蒙。
- **操作**：设置 → 按键 → **工具栏按钮**，切到别的 App 调出键盘，展开工具栏，长按一个按钮 →「放到左边」；切回幽默输入法；再把另一个按钮拖到面板里。再把幽默输入法的这一页和另一个 App 分屏，点那个 App 的输入框调出键盘，长按另一个按钮 →「放到右边」，不离开分屏，直接在这一页把别的按钮拖一下，再把一个按钮隐藏。
- **预期**：切回来时那个按钮已经在「平时」那行左边，之前的撤销不见了；拖动另一个按钮后它还在左边。分屏时在键盘上放到右边的按钮，拖动、隐藏别的之后都还在右边。

### ST-397 [P2] 鸿蒙：基础模式时首页「在系统设置里打开幽默输入法」不打勾
- **前提**：B0，鸿蒙；在「设置 → 系统 → 输入法」里把幽默输入法改成「基础模式」，并且它仍是当前输入法（系统不让选时记阻塞）。
- **操作**：回首页看「开始使用」。
- **预期**：标题是「开始使用」；「选作当前输入法」打着勾；「在系统设置里打开幽默输入法」没打勾，说现在是「基础模式」、怎么换成「完整体验模式」，下面有「去系统设置」。

### ST-398 [P2] 宠物的动作里有「切换笔画/声调筛选」
- **前提**：B0，拼音全键盘，选用带宠物的主题（同 ST-249）；筛选方式是笔画。
- **操作**：**按键 → 按键字符和快捷键 → 宠物**，把 **轻点** 设成 **切换笔画/声调筛选**；回到输入框打 `ma`，停一秒，点一下宠物；等提示条消失（它可能盖住宠物）再点一下。
- **预期**：列表里有这一项，没有单个笔画和一声到四声。第一次点后提示条写「声调筛选」，第二次写「笔画筛选」；打的字还在。
- **Rust**：`pet_parity.rs`（`pet-offered.tsv`）；设备上手工跑。

### ST-400 [P2] 鸿蒙：选命令时停在打勾的那一页，选完回到原来的位置
- **前提**：B0，鸿蒙。
- **操作**：设置 → 按键 → **按键字符和快捷键**，点 q，往下滑到 **下滑** 卡片并展开，点 **命令** 旁边的 **换**，看停在哪个标签；左右滑、点标签各换一次页；选「笔画声调」里的「四声」，看对话框；再点 **换**，看标签页；返回，取消。**滑动列** 卡片点 **数字键盘** 一行，滑到底点 **加命令…**，看停在哪；返回看表单。**手势** 页点「两指上滑」（默认是无），换几个标签。横屏、系统字体最大、深色下各看一次。
- **预期**：第一次停在「光标」，「全选」打着勾；选完「四声」，对话框停在原来滑到的位置，**下滑** 卡片看得见，不跳回顶上；再点 **换** 停在「笔画声调」，打着勾的「四声」看得见，换到别的标签时「笔画声调」旁边还有圆点。「加命令…」和「两指上滑」没有打勾的命令，停在第一个标签；**无** 在标签上面打着勾，换到哪一页都看得见；从「加命令…」返回，表单还在底下。读屏念标签名、念选中没有，一行一站。

### ST-401 [P1] 鸿蒙：App 没在运行时从键盘打开它的页，页在最上面
- **前提**：B0，拼音九键，鸿蒙。
- **操作**：下面每一步之前都把幽默输入法从最近任务里划掉（脚本里 `aa force-stop`），在别的 App 里点输入框：① **⋯** → **主题**；② **⋯** → **设置**；③ 左边一列长按 → **编辑这一列…**，再点添加的输入框，截图。每次打开后按返回。
- **预期**：打开的就是那一页，不是盖在上面的首页；返回到首页。③ 里键盘弹出后，标题、「取消」「确定」都在屏幕里，内容缩在键盘上方。
- **ArkTS**：`AskedPage.test.ets`（先后顺序、连要两次只开一页）。

### ST-500 [P1] 鸿蒙：导出没写全时说失败，写明原来的文件还在不在
- **前提**：鸿蒙；导出到一个快满的位置（U 盘、剩几百 KB 的网盘都行；造不出记为阻塞）。
- **操作**：**备份与恢复** 里点 **备份全部**；再试导出主题、布局、词库、自定义短语、快速输入、常用词、语音写法。空间够时各做一次，把备份恢复回来。再覆盖一个已有的备份：空间明显不够时一次，写到一半拔掉盘一次；导出到网盘一次。
- **预期**：空间不够时说没有写、原来的文件没动，旧备份还能恢复；写到一半失败说没写全，留下的文件是空的，覆盖的写明「原来的文件已经被覆盖」；空间够时照常，备份能恢复。网盘上写好的文件不会被清空；它报的大小不对时，备份说「没能核对备份有没有写完整：在「从备份恢复」里选它…」，写着这次备份的时间；别的导出说「可能没写全，打开看一下」。
- **自动**：`entry/src/test/Files.test.ets`（写一半停下、同步时没空间都算失败并清空，写明旧文件还在不在；空间不够时不动旧文件；大小报得晚的不清空；一次只写一部分的接着写完）；真的存储满要在设备上试。

### ST-501 [P1] 鸿蒙：设置里的开关点整行都行，读屏念得出是哪一项
- **前提**：B0-设置，鸿蒙真机。
- **操作**：1. **通用输入**、**声音与振动**、**剪贴板**、**手势**、**大小与样式**、**工具栏按钮**、**快速输入**、**屏蔽生僻字**、**输入法**、**语音输入** 里各挑一个开关：点行里的字一次，点右边的开关一次。2. **双拼** 里开着简拼时点「按偏到键中间也纠」那一行。3. 打开系统的屏幕朗读，划过这几行，双击其中一行；**自定义短语** 里划过前面的勾选框。
- **预期**：1. 点字和点开关一样，各变一次，不会点一下变两次；退出再进来是最后的样子。2. 灰着，点了不变。3. 一行一站，念出名字、说明、开还是关，双击就切换；勾选框念出是哪一条短语。
- **自动**：没有；读屏念什么要在真机上试。

### ST-502 [P1] 鸿蒙：禁用动画、键盘动效在大小与样式里改，键盘照着做
- **前提**：B0-设置，鸿蒙真机；用一个带按键动效和宠物的主题（同 ST-249）。
- **操作**：1. **外观 → 大小与样式** 滑到最下面看 **动画** 两项。2. 打几个字，展开候选，点翻页键；左边滑动列滑到半格松手。3. 关掉 **键盘动效**，回到输入框（收起再弹出）重做 2。4. 打开 **键盘动效** 和 **禁用动画**，重做 2。5. 备份，恢复到安卓上看这两项。
- **预期**：1. 默认 **禁用动画** 关、**键盘动效** 开。2. 按键照主题渐变、缩放，宠物会动，翻页和滑动列滑过去。3. 按键、宠物不动；翻页还是滑过去。4. 都不动，翻页和滑动列直接到位；**键盘动效** 的开关还是开着。5. 和鸿蒙上一样。
- **自动**：`entry/src/test/FxSettings.test.ets`（两项各管什么）；画面在设备上看。

### ST-492 [P1] 关掉的词库、快速输入的开关和使用顺序跟着备份走，换平台也一样
- **前提**：B0-设置，导入两个词库。
- **操作**：关掉其中一个词库；**快速输入** 里加两条、用一次第二条、关掉「emoji」和「latex」两张自带的表；**备份全部**；在一台全新的手机上从它恢复，三个平台两两各来一次。再从一份 0.7.3 做的备份恢复到关了「emoji」的手机上。
- **预期**：两个词库都在，关着的还是关着；快速输入里两条都在、用过的那条排前面，「emoji」「latex」关着、第三张开着。没有自己的条目、只关了自带表的，开关也带过去。0.7.3 的备份里没有这些开关，手机上的不动。
- **JVM**：Rust `backup` 的 `what_is_turned_off_is_off_on_the_next_phone_too`、`the_switches_of_the_built_in_tables_go_without_a_phrase`、`a_backup_that_does_not_know_the_switches_leaves_the_phones`、`a_dictionary_turned_off_is_in_androids_backup_once`；设备上不跑。

### ST-493 [P1] 很多键的长按都加满了，备份照样带上；再多就不让存
- **前提**：B0-设置，**按键 → 按键字符和快捷键**。
- **操作**：给 20 个以上的字母键的长按各加十条五个字的短语；**备份全部**，在一台全新的手机上恢复。再一直加，直到「确定」时提示。
- **预期**：恢复后每个键的长按都是加过的，不是自带的。加起来超过 128 KB 时提示「所有键设的滑动或长按字符加起来太长，备份后恢复不了，这次没有保存。删短一些再试。」，对话框还开着，删几条后能存。备份带不走的设置，备份完写出是哪一项，用设置页上的名字（长按字符、滑动列）（iPhone、鸿蒙写「设置 (…)：取值太长或认不出，没有带上」；安卓自己恢复得了，写的是恢复到 iPhone 或鸿蒙手机时没有）。
- **JVM**：`PopupOverridesFragmentTest.Dialog.aLongPressPastWhatABackupRestoresIsRefused`、`RestoreTextsTest.aSettingTheBackupCouldNotTakeIsTold`；Rust `settings` 的 `every_keys_swipes_and_lists_take_up_to_128_kb`、`board` 的 `long_presses_past_what_a_backup_restores_are_refused_and_said`、`ffi-ios` 的 `a_value_no_backup_may_have_is_handed_on_for_it_to_refuse`；设备上不跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的单测 BackupTests `testASettingTheBackupCouldNotTakeIsNamedAsItsPageDoes`。

### ST-491 [P2] 添加输入法的框：一个输入法一行，名字挨着自己的说明
- **前提**：B0-设置，只有拼音。
- **操作**：**输入法**，点右下角 **+**，看列表；点「笔画」。再把系统字体调到最大、手机横过来，点 **+** 看。
- **预期**：每个输入法自成一行，名字在上，说明紧挨在下面，小一号、灰一点；行和行之间空得比名字和说明之间多，一眼分得出说明是谁的；按下时整行变色；点「笔画」就添加笔画。放不下时能滚动，右边一直有滚动条，最后一行下面留着空。读屏一行念一次，先名字后说明。**新增主题**、**新增布局** 的菜单、按键编辑器的 **插入变量** 和用户词库的 **导入的词** 里的行也是这样。
- **JVM**：`TwoLineItemTest`（行的文字、高度、间距和颜色，点一行添加的是它，横屏大字时滚动条不隐去）；设备上不跑。

### ST-410 [P2] 网页：给 AI 的技能包能下载、能用
- **不在 0.5.x 跑**：只在电脑浏览器和一个 AI 工具上手工跑，技能包随 Pages 站点发布后才能下载。
- **前提**：电脑上有 Node.js（用 24 版试过），和一个能用 Agent Skills 的 AI 工具（如 Claude Code）。
- **操作**：
  1. 用电脑宽度打开网页主题制作页，改一处；点最上面「让 AI 替你做主题」那一条的 **下载技能包**，关掉弹出的步骤；点 **怎么用**，看步骤，点 **复制**，粘贴到别处，关掉。再从 **新建主题** 里的那一条和 **帮助** 各打开一次步骤。手机宽度（竖着）再做一遍，横过来从 **帮助** 打开。
  2. 键盘布局页同样做一遍。
  3. 解压 zip，把 `youmo-theme-layout` 文件夹放进 AI 工具的技能文件夹，在一个空文件夹里对它说「给幽默输入法做一个海边的主题，深色也要」；再说「把 26 键的退格和回车挪到左边」。把得到的 `.theme`、`.layout` 导入手机。
- **预期**：两页给的是同一个 zip，下得下来，里面只有一个文件夹；点下载也弹出步骤。步骤在哪种宽度下都读得全、能滚动；按钮变成「已复制」，粘贴出来就是步骤里写的那句话，主题页说的是做主题，布局页说的是挪键。关掉步骤后，做到一半的草稿不变。AI 会用这个技能，做完跑检查、画出预览图自己看，交出文件并说怎么导入。两个文件都能导入，样子和预览图一样；两个键挪到了左边，打字中途也不跳走。
- **JVM**：没有；包里的内容、检查工具和打包由 `web/theme-maker/test/skill.test.mjs`（`node --test`）查，这一条手工跑。

### ST-480 [P1] 主题制作网页：起名字，保存后写着怎么放进手机
- **前提**：电脑浏览器打开 Pages 站点上的制作页（或按 ST-262 在本机组装的）；手机的 Chrome 也打开一次。
- **操作**：
  1. 在弹出的 **新建主题** 里，**名字** 填 `我的/主题`，点 **Material** 的卡片，点 **新建**；改成「海边」，再点 **新建**。
  2. 点 **文件**，再点一下页面别处；再点 **文件**，按 Esc。
  3. 点顶栏上的「海边」。
  4. **文件 › 保存 .theme**。
  5. **文件 › 新建…**，**选照片…** 选一张照片，点 **新建**，看 **背景** 页；去掉「键透出背景」的勾。
- **预期**：
  1. 第一次提示「名字 "我的/主题" 不能做文件名」，窗口还在；第二次开始，顶栏写「海边」。不填名字时叫「我的主题」。
  2. 菜单两次都收起。
  3. 到 **信息** 页，光标在名称里。
  4. 弹出「已保存 海边.theme」，写着电脑、安卓（打开幽默输入法 → 外观 → 主题 → 新增主题 → 导入主题文件）、鸿蒙、iPhone 各自怎么做，电脑上「在电脑上」排第一；安卓手机上「安卓」排第一，没有电脑那一条。
  5. 页上写着 iPhone 键盘不显示背景图；「键透出背景」开始时就勾着（键是半透明的），去掉勾后键变成不透明。
- **设备**：手工照做；规则由 `panels-smoke.mjs`（`newcomer.mjs`）和 `node --test web/theme-maker/test/maker.test.mjs` 查。

### ST-481 [P1] 主题制作网页：点哪个键就改哪个键
- **前提**：电脑浏览器打开制作页（同 ST-480），从 Material 新建，停在 **颜色** 页。
- **操作**：
  1. 点预览上的 q；键面颜色点 **单独改**，选红。
  2. 点 w，看键面颜色；点 **所有字母键**，再点 w。
  3. 点 ⌫，点 **所有键盘的 ⌫**，拖 **圆角**；换到 **九键**，先看写着选中了哪个键，再看它的 ⌫。
  4. 点 **更多…**，状态选 **按下**，再点 **更多…** 收起；点 **取消**。
- **预期**：
  1. 转到 **按键** 页，按下的是「只改 q」，旁边有「所有字母键」「全部键」「更多…」，q 有蓝框；改之前写着「跟「字母键底色」走」和它的颜色；改后只有 q 变红。
  2. w 仍跟着走；选过「所有字母键」后再点 w，又是「只改 w」。
  3. 换到九键后没有「选中的键：…」，也没有蓝框；每块键盘的 ⌫ 圆角都变。
  4. 收起后仍写着「只在：按下」；取消后没有了，再改就是平时的样子。
- **设备**：手工照做；规则由 `panels-smoke.mjs`（`newcomer.mjs`）查。

### ST-482 [P1] 主题制作网页：背景图垫到候选栏下面，字看不清时提醒
- **前提**：同 ST-480 打开制作页；一张上下颜色差别大的照片；安卓手机装着 0.7.3。
- **操作**：
  1. **新建… › 选照片…** 选这张照片，点 **新建**，看预览的候选栏和 **背景** 页的竖屏裁切框；保存，导入手机用上。
  2. 从 Material 新建，**颜色** 里把字母键的字改成 `#eeeeee`；保存，导入手机。
- **预期**：
  1. 候选栏下面也是照片，裁切框的上沿就是候选栏的上沿；手机上照片露出的部分、位置和预览一样。
  2. 页面下方「问题」里提醒「按键上的字可能不易看清（浅色版）」，仍可以保存；手机导入时说同一句。自带主题和示例都没有这条提醒。
- **设备**：网页手工照做，规则由 `panels-smoke.mjs`（`newcomer.mjs`）和 `node --test web/theme-maker/test/maker.test.mjs` 查；第 1、2 步的手机部分在设备上看。

### ST-483 [P1] 主题制作网页：用照片做的主题一开始就看得清
- **前提**：同 ST-480 打开制作页；两张照片：一张又有很亮又有很暗的地方，一张躺着的（要转 90° 才正）。
- **操作**：
  1. **新建… › 选照片…** 选第一张，点 **新建**；顶栏切浅色、深色看。
  2. **键底遮罩** 拖到 10%；点 **一键调清楚**。
  3. **换一张图片…** 选躺着的那张，点 **转 90°**。
  4. 保存，导入手机用上，切换手机的深色模式。
  5. 从 **系统取色** 新建，**背景** 选一张照片，**键底遮罩** 拖到 40%；撤销一次。
  6. 打开「换手机看」，**手机** 换一种，看「看得清」那个框；再把 **输入法** 换成英文，再看。
- **预期**：
  1. 点 **新建** 后窗口关上，看得见提示「照片已垫在键盘下面，字的颜色和键底按它调好了」；两版每个键的字、候选栏的字都好认，照片仍透得出来；框是绿的，写着「看得清」、最难认的是哪个键和对比度。
  2. 框变红，写「看不清」和是哪个键；点一下又变绿，回车键的颜色没变（上面的字本来就认得清）。
  3. 照片顺时针转正，裁切框跟着；存下的主题里的图是正的。
  4. 手机上和预览一样，都看得清。
  5. 预览里照片从键底下透出来，滑块停在 40%；撤销一次回到拖之前的样子。
  6. 每换一次都重新量，框里说的最难认的键是预览上看得见的键。
- **设备**：网页手工照做，规则由 `panels-smoke.mjs`（`newcomer.mjs`）和 `node --test web/theme-maker/test/form.test.mjs` 查；第 4 步在设备上看。

### ST-484 [P2] 主题制作网页：写错一处只提醒一条，点了到改它的地方
- **前提**：同 ST-480 打开制作页，从 Material 新建，打开 **源码**。
- **操作**：
  1. 把 `altKey` 的颜色写成 `red`，看 **问题**；点那一条。
  2. 改回来；在 `</theme>` 前加 `<style select="qwerty/q" radius="40dp"/>`；用 Tab 键走到那一条，按回车。
  3. 点那条旁边的 **源码第 N 行**。
  4. 把 `uat/fixtures/theme-sounds-icons/` 里的 `enter.svg` 加一个 `<circle r="4"/>`，和这个文件夹里别的文件打成一个 zip，改名 `.theme`，用 **文件 › 打开** 打开，看 **问题**。
- **预期**：
  1. 只有一条，中文写着「功能键底色」写的是 red、颜色该怎么写；点了到 **颜色** 页那一行，光标在里面。
  2. 写着 26 键的 q 的圆角、可以写 0 到 24dp；到 **按键** 页，「只改 q」，光标在 **圆角**。
  3. 到源码那一行。
  4. 写着「图标「enter.svg」用不了：里面有 <circle>，图标只能用 <svg>、<g>、<path>」，没有英文；点了到改图标的地方。
- **设备**：手工照做；规则由 `panels-smoke.mjs`（`newcomer.mjs`）和 `node --test web/theme-maker/test/form.test.mjs` 查。

### ST-485 [P2] 主题制作网页：配色里是中文名字，跟着走的颜色看得到、改得了
- **前提**：同 ST-480 打开制作页，从 Material 新建，停在 **颜色** 页。
- **操作**：
  1. 看每一行的名字；看「角标和小图标」那一行。
  2. 点它的色块选一个颜色。
  3. 点 **撤销**，把「功能键的字」改成红色。
- **预期**：
  1. 都是中文（字母键底色、候选字……），「角标和小图标」的色块是灰色（不是黑），能点，下面写「跟「功能键的字」走」。
  2. 角标变成新颜色，「跟…走」没有了。
  3. 功能键的字和角标一起变红。
- **设备**：手工照做；规则由 `panels-smoke.mjs`（`newcomer.mjs`）和 `node --test web/theme-maker/test/form.test.mjs` 查。

### ST-486 [P2] 主题制作网页：改什么，预览就显示什么；宠物画在预览上
- **前提**：同 ST-480 打开制作页，从 Material 新建；手边有一张方的 PNG 小图。
- **操作**：
  1. **按键** 页点 **更多…**，场景选 **横屏时**，状态选 **按下**，看预览和它下面的字；再点 **颜色**。
  2. 打开 **弹出**，部件选 **菜单**；打开 **面板和窗口**，部件选 **剪贴板的条目**、**悬浮外框**。
  3. 打开 **宠物**，「平时」选那张图，看键盘；位置改成 **站在键盘上面**、**候选栏右边**；再选 **站在键盘上面**，大小填 64，**换手机看** 里换横屏。
- **预期**：
  1. 预览变成横屏的键盘，键是按下的样子，下面写「预览现在是：横屏、按下的样子」；到 **颜色** 就变回竖屏、那行字没了。
  2. 预览上依次是菜单、剪贴板、悬浮的键盘。
  3. 图画在键盘右上角，40 dp 大；站在上面时脚踩键盘上沿、身子在键盘外；候选栏右边时栏里的按钮给它让出位置。把主题存了导进 App（0.7.0 以上），宠物在同样的地方。横屏上面放不下 64 dp 的：宠物缩到候选栏里，站在右边按钮的里面，候选词和按钮不和它叠在一起，和手机横过来一样。
- **设备**：手工照做；规则由 `panels-smoke.mjs`（`newcomer.mjs`）和 `node --test web/theme-maker/test/pet.test.mjs` 查。

### ST-487 [P1] 主题制作网页：五页标签，手机上好点，新建时看得到样子
- **前提**：手机浏览器和电脑浏览器各打开一次制作页；安卓手机装着 0.7.3。
- **操作**：
  1. 看 **新建主题** 里的示例和内置主题；点 **晚霞**，再点 **Nord**，点 **新建**。
  2. 手机：看最下面一排；点 **更多 → 动效**，再点 **‹ 更多**。
  3. 手机：点键盘下面的 **收起预览**，再点 **展开预览**；点 **26 键 ▾**，选 **九键**。
  4. 点 **保存**（最下面那个），改名字，点 **保存 .theme**，照着写的导入手机。
  5. 电脑：改一个颜色，按 Ctrl+S（Mac 上 ⌘S）。
- **预期**：
  1. 每个都画着它的小键盘；点一个只是选上它（框起来，写着「已选」），再点别的就换过去，点 **新建** 才开始，是 Nord。
  2. 五个：颜色、背景、按键、更多、保存；**更多** 是一列，每行写着里面有什么；进去后上面有名字，点 **‹ 更多** 回到那一列。按钮都有手指宽，不用左右滑着找。
  3. 收起后键盘不见了、编辑区变大，再点又回来；选九键后预览是九键，那一排自己收起。
  4. 写着「没有错误，可以保存」；存成改过的名字，导入后和预览一样。
  5. 存下 .theme，浏览器自己的「保存网页」没有弹出来。
- **设备**：手工照做；规则由 `panels-smoke.mjs`（`newcomer.mjs`）查。

### ST-488 [P2] 主题制作网页：一个键的样子复制给别的键、恢复原样；回车键写「发送」；候选词换字体
- **前提**：同 ST-480 打开制作页，从 Material 新建；一个 .ttf 字体文件；安卓手机装着 0.7.3。
- **操作**：
  1. 点 q，**键面颜色** 旁点 **单独改**，改成绿色；**更多…** 里状态选 **按下**，改成红色，再点「只在：按下」旁的 **取消**。
  2. 点 **复制样子到…**，在键盘上点 w、e、⌫，点 **完成**。
  3. 点 w，点 **恢复原样**；撤销。
  4. 点回车键，**更多 › 字和图标 › 回车键在「发送」「搜索」时画什么**，「发送」时选 **写字**；往下看 **换图标** 的 **键** 一组。
  5. **更多 › 候选栏**，部件选 **候选词**，**字体** 旁点 **上传字体…**，撤销一次，再上传一次。保存，导入手机，在聊天框里打字。
- **预期**：
  1. 只有 q 是绿的，按下是红的。
  2. 点过的键都有蓝框，写着「选了 3 个」；完成后 w、e、⌫ 和 q 一样，按下也是红的；同样再复制一遍，还是一样。
  3. w 和别的字母键一样了；撤销后又是绿的。
  4. 预览的回车键写着「发送」，预览下面写「预览现在是：要发送的框里」；图标表里每行画着图标、写着中文名字。
  5. 预览的候选词换了字体；撤销一次，字体文件和选用一起没了；手机上候选词是这个字体，聊天框里回车键写「发送」（聊天 App 让回车发送时），w、e、⌫ 和 q 一样。
- **设备**：手工照做；规则由 `panels-smoke.mjs`（`newcomer.mjs`）和 `node --test web/theme-maker/test/form.test.mjs` 查。

### ST-530 [P1] 主题给单个按键配的声音：每个键放自己的文件
- **前提**：B0-设置，debug 版；「下载」里有 `uat/tools/key_sounds_theme.py` 做的 `uat-key-sounds.theme`（26 键的 A–Z 各一个音，从 `a.wav` 到 `z.wav`；18 键的键和数字键盘的 0–9 共用它们；空格、回车、退格各一个，其余按键放 `tap.wav`）；按键音 **启用**，按键音音色 **跟随主题**。
- **操作**：导入，看确认框；选用；`adb logcat -c` 后弹出键盘，依次按 a、s、d、a、空格、退格、`123`，在数字键盘按 1。再选内置主题，按一个字母。
- **预期**：确认框的「带按键音」里有「单个按键」。logcat 的 `theme sound played` 依次是 `a.wav`、`s.wav`、`d.wav`、`a.wav`、`space.wav`、`backspace.wav`、`tap.wav`、`b.wav`，第一下就是自己的声音；每个文件只有一行 `theme sound … status=0`。换回内置主题后按键没有 `theme sound played`。
- **JVM**：`ThemeSoundsTest`、`ThemePackImportTest.singleKeysSoundsAreImportedKeptAndToldOf`；选哪个由 board 的 `key_sound` 测试查。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### ST-531 [P2] 按键音文件太多、太大的主题导入被拒
- **前提**：B0-设置；「下载」里有同一个脚本做的 `uat-key-sounds-files.theme`（65 个文件）、`uat-key-sounds-long.theme`（44 个，每个解码后 188 KB）、`uat-key-sounds-max.theme`（64 个，合计 7.7 MB）。
- **操作**：逐个导入。
- **预期**：前两个被拒绝，什么都不留下，提示分别说按键音文件超过 64 个、解码后加起来超过 8 MB；最后一个能导入，选用后打字正常、声音照放。
- **JVM**：`ThemePackImportTest.aThemeOfTooManyKeySoundsIsRefused`、`ThemeSoundsTest.filesPastTheLimitsAreNotLoaded`、`sounds_key_style.rs`。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### ST-532 [P2] 主题制作网页：给单个按键配声音
- **前提**：同 ST-480 打开制作页，从 Nord 新建；电脑上有 `a.wav`、`s.wav`、`nosuch.wav` 三个短声音；手机装着 0.8.0。
- **操作**：
  1. **更多 › 按键音**，在键盘上点 Q，**选文件…** 选 `a.wav`，点 **试听**。
  2. 先到 **背景** 选一张图片，再回 **按键音** 点 **选多个文件…**，三个一起选。
  3. 打开 **有自己声音的键**，去掉 Q 的。看最下面一行。
  4. 保存，导入手机，按 A、S、D。
- **预期**：
  1. Q 有蓝框，那一行写着它的文件，试听会响。
  2. 选文件的窗口里 `.wav` 选得了（不是只能选图片）；提示「配好 2 个。这块键盘上没有对得上的键：nosuch.wav」；A 和 Q 内容一样，用同一个文件。
  3. 列表里剩 A、S；最下面写着一共几个声音文件、解开后多大。
  4. A、S 各放自己的声音，D 放字母键的（没给字母键时放系统的）。
- **设备**：手工照做；规则由 `node --test web/theme-maker/test/form.test.mjs`、`maker.test.mjs` 和 `panels-smoke.mjs` 查。

### ST-533 [P1] 鸿蒙：主题给单个按键配的声音
- **前提**：鸿蒙模拟器，B0；`uat/tools/key_sounds_theme.py` 做的 `uat-key-sounds.theme`。
- **操作**：导入，看确认框；选用；按键音 **启用**，回到框里弹出键盘，先不按键看日志，再按 a、s、空格。再到 **布局** 里导入一块在网页布局编辑器里从 26 键改的布局（文件里是 `based-on="qwerty"`）、用上，按 a、s（听，真机）。
- **预期**：自己的布局上 A、S 也各是自己的音。确认框写「带按键音：字母键、空格、回车、退格、单个按键。」。键盘一弹出（还没按键）日志就有 `theme sounds: backspace,enter,letter,space keys=26`；按键照常打字。
- **鸿蒙**：设备上跑 `ST-533`（听不到声音，只核载进来的那行日志和确认框；自己的布局那一步在真机上手工听）；选哪个由 `ffi-ohos` 的 `fx::tests` 断言。

### ST-534 [P1] iOS：主题给单个按键配的声音
- **前提**：iOS 模拟器或 iPhone，B0；`uat-key-sounds.theme`。
- **操作**：导入，看确认框；选用；按键音 **启用**，弹出键盘看日志，再按 a、s、空格。再到 **布局** 里导入一块在网页布局编辑器里从 26 键改的布局（文件里是 `based-on="qwerty"`）、用上，按 a、s。最后换回内置主题按一个字母。
- **预期**：确认框写「带按键音：字母键、空格、回车、退格、单个按键。」。键盘弹出后不用按键，日志就有 `youmo theme sounds: backspace,enter,letter,space keys=26`；A、S 各是自己的音，自己的布局上也一样，连着快按不卡。
- **iOS**：选哪个由 `ffi-ios` 的 `fx_door::tests` 断言；声音在真机上听。

### ST-535 [P1] 在别的应用里点主题文件，用幽默输入法打开：先问，点了导入才装上
- **前提**：B0-设置（debug 包）。网页主题制作器存的一个 `.theme`（4.0）、它的一份不带扩展名的副本、0.5 导出的一个旧 `.theme`，都在「下载」里，照 ST-372 让 MediaStore 收进去。
- **操作**：A：在文件管理器里点 4.0 的 `.theme`，选 **幽默输入法**，看确认框点 **取消**；再点一次，点 **导入**。B：照 ST-372 的 B 用不带名字的 MediaStore 地址、`application/octet-stream` 打开没有扩展名的副本。C：点旧的 `.theme`，点 **取消**；再来一次，点 **导入**。D：强行停止应用后做一遍 A；再在 **剪贴板与表情** 页开着时回文件管理器做一遍 A。E：导入后进别的设置页再返回，转一下屏。
- **预期**：A、B：打开 **外观** 的 **主题** 页，弹出和「导入主题文件」一样的确认框（预览、名字、作者、版本、许可）；取消什么都不留，导入后列表里有它，正在用的主题不变。C：先问「您想导入这个主题吗？」，取消不留，导入后在列表里。D：应用没开着、停在别的页都一样。E：不再问。
- **Rust**：`a_theme_by_its_first_entry_a_layout_by_its_root_then_by_their_names`（`youmo-backup` 的 `opened_file`）。
- **JVM**：`DictionaryIntentFilterTest.aThemeOrLayoutIsOfferedTheAppHoweverItIsSent`（哪些地址和类型会列出应用，哪些不列）、`OpenedLooksUatTest.aThemePackIsShownAndComesInOnlyByTheUsersTap`、`OpenedLooksUatTest.anOlderThemeIsAskedAboutTooWhereAnotherAppOpensIt`、`OpenedLooksUatTest.aLayoutStartsTheAppAndOneOpensOverAnotherPage`。
- **设备**：手工，安卓 10 和 17 各一遍；再从 Chrome 的下载、QQ、微信里点一遍，看列不列出幽默输入法。

### ST-536 [P1] 在别的应用里点布局文件，用幽默输入法打开：到布局页先问
- **前提**：同 ST-535；`web/theme-maker/examples/layouts/azerty.layout` 和它不带扩展名的副本。
- **操作**：点 `.layout`，选 **幽默输入法**，看确认框点 **取消**；再点一次，点 **导入**。没有扩展名的照 ST-535 的 B 打开。
- **预期**：打开 **外观** 的 **布局** 页，弹出「导入布局文件」一样的确认框（预览、能用在哪、要注意的地方）；取消什么都不留，导入后在列表里，照旧问要不要现在就用。
- **JVM**：`OpenedLooksUatTest.aLayoutIsAskedAboutOnItsTab`（内容怎么认见 ST-535 的 Rust 用例）、`DictionaryIntentFilterTest.aThemeOrLayoutIsOfferedTheAppHoweverItIsSent`。
- **设备**：手工，同 ST-535；Chrome 从网页布局编辑器下载的，看存下来的名字还是不是 `.layout`。

### ST-537 [P1] 打开的文件不对、打不开、连着打开两个
- **前提**：同 ST-535。
- **操作**：A：把 `notes.md` 改名 `a.theme` 打开；一个超过 64 KB 的 `a.layout` 打开。B：打开一个已经删掉的 `.theme` 的地址。C：没有名字、内容也不是主题或布局的打开。D：打开一个主题，确认框还在时回文件管理器再打开一个布局；导入它，「现在就用在」还在时再打开一个主题，取消，点那个旧框原来的位置。E：确认框还在时转屏。F：手机上有同名的 3.0 主题时再打开它。
- **预期**：A：到 **外观** 页说导入出错和原因（不是主题、文件太大），什么都不留。B：同样由主题的导入说打不开。C：提示「不是能导入的文件」。D：前一个的确认框收起，只问后一个；前一个没装上；「现在就用在」也跟着它那一页收起。E：转过来再问一次，取消后再转不再问。F：标题写着主题名，下面写「会替换你已有的同名主题。」。都不闪退。
- **JVM**：`OpenedLooksUatTest.aFileOnlyNamedAsOneIsRefusedByItsImport`、`OpenedLooksUatTest.ofTwoOpenedQuicklyTheLastIsAskedAbout`、`OpenedLooksUatTest.theQuestionAfterAnImportGoesWithItsPage`、`OpenedLooksUatTest.aFileNotYetAnsweredIsAskedAboutAgainAfterATurn`、`OpenedLooksUatTest.anOlderThemeIsAskedAboutTooWhereAnotherAppOpensIt`；设备上手工看一遍 D。

### ST-561 [P2] 带单个按键声音的主题导入 0.7.3：照常能用，只是没有单个按键的声音
- **前提**：装 0.7.3 正式包和它的文字包，设为当前键盘；「下载」里有 `uat/tools/key_sounds_theme.py` 做的 `uat-key-sounds.theme`；按键音 **启用**，按键音音色 **跟随主题**。
- **操作**：导入，看确认框；选用；弹出键盘，按 a、s、空格、回车、退格、`123`，再打 n i h a o 空格。
- **预期**：导入得了，确认框里「注意：」下面有一条英文的 `<sound key="keys"> is not supported by this version, ignored`（0.7.3 没有翻译）；按键按五类放主题的声音，a 和 s 是同一个声音；打字正常，出「你好」，没有崩溃。

### ST-580 [P0] 鸿蒙：编码行浮在键盘上方，打字时出现，点得到，应用不跳动
- **前提**：鸿蒙，B0（**编码行** 是默认的「浮在键盘上方」）；输入测试台「聊天」页。
- **操作**：点 `chat_clear`，没打字时看键盘顶；打 nihao，看拼音在哪；点拼音 ni 和 hao 之间，点 ⌫；清空，打 nihao 空格；再打 nihao，编码行还在时点「发送」。
- **预期**：没打字时没有编码行；打字时拼音在候选栏左上角外面的一小条里，宽度跟着字，盖在应用上，应用的框没动；点中间光标移过去，⌫ 删的是光标前面的字母；上屏后那一条没了；编码行旁边点的是应用，「发送」记到一次。

### ST-581 [P0] 鸿蒙：输入法页新装时两个，可添加的七个、五笔在最前，没有九键；九键一栏没有长按入口
- **前提**：鸿蒙，B0。
- **操作**：**设置 → 输入法 → 输入法**，看列表；点添加，看可添加的；点第一个；拼音和英文的键盘都换成九键，回 **输入法**，看「九键」一栏；打开 **按键 → 按键字符和快捷键** 的九键页，点 5。
- **预期**：列表里是拼音、英文；可添加的有七个，五笔在最前、笔画在最后，没有九键拼音；点了以后列表最下面多了五笔；都没用九键时没有「九键」一栏，用了以后那一栏里只有连按选字母、九键英文打法、按键字母，没有改长按的入口；**按键字符和快捷键** 的九键页里点 5，弹窗里能改长按。

### ST-560 [P1] 主题制作、布局制作网页：最上面「做主题」「做键盘」两个标签，换过去再回来接着做
- **前提**：手机浏览器（竖着、横着）和电脑浏览器各做一次；两边都没有旧草稿（有就在询问里点 **丢弃草稿**）。
- **操作**：
  1. 打开制作页，**新建主题** 开着时点上面的 **做键盘**，再点 **做主题**。
  2. 新建一个主题，名字写「海边」，**背景** 里选一张手机拍的大照片，照片刚选好就点 **做键盘**。
  3. 新建一块键盘，改名「我的排法」，马上点 **做主题**；再点 **做键盘**。
  4. 新建另一块键盘，什么都不改，点 **做主题**，再点 **做键盘**，点 ↶；再改个名字，点浏览器的 **后退**，再点 **做键盘**。
  5. 刷新页面；另外用鼠标中键点 **做主题**（手机上长按，在新标签页打开）。
  6. 电脑系统换成深色，来回点两个标签，看有没有闪白、上面几排有没有跳。
  7. 在 **更多 › 按键音** 点 **选多个文件…** 选几个声音，选好马上点 **做键盘**，再点 **做主题**，看 **有自己声音的键**。
- **预期**：
  1. 标签一直在最上面同一个地方，**新建** 开着时也能点；换过去是那一页的 **新建**，亮着的是现在这一页。
  2. 点了以后等照片处理完再换过去。
  3. 回到「海边」，照片在；再回到「我的排法」。都不问要不要恢复，也不弹 **新建**，停在离开时的那一页。
  4. 回来还是刚新建的那块；撤销后是「我的排法」；后退再过来，是刚改了名字的那块。
  5. 刷新、新标签页里都先问要不要恢复草稿。
  6. 不闪白，标签、顶栏、技能那条横幅在两页上一样高、一样的位置。手机竖着时标签单独一排，横着时和顶栏在同一排，预览不变矮。
  7. 选的声音都在，一个不少。
- **设备**：手工照做；存不下时先问、两个窗口、回来打不开时先问、焦点、五种大小由 `tabs-smoke.mjs` 查。

### ST-570 [P1] 工具栏占满编码行：不打字时工具栏用上编码行空着的地方，打字时还给它
- **前提**：B0；**外观 → 大小与样式 → 编码行** 选 **嵌在键盘里**；浅色、深色主题各做一次。
- **操作**：
  1. 打开 **工具栏占满编码行**，回到框里，不打字看工具栏；点最左边的 **>** 展开，再收起；点图标上方编码行原来空着的那一截。
  2. 打一个字母，再打几个；删光。
  3. 关掉开关再看一遍。
- **预期**：
  1. 工具栏从编码行上沿到按键上沿一整条，图标一样大、上下居中，最右边的 **⌄** 也是；图标上方那一截也点得到按钮。
  2. 打第一个字母起，编码行和候选栏都在原来的位置；删光后工具栏马上又占满。来回换时键盘不变高、按键不动。
  3. 和以前一样：工具栏上面空一行，图标在下面那一行里居中。
- **JVM**：`ToolbarFillsUatTest.nothingTypedTheToolbarFillsTheRowAndGivesItBackFromTheFirstLetter`；什么时候占满由 Rust `the_toolbar_fills_the_row_only_while_it_is_empty_in_the_keyboard_and_the_toolbar_is_shown` 断言，鸿蒙用同一条规则。背景有没有接缝、换的时候闪不闪要眼看，见 ST-576。

### ST-571 [P2] 工具栏占满编码行：14 键的编码行高一些，也整行占满
- **前提**：B0；编码行 **嵌在键盘里**，**工具栏占满编码行** 开着；拼音的 **键盘** 选 **14 键**。
- **操作**：不打字看工具栏；打 `ni`，删光。
- **预期**：不打字时工具栏占满 32 dp 高的编码行和下面一行，图标居中；打字时编码、音节条和候选都在原来的位置；键盘高度不变。
- **JVM**：`ToolbarFillsUatTest.theTallRowOfFourteenKeysIsFilledWhole`。

### ST-572 [P1] 工具栏占满编码行：栏上不是工具栏、编码行里有字、编码行浮着时都不变
- **前提**：B0；编码行 **嵌在键盘里**，**工具栏占满编码行** 开着。
- **操作**：上屏一个词等联想出来；长按 **123**，编码行出「Unicode：」，先不打字，看一眼后退出；复制一段字看剪贴板提示；编码行改成 **浮在键盘上方**，看工具栏。
- **预期**：联想、剪贴板提示都在原来那一行，上面的编码行空着；编码行里有字时下面那一行也在原来的位置，不往上占；浮在键盘上方时和没开一样。
- **JVM**：`ToolbarFillsUatTest.candidatesWithNothingTypedAndARowOverTheAppLeaveTheBarAsItIs`、`ToolbarFillsUatTest.aClipsHintAndTheNumbersLeaveTheBarAsItIsTillTheyAreGone`（剪贴板提示、数字行）。

### ST-573 [P2] 工具栏占满编码行：编码行嵌在键盘里才能开
- **前提**：B0。
- **操作**：**外观 → 大小与样式**，看 **编码行** 下面的 **工具栏占满编码行**；编码行换成 **嵌在键盘里** 再看。
- **预期**：默认关着；编码行浮着或在输入框里时这一行是灰的、点不动，嵌在键盘里时能点。
- **JVM**：`KeyboardStyleSettingsUatTest.theToolbarFillsTheCodeRowOnlyWhereTheRowIsInTheKeyboard`。

### ST-574 [P1] iPhone：工具栏占满编码行
- **前提**：B0，iPhone；编码行 **矮一点**、**高一点** 各一次。
- **操作**：
  1. **外观 → 大小与样式** 看 **工具栏占满编码行**；关着时不打字看工具栏，展开、收起；点图标上方那一截。
  2. 打 `nihao`，看右边的 **⌄**；删光。
  3. 打开开关，再做一遍。
  4. 开关开着、关着各一次：点 **123** 打 `3+3` 看算式结果，点它上方空着的那一截；上屏「你好」看联想，再点 **×** 收掉。邮箱框里看地址建议；再到 **按键 → 工具栏按钮** 关掉 **显示展开按钮**、打开 **按钮均匀排开**，回邮箱框看建议，点它上方空着的那一截；再清空，点左边的箭头收掉建议。做完点 **恢复默认**。
  5. 换宠物在候选栏右端的 `fx-bar.theme`，再换宠物站在键盘上面的 `fx-above.theme`（都由 `ios/tools/fx-theme.py uat/fixtures/theme-sounds-icons <目录>` 做），开关开着、关着各看一次：不打字看宠物，打 `ni`，删光。
- **预期**：
  1. 默认关着，编码行选哪种都能点。关着时工具栏的图标（最右边的收起键盘也是）在候选栏那一行里居中，上面的编码行空着，点空着的那一截也点得到下面的按钮。
  2. 编码在上、候选在下，**⌄** 和候选一样高；删光后工具栏回到原来的位置，栏高一直不变。
  3. 不打字时图标在两行中间上下居中；打字时和关着一模一样。
  4. 算式结果、联想和盖住整条栏的地址建议都在候选那一行，上面的编码行空着，右边的按钮和它们一样高；点算式、地址建议上方空着的那一截也选中它。没有均匀排开时，地址建议在按钮旁边，和按钮一样高。收掉以后图标回到开关定的位置。
  5. 不打字时宠物和图标在同一条中线上；打字时和候选一样高；删光又回去。宠物和安卓一样比候选那一行矮 4 pt（`fx-bar` 这种本来就在栏右端的，主题写的更小就照主题的），所以一直整个在栏里：打字时不伸进上面的编码行，什么时候都不压着下面的按键，点最上面一排键的上沿打出的是键。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 LooksHarnessTests 的 testTheToolbarFillsTheEmptyCodeRowWhereAsked、testWhatStandsForTheToolbarStaysOnTheCandidatesLine（开关两种状态下的算式结果、地址建议、联想）、testAPetInTheBarIsLevelWithWhatIsBesideIt（栏里的宠物）；设置那一行见单测 SettingValuesTests 的 testTheToolbarFillsWhicheverTheCodeRow。

### ST-575 [P1] 鸿蒙：工具栏占满编码行
- **前提**：B0，鸿蒙，全键盘；编码行 **嵌在键盘里**。
- **操作**：**工具栏占满编码行** 关着看工具栏；打开再看；点图标上方那一截；打 `nihao`，删光；上屏「你好」等联想出来；清空，复制一段字看剪贴板提示；按 TB-321 打开悬浮键盘看工具栏，和关掉这个开关时比；放回底部。打 `3+3` 看算式结果；打开 **文本编辑**；**按键 → 工具栏按钮** 里关掉 **显示展开按钮**、打开 **按钮均匀排开**，在邮箱框里移动光标让地址建议出来又消失，做完点 **恢复默认**；**始终显示悬浮条** 打开、**悬浮键盘拖动条** 选上面，看工具栏，按住拖动条。
- **预期**：开着时工具栏的按钮往上高出一行编码行，下沿不动，图标上下居中；图标上方也点得到；打字时编码行和候选栏在原来的位置，删光又占满。联想、剪贴板提示都在打字时候选的那一行，上面的编码行空着。悬浮时和关着开关一样高、图标不上移；放回底部又占满。算式结果、文本编辑的标题各在自己那一行；地址建议出来时在候选那一行，消失后又占满。拖动条在上面时工具栏和关着开关一样，条看得见，按住能把键盘拖成悬浮。
- **鸿蒙**：设备上跑 `ST-575`（剪贴板提示、算式、文本编辑、地址、拖动条这几步手工）；harness `aStripOnTopKeepsTheToolbarOffTheCodeRow`、`aToolbarThatFillsTheRowFollowsTheAddresses`；背景有没有接缝看截图和 ST-576。

### ST-576 [P2] 工具栏占满编码行：照片背景没有接缝，栏里的宠物和长按菜单不错位
- **前提**：B0，安卓和鸿蒙；编码行 **嵌在键盘里**，**工具栏占满编码行** 开着；两个主题：主题制作网页的示例「夜湖（图片背景）」保存出来的 `.theme`（照片背景，候选栏有自己的底色）；`uat-pet-bar.theme`（安卓见 MN-30；鸿蒙把安卓「下载」里的这个文件传过去导入）。
- **操作**：
  1. 用「夜湖」，浅色、深色各一次：不打字看键盘，打 `ni`，删光，来回几次。
  2. 展开工具栏，长按 **剪贴板**；关掉开关再长按一次。
  3. 用 `uat-pet-bar.theme`：不打字看宠物，打 `ni`，删光。
  4. 换成悬浮键盘、单手、横屏各看一眼（鸿蒙悬浮时开关不起作用，见 ST-575）。
- **预期**：
  1. 照片从编码行、栏到按键是连着的一张，栏底色铺满工具栏，都没有接缝；换的时候不闪、照片不跳。
  2. 安卓的菜单贴着按钮、整个看得见，不盖住按着的图标：开在按钮下面时和关着开关时一样高；下面放不下、开在上面时比关着时高出一行编码行（按钮往上长了）。鸿蒙的菜单铺满按键那一块，开着、关着一样。
  3. 不打字时宠物和图标在同一条中线上，不压着按钮；打第一个字母起回到候选那一行，删光又上去。
  4. 图标上下居中，按键不挪。
- **设备**：手工看。

### ST-542 [P1] 长按菜单画成键盘上弹出的样子
- **前提**：B0-设置，**按键 → 按键字符和快捷键 → 九键**。
- **操作**：点 5 键；看长按菜单；点 K；点 **确定**。再点开 5，不点字符，点 **右移**；再一直点 **删除** 到删光；点 **确定**，回测试页长按 5、上滑 5；再点开 5 点 **恢复此键默认**。
- **预期**：长按菜单和键盘上长按 5 弹出的一样：`#`、`(`、`)` 在上面一行，J K L 5 j k l 在下面一行，首选是强调色、在 5 键正上方，5 键和旁边的键淡淡地画在下面。下面写「和键盘上弹出的一样排，手指下的是首选」。点 K 后它描一圈边，写「选中了「K」。按住它拖到别的字上，两个字换位置」；六个按钮在原位没动，做不了的是灰的。只看不改，确定后什么也没存。打开时选中的就是首选（描着一圈边，**删除** 是亮的）；右移后 5 和右边的字换了位置，那个字成了首选；图里 5 键角上的字跟着首选变；每一项都能删，首选也是，删一个后选中手指下的下一个；删光时下面只写「长按这个键不弹出字符。」，不再说手指下的是首选；删光后长按 5 不弹出字符，上滑 5 等于点 5；恢复默认后和原来一样。
- **JVM**：`MenuStageTest.theNineKeysFiveIsAsItPopsUp`、`.theCornerIsTheFirstAsItIsEdited`、`PopupOverridesFragmentTest.theFirstTooIsMovedAndEveryItemDeleted`；字号 150%、小屏 200%、英文深色：`MenuStageTest.inLargeText`、`onTheSmallestScreenInTheLargestText`、`inEnglishAtNight`（整个弹出都在框里，行不被截断，按钮不挪）；和键盘弹出的排法一样由 lib/engine-rs 的 `menu_editor` 测试断言。
- **鸿蒙**、**iOS**：ST-540、ST-541。

### ST-543 [P1] 长按菜单：拖到别的字上，两个字换位置
- **前提**：同 ST-542，点开九键 5。
- **操作**：按住 K，等它浮起来，拖到 l 上松手；再按住一个字拖到空处松手；**确定** 后再点开 5。
- **预期**：K 和 l 换了位置，别的字都没动；拖到空处的回到原位。再点开还是换过的样子，键盘上长按 5 弹出的也是。
- **JVM**：`MenuStageTest.aDragSwapsTheTwoAlone`；随机列表上每个动作只动该动的由 lib/engine-rs 的 `menu_editor_tests::an_action_moves_only_what_it_should` 断言。

### ST-544 [P2] 长按菜单：字母和符号不互换
- **前提**：同 ST-542，点开九键 5。
- **操作**：按住 K 拖到上面一行的 `#` 上松手；**确定**。
- **预期**：K 弹回原位，下面写「字母和数字在最下面一行，符号在上面」，列表没变，什么也没存。
- **JVM**：`MenuStageTest.aLetterDroppedOnASymbolSpringsBack`

### ST-538 [P2] 长按菜单：读屏时不用拖也能挪
- **前提**：B0-设置，九键 5 的长按有三行以上（添加 `! ? * + = / : ; ~`）；开着 TalkBack。
- **操作**：点开 5，逐个听；对最上面一行的一个符号用操作菜单里的 **下移**、**上移**、**设为首选**、**删除**。
- **预期**：每个字念出它自己、第几行、左起第几个，首选的念「首选」。下移后它到下面一行，上移又回来，都接着念新位置；最上面一行没有 **上移**。
- **JVM**：`MenuStageTest.movesWithoutADrag`；TalkBack 怎么念在设备上听。

### ST-539 [P2] 长按菜单：靠屏幕边的键
- **前提**：B0-设置，**按键字符和快捷键 → 全键盘**。
- **操作**：点 q，在添加框填 `① ②` 点 **添加**。
- **预期**：弹出从 q 上面往右排，和键盘上的一样，整个看得见；加进来的字和符号排在一起，原来的字不动，选中的是最后加的 ②。
- **JVM**：`MenuStageTest.aKeyByTheEdge`

### ST-540 [P1] 鸿蒙：长按菜单画成弹出的样子、拖动换位
- **前提**：鸿蒙手机，B0，**按键 → 按键字符和快捷键 → 九键**。
- **操作**：点 5；点 K；按住 K 拖到 l 上松手；按住 K 拖到 `#` 上松手；开着屏幕朗读再点开，逐个听，选中一个符号点 **上移**、**下移**。系统字号调到最大再看一遍。在键盘上长按 5，滑到最上面的铅笔松手，看直接打开的这一页。
- **预期**：和 ST-542 到 ST-544、ST-538 一样；刚打开、添加字符以后、关掉再打开，字都在自己那一格正中；从铅笔打开的也画成弹出的样子，不是一排格子；字号最大、改过这个键时，**恢复此键默认** 放不下就省略，**取消**、**确定** 是完整的；拖着的时候页面不跟着滚；开着屏幕朗读时多出 **上移**、**下移** 两个按钮。
- **鸿蒙**：排法和挪动由 lib/engine-rs 的测试断言，看得见的部分和读屏在真机上看。

### ST-740 [P1] 鸿蒙：长按菜单里的字在格子正中
- **前提**：鸿蒙，B0，**按键 → 按键字符和快捷键 → 九键**。
- **操作**：点 5；添加字符 `M W`；**确定** 后再点开 5。
- **预期**：三次看到的字都在自己那一格正中（量字的墨迹，左右上下偏不超过格子的 8%），不偏右、不偏上。

### ST-541 [P1] iOS：长按菜单画成弹出的样子、拖动换位
- **前提**：iPhone，B0，**按键 → 按键字符和快捷键 → 九键**。
- **操作**：点 5；点 K；按住 K 拖到 l 上松手；按住 K 拖到 `#` 上松手；开着旁白再点开，逐个听，用操作里的 **左移**、**下移**、**设为首选**。字号调到最大、换深色再看一遍。
- **预期**：和 ST-542 到 ST-544、ST-538 一样；拖着的时候表单不跟着滚。
- **iOS**：`ffi-ios` 的 `swipe_door::tests::a_long_press_is_edited_where_it_pops_up` 断言排法和换位；看得见的部分和旁白在真机上看。

### ST-600 [P1] [共用] 从 0.8.0 升级：布局里写的长按、滑动存进 App 的设置，只存一次
- **前提**：装着 0.8.0，B0-设置；「下载」里有 `uat/fixtures/layouts/uat-names.layout`。
- **操作**：在 0.8.0 导入它并给拼音用上，看 `哈` 上滑打出「哈哈」、长按有「嘿」；升级到这一版，在测试页对 `哈` 上滑、长按；**按键 → 按键字符和快捷键 → UAT 键名** 点 `哈`，看上滑和长按菜单，把上滑改成「无」；杀掉应用再开，看 `哈` 的上滑。
- **预期**：升级后 `哈` 的上滑、长按和 0.8.0 一样，设置里是「改过」的样子；改成「无」以后重开还是「无」，不再变回「哈哈」。和 App 同名的 `WE` 不变。iPhone 没开完全访问、升级后先打字再到 App 里改，键盘下次弹出就按改的来。
- **JVM**：`AppPrefsTest`（只存一次、不盖用户设过的、没存过设置的手机、有布局读不出时下次再存）、`LayoutListFragmentTest`（读不出的布局写明它挡着别的，删掉它别的就存进来）、youmo-board 的 `a_files_long_press_and_swipes_are_the_users_once`；iPhone `SettingsMigrationTests`、`ReadOnlySettingsTests`；鸿蒙 youmo-engine-ohos 的 `what_a_layout_wrote_held_or_swiped_is_moved_once_and_never_from_one_unread`、键盘测试框架的 `RestoresHarness/whatALayoutWroteIsReadOnceForTheKeyboard`。

### ST-601 [P1] [共用] 恢复 0.8.0 的备份：布局里写的长按、滑动照旧能用
- **前提**：0.8.0 上按 ST-600 用着 `uat-names.layout`，**备份全部** 存一份；另一台是这一版。
- **操作**：在这一版 **从备份恢复** 选它；重开后对 `哈` 上滑、长按；再恢复一次同一份备份，再看。
- **预期**：两次都打得出「哈哈」「嘿」；备份里用户给别的键设的长按、滑动照备份。
- **JVM**：youmo-board 的 `nothing_of_the_users_is_written_over`、`AppPrefsTest`、iPhone `SettingsMigrationTests`。

### ST-602 [P1] [共用] 300 个键的布局：能导入、能打字，0.8.0 说需要更新
- **前提**：B0-设置；`python3 uat/fixtures/layouts/many.py 300 > many-300.layout` 做一份 300 个键的布局放进「下载」。
- **操作**：**外观 → 布局 → + → 导入布局文件** 选它，给拼音用上，打几个字；在 0.8.0 上导入同一个文件。
- **预期**：这一版导入、画出来、打字都正常。0.8.0 不导入，写着「需要幽默输入法 0.8.1 或更新（min-app）」，不闪退。
- **JVM**：youmo-scene 的 `a_row_wider_than_the_board_is_squeezed_told_and_asks_for_081`；画出来的时间见 specs/keys.md。

### ST-603 [P2] [共用] 从 0.8.0 升级，手机上有很多写满长按、滑动的布局
- **前提**：装着 0.8.0，导入过十个以上写了长按、滑动的布局，拼音用着其中一个。
- **操作**：升级到这一版，在拼音里长按、上滑几个键；**按键 → 按键字符和快捷键** 给另一个键加长按字符，点 **确定**。
- **预期**：打开应用不卡；拼音用着的布局，长按、上滑和 0.8.0 一样；加得进，不提示「加起来太长」。
- **JVM**：youmo-board 的 `ten_full_layouts_are_moved_whole_and_the_user_can_add_more`、`past_the_room_the_layouts_in_use_are_moved_and_the_users_own_still_fit`。

### ST-652 [P2] [共用] 从没改过按键时，打开一个键什么都不改点确定，不提示已修改
- **前提**：iPhone 或鸿蒙，刚装好，没改过按键。
- **操作**：**按键字符和快捷键** 里点一个键，不改，点 **确定**；再点正在用的那个预设。
- **预期**：都不出「已修改」，**撤销** 是灰的。改了上滑再确定才提示。
- **JVM**：`cargo test`：`swipe_editor_tests.rs` 的 `ok_with_nothing_changed_is_no_change_before_anything_was_stored`。

### ST-590 [P1] 鸿蒙：输入法列表拖动改顺序，删了能撤销
- **前提**：鸿蒙，**设置 → 输入法** 里有拼音、英文、五笔三个。
- **操作**：按住「五笔」那一行拖到最上面松手；点「英文」的 **删除**；点底下的 **撤销**。
- **预期**：拖完五笔在第一个，回键盘点 🌐 按新顺序切；删了出「已移除 英文」和 **撤销**，5 秒后自己收起；撤销后英文回到原来那一位。
- **单测**：顺序怎么变由 `harmony/entry/src/test/Settings.test.ets` 断言（拖动、撤销回原位）；拖动本身手工看。

### ST-591 [P1] 鸿蒙：「关于」的几栏和开发者页
- **前提**：鸿蒙，带 `UAT=1` 的测试包。
- **操作**：打开 **设置 → 关于**，看几栏；点 **开发者**，打开 **编辑器信息检查器**，回首页点「网址」框，再回开发者页看；点 **实时日志**，点 **清空**；关掉检查器。
- **预期**：关于里有基础数据、本机处理器（「X档 · N 核 … · 内核 …」）、提交时间、构建 Git 哈希；开发者页写「引擎出错（panic）0 次」；检查器列出 inputPattern「URI (6)」；日志里有键盘记的 `field: pattern=6`，没有打的字；关掉检查器后那几行没了。
- **单测**：日志里不留字由 youmo-engine-ohos 的 `journal` 测试断言。

### ST-653 [P1] 设置的对话框里打了字，从键盘 ⋯ 开别的页先问
- **前提**：**通用输入 → 网址和邮箱 → 邮箱后缀**，点 +，打 work.cn。
- **操作**：键盘 **⋯** 里点 **按键设置**；点 **继续编辑**；再来一次，点 **放弃**。没打字时再试一次。打了字时转屏。**学习备份** 点一份备份、**备份与恢复** 选一份备份，停在询问的框上也这样开别的页。
- **预期**：先问要不要放弃这次的修改；继续编辑：页面和对话框都在；放弃：换到按键页，对话框跟着关。没打字的直接换页，没有对话框留在新页面上。转屏后对话框和打的字都在（自定义短语也一样）。询问的框跟着页面关，不留在新页面上。常用词、语音写法、用户词库、九键字母页的对话框也都这样；搜索框里打的字转屏后也在。
- **JVM**：`PageLeftWithTypingTest`；设备上不跑。
- **鸿蒙**：从键盘开的页放在有字的那一页上面，返回时字和对话框都在；从别的应用打开文件也一样。harness `OpenedHarness/aPageHalfTypedStaysUnderTheOneOpened`。

### ST-654 [P2] 开源许可：Rust 库和键盘图标都在，点开看全文
- **前提**：**关于 → 开源许可**。
- **操作**：往下翻到 ed25519-dalek，点开。
- **预期**：有「键盘图标：Material Icons」一行；每个 Rust 库一行，点开是许可全文，下面有 **打开网站**。
- **JVM**：`LicensePageUatTest.aRustLibrarysLicenceIsShownWhole`、app/licenses `test_licenses.py`；设备上不跑。
- **鸿蒙**：harness `CommonHarness/theLicencesListTheRustLibrariesAndTheKeysIcons`。

### ST-670 [P1] iPhone：主题的 ⋯ 里有信息、导出、删除，导入前看得到样子
- **前提**：iPhone，一个带背景图、没有布局的 .theme 文件。
- **操作**：导入它，看确认的那一页，点 **导入**；**设置 → 外观** 里点它下面的 **⋯ → 信息**；再点 **⋯ → 删除**，确认。
- **预期**：确认页最上面是用它画的键盘，没有 **一起导入**；信息写着名字、主题格式，和图；删掉后没有了。内置主题没有 **⋯**。
- **iPhone**：`testThemeInformation`、`ThemesTests` 的 `testAnImportIsAskedWithItsPicture`、`testACardTellsOfItsTheme`。

### ST-671 [P1] iPhone：App 横过来用
- **前提**：iPhone，锁定竖屏关着。
- **操作**：把手机横过来，看首页、**外观**、**大小与样式**、**关于**；再竖回来。
- **预期**：都跟着转，行和字没有被刘海挡住；**大小与样式** 的预览在左边、行在右边，能滚能点。
- **iPhone**：`testTheAppTurned`。

### ST-672 [P1] iPhone：「关于」的版本几栏，内置数据超过半年的提醒
- **前提**：iPhone。
- **操作**：打开 **设置 → 关于**；把手机日期往后调一年，重开 App 看首页。
- **预期**：有基础数据、提交时间、构建 Git 哈希（点了打开那次提交的页面）；首页最上面写「这一版已超过半年」「新词随新版本发布，到 App Store 看看有没有更新」；日期调回来后没有了。
- **iPhone**：`AboutTests` 的 `testTheBuildSaysWhatItIsMadeOf`、`testOldDataIsToldOf`，`testDeveloperPage`。

### ST-680 [P2] 鸿蒙、iPhone：「输入法」页写着用的是哪种键盘
- **前提**：鸿蒙或 iPhone；拼音、双拼（方案小鹤）、五笔、英文都在，键盘没改过。
- **操作**：看 **输入法** 页每一行；拼音的 **键盘** 换成九键再回来看；双拼的方案换成乱序17 再看。
- **预期**：拼音写「全键盘，可换 18 键、14 键……」，换了以后写「九键，可换全键盘……」；五笔写「全键盘，可换 18 键、14 键、九键」；双拼用小鹤时写，用乱序17 时不写。
- **鸿蒙**：设备脚本（双拼那一步手工看）；那一行怎么写由单测 `Layouts.test.ets` 的 `the_input_methods_line_says_the_keyboard_in_use_and_the_others` 断言。
- **iOS**：单测 testTheKeyboardsLineSaysTheOneInUseAndTheOthers。

### ST-681 [P1] 辅助码下面有「候选栏显示「形」」和「辅助码直接接着打」两个开关
- **前提**：B0-设置；安卓、鸿蒙、iPhone 都看；**辅助码** 是「关」。
- **操作**：打开 **通用输入**，看 **辅助码** 下面；选「自然码」再看。关掉 **候选栏显示「形」**，回到框里打 zhen；打开它和 **辅助码直接接着打**，全拼和双拼各打几个字再接一个字母。
- **预期**：辅助码关着时下面没有这两行；开了以后 **候选栏显示「形」** 开着、**辅助码直接接着打** 关着，中间是 **辅助码方式**。关掉以后打 zhen，候选栏没有 **形**；打开后有。直接接着打后，对得上的候选上方写着码。
- **JVM**：`InputMethodSettingsScreenTest.theAuxCodeImportShowsForAnImportedTable`（显示条件）、`EngineOptionsTest.theTwoWaysIntoTheAuxCodeAreSwitchedApart`（默认值）。
- **设备**：脚本。
- **鸿蒙**：harness `anAuxCodeTypedStraightOn`、`theTwoWaysIntoTheAuxCodeAreFound`（设置里搜得到、点亮那一行），单测 `Settings.test.ets`（默认值、传给引擎）；那一页手工看。
- **iPhone**：`testTheTwoWaysIntoTheAuxCodeAreShownWithACodeTable`、`testTheTwoWaysIntoTheAuxCodeAreFoundAndLit`（搜索），harness `testAuxCodeTypedStraightOn`。

### ST-682 [P1] 鸿蒙、iPhone：主题带的笔画、表情、展开候选这些布局，用这个主题时画它的
- **前提**：鸿蒙或 iPhone；一个主题包，`layouts/` 里有 `stroke.xml`、`emoji.xml`、`expanded-side.xml`（从 App 的布局改了几个键的宽度）和缺 ⌫ 的 `zhuyin.xml`，还有 `qwerty.xml`。
- **操作**：导入它，看确认的那一页；选用它，切到笔画，打开表情面板，打 ni 展开候选；切到注音。换回内置主题再看笔画。
- **预期**：确认页写「此主题包含自定义布局：emoji, expanded-side, stroke（…）」，`zhuyin` 在「不会使用的布局」里，26 键在 **一起导入** 那一行；笔画、表情、展开候选的键宽是包里的，注音是自带的那块、照常打字；换回内置主题后都是自带的。太大的一块（超过 64 KB 或 500 个键）也列在「不会使用的布局」里，画自带的。包里的 26 键、九键等没有全部放进 外观 → 布局（iPhone 是 设置 → 布局）时（列表已满）提示一次。
- **Rust**：board `theme_boards/tests.rs`（候选的位置横竖屏都在、太大的不读）、scene `a_board_that_would_cost_too_much_is_not_the_packs`、`a_board_draws_no_more_characters_than_a_keyboard_has_the_memory_for`（一个键写一万多个字也只画 64 个）、themes `the_boards_a_theme_draws_itself_are_said_and_those_the_keyboard_does_not`、`a_board_that_would_cost_too_much_is_said_not_to_be_used`。
- **鸿蒙**：harness `KeyboardActs/aThemesOwnBoardsAreDrawn`、`KeyboardActs/anAreaNoSceneCanBeMadeOfIsTheApps`（侧列、底栏、宽屏那块画不出来时是自带的）。
- **iPhone**：`ThemeBoardsHarnessTests` 的 `testAThemesOwnBoardsAreDrawn`、`testAThemesBoardIsReadOnceShownAndUnderTheGuard`、`testAThemeImportedAgainIsDrawnWithItsNewBoards`、`testABoardRefusedInOneLookIsDrawnInTheOther`。

### ST-690 [P0] [共用] 以前存的 `$`、`#`、`##`、`【…】` 升级后一个字不变
- **前提**：0.7.3 和 0.8.0 存的自定义短语、快速输入、滑动列，内容里有 `$year`、`#$year年`、`#标签`、`##`、`【变量】` 这些。
- **操作**：升级，每一条不改就存一次；再看文件和打出来的字。
- **预期**：文件一个字节不变，打出来的和以前一样；`#$year年` 算勾了 **使用变量**、`#` 不算在文字里，别的都不勾。
- **JVM**：`cargo test`：`replay/tests/variables_kept.rs` 的 `quick_input_entries_of_older_versions_stay_as_they_are`、`custom_phrases_of_older_versions_stay_as_they_are_opened_and_saved_in_the_editor`、`sliding_columns_of_older_versions_stay_as_they_are`。

### ST-691 [P1] [共用] 快速输入的「使用变量」：导出、导入、改名目录后还在
- **前提**：快速输入里一条勾了 **使用变量**，放在一个目录里。
- **操作**：给目录改名；导出，删掉这一条，再导入；不删再导入一次。
- **预期**：勾一直在；已经有同样一条时不多出一条，勾照手机上的。
- **JVM**：`cargo test`：`replay/tests/variables_kept.rs` 的 `an_import_and_a_folder_change_leave_the_tick_and_a_mark_without_its_entry_is_nothing`。

### ST-692 [P1] 滑动列的「使用变量」
- **前提**：**按键字符和快捷键 → 滑动列**。
- **操作**：点「数字键盘」，勾 **使用变量**，写 `$year年$month月$day日`，看下面，添加，确定。九键那一类里先勾 **不转中文标点** 再勾 **使用变量**。
- **预期**：写着「现在打出：…」，加成一项、下面标「变量」；键盘的左列显示今天的日期，点了打出它。两个勾只能勾一个。退回 0.8.0 时五类显示自带的、只能看，升回来都在。
- **JVM**：`PopupOverridesFragmentTest$ScrollLists.everyListTakesATextOfVariablesToldAsItIsNow`；`cargo test`：`board/tests/live_variables.rs` 的 `a_columns_editor_ticks_variables_where_there_are_any`。
- **鸿蒙**：harness `VariablesHarness/aColumnsEditorTakesVariables`。
- **iOS**：单测 testAColumnTakesATextOfVariables。

### ST-693 [P1] 鸿蒙：主题的动态背景会动
- **前提**：B0，鸿蒙；网页示例「背景图」换成一张动画 WebP（720 像素以内、每帧 50 ms 以上）导出的 `.theme`；再导出一个用 1080 像素动图的。
- **操作**：1. 导入第一个并用上，看键盘；收起再弹出；锁屏再解锁。2. 关掉 **键盘动效**，看键盘；打开它，打开 **禁用动画**，再看；都改回来，开系统的省电模式，换一个框再看。3. 导入第二个，看导入时的提示和键盘。
- **预期**：1. 键盘和候选栏后面整张图在动，居中铺满，暗度是主题写的；透出背景的键跟着动，字不闪。收起就停，弹出接着动。2. 三次都停在一帧上。3. 提示「动态背景图将显示为静态图：不是动画 WebP，或超过 4 MB、边长 720 像素、300 帧、每秒 20 帧」，画的是裁好的静态图。
- **JVM**：`cargo test`：`themes/tests/import.rs` 的 `a_moving_picture_past_its_limits_is_said_to_be_drawn_still`，`scene` 的 `theme::animated_webp::tests`；`themes` 的 `a_picture_is_left_still_by_two_ends_and_moves_again_once_imported_anew`。
- **鸿蒙**：harness `BoardsHarness/aThemesMovingPictureMovesWhileItMayAndStopsWhereItIs`、`aMovingPictureIsMarkedThroughItsFirstLoopAndOneThatEndedTheKeyboardIsStill`、`theKeyboardsMovingPictureFollowsEachFieldsSettingsAndTheSceneShown`、`whatShowsAMovingPictureOnlyDarkensIt`；耗电在真机上手工看。

### ST-695 [P2] 键盘布局网页：用正在做的主题预览
- **前提**：电脑浏览器打开主题制作页（同 ST-56，两页从同一个网址开），两页都没有草稿。
- **操作**：
  1. 直接打开 **做键盘**，新建 26 键，看预览和 **主题**。
  2. 到 **做主题**，从示例开始选「夜湖（图片背景）」，改一下 `Q` 的颜色，点 **做键盘**；点 **浅色** 换到深色。
  3. **主题** 换成 Material，到 **做主题** 再回来；再选 **正在做的主题**。
  4. 另开一个标签页打开 **做主题**，恢复草稿，改回车键的颜色，回到 **做键盘** 的标签页。
  5. **文件 › 保存 .layout**，用文本编辑器看文件。
  6. 手机宽度（390 像素）下再看一遍第 2 步。
- **预期**：1. 和以前一样按 Material 画，没有 **正在做的主题**。2. 预览是夜湖的样子：图片垫在键下面，`Q` 是改过的颜色；**主题** 选着 **正在做的主题**；深色也照主题的深色画。3. 回来还是 Material；再选就又是夜湖。4. 一两秒内回车键变成新颜色，布局没动。5. 文件里没有主题的东西。6. 一样。
- **JVM**：没有；由 `web/theme-maker/test/tabs-smoke.mjs`（`tabs-theme.mjs`）在浏览器里查，坏的、太大的、旧版的草稿也在里面。

### ST-730 [P1] [共用] 搜狗的自制皮肤和只换壁纸的皮肤
- **前提**：JVM 上现做：一个自制皮肤（`phoneTheme.ini`、`1080/skin.ini`、几张图），一个只有 `[WALLPAPER]` 和文字样式的皮肤。手工看时用自己手机里的。
- **操作**：**外观 → 主题 → 新增主题 → 导入主题文件**，选它；导入后选用，看 26 键和九键。
- **预期**：确认框写着皮肤自己的名字，不说有键位；自制的用它的背景、按键图（按下换图）、字色，按键图全透明时露出背景；只有壁纸的，按键没有底，按住时有一层半透明的（深色字配白的、浅色字配黑的）。壁纸图不在文件里的提示「皮肤里没找到键盘」。安卓、鸿蒙、iPhone、网页一样（iPhone 不画背景图）。
- **JVM**：Rust `skin_corpus.rs`；Rust 的 `skin_corpus` 把同样的文件转一遍，逐字节对上。

### ST-731 [P2] [共用] 子文件夹里的皮肤、讯飞模板做的、QQ 的
- **前提**：JVM 上现做：同文主题在 `rime/` 里的仓库 zip、FlorisBoard 主题在子文件夹里又带着 `pnpm-lock.yaml` 的、装着两个 `.flex`（一个只有键位）的、按讯飞规范做的 `.it`、`.qisx`。
- **操作**：逐个导入。
- **预期**：都转成主题；几个文件夹里都有时取最外面的；两个 `.flex` 的取有主题的那个。
- **JVM**：Rust `skin_corpus.rs`、ime-core `a_skins_files_are_by_their_kind`；Rust `youmo-themes` 的 `a_theme_among_several_flex_files`；网页 `skin-import.test.mjs`。

### ST-732 [P1] [共用] 皮肤的样子：字母图的大小、单独画了的键、看不清的字
- **前提**：JVM 上现做：百度皮肤（字母是小图、中/英键和逗号句号另有颜色、第一个键是盖满键盘的图），搜狗皮肤（中/英、符号、数字、九键上几个键另有图），同文、FlorisBoard 各一个。
- **操作**：导入、选用，看 26 键和九键。
- **预期**：字母图和在百度里一样大、位置一样，不撑满键；另画的键用自己的样子；盖满键盘的图在背景里；同文首选候选有底色；和底色几乎一样的字换成字母键的颜色或黑白（按裁掉透明边以后的键面算，键面上看得清的不换）。没有退格或回车的同文键盘不当键位导入。
- **JVM**：Rust `skin_looks.rs`；Rust 的 `skin_corpus`。

### ST-733 [P1] [共用] 有毛病的皮肤：能转的转，少了什么说清楚
- **前提**：JVM 上现做：圆角 50 的、字体文件是坏的、图片不在文件里的、图片、按键音、键盘文件的名字大小写不一样的、几个 .flex 里有一个坏的、名字全是看不见的字符的、一张图用在二十几个键上的。
- **操作**：逐个导入。
- **预期**：都导入成功；坏字体、缺的图写在「以下没有转过来」里；大小写不一样的照样有；坏的 .flex 跳过，用下一个，全是坏的说「皮肤文件损坏了，或者不是皮肤」；没有名字的用文件名；一张图只存一份。转出的主题过不了检查时说「这个皮肤转换出来的主题不能用」。
- **JVM**：Rust `skin_refusals.rs`、app `ThemeSkinImportTest`；Rust `youmo-themes` 的 `a_skins_font_the_system_does_not_open_is_left_out`。

### ST-734 [P2] 鸿蒙、iOS：导入到一半离开主题页
- **前提**：鸿蒙或 iOS；一个转换要好几秒的大皮肤。
- **操作**：选它导入，还没出确认框就返回上一页；再进主题页。
- **预期**：不弹确认框，主题列表不变，没有留下文件；马上能再导入别的。离开主题页不影响从别的 App 打开的主题文件。鸿蒙：确认框开着时从别的 App 再打开一个主题文件，先前那个不留文件。
- **JVM**：Rust `youmo-themes` 的 `a_skin_let_go_stops_and_leaves_nothing`；页面那一半手工。

### ST-736 [P1] 安卓：防解包的百度皮肤能导入，坏文件不会让 App 退出
- **前提**：B0-设置；脚本现做的文件。防解包的百度皮肤六个，内容都没加密，只是 zip 的标记改乱了：每个文件标成加密；大小和位置写成 0xFFFFFFFF；文件数不对；数据描述符不对；多一个和文件同名的文件夹；五样一起。一个真加密的。坏文件：截断的、随机改过几十个字节的、几十万层括号的同文 `.yaml` 和 `.flex`、zip 套 zip 五十层、解开极大的、只有加密头的 `.ssf`。
- **操作**：**设置 → 外观 → 主题 → 新增主题 → 导入主题文件**，逐个选；确认框弹出来的，防解包的点 **导入**，坏文件的按返回。
- **预期**：防解包的六个都弹出「导入主题 UAT 皮肤？」，导入后在列表里，选用后键盘是皮肤的样子；真加密的提示「皮肤里有加密或用读不了的方式压缩的文件」。坏文件说明原因，或只转出读得到的部分；App 从头到尾没有退出过。
- **JVM**：`ThemeSkinImportTest.aSkinSpoiledAgainstUnpackingImportsAsItsPlainCopy`（六个转出来的和没改过的一个字节不差，真加密的拒绝）；Rust `youmo-engine-ffi` 的 `no_bad_file_gets_past_the_door`、`closed_while_it_asks_it_ends_and_clears_its_folder`（关掉后线程停下、临时文件清掉）。

### ST-737 [P1] 导入的布局：一排笔画、声调的筛选键
- **前提**：B0-设置；一个九键改的布局，最上面加一行 9 个键：`shortcut:stroke_h`、`stroke_s`、`stroke_p`、`stroke_n`、`stroke_z`、`tone_1`…`tone_4`，键面写 一丨丿丶乛 和 一声…四声；用在双拼（自然码）上。再用在拼音上，和一个 26 键改的布局上各做一遍。**在键上划** 关着、选 **笔画/声调筛选** 各一遍。
- **操作**：导入时看确认框。没打字时把 9 个键各点一下。双拼点 4、5，左列有 gao、hai、hao，然后点 乛；再点 丿；按两下 ⌫。点 三声，⌫；点 四声、丨，按两下 ⌫；再按一下 ⌫。
- **预期**：确认框不说这些键「还不支持」。没打字时点了什么都不发生。乛 只留第一笔是折的字（好、孩、改），再点 丿 只剩 好 这类；三声留 好、改；四声加丨 留 号（一个字有几个声调的，每个声调都算）。每按一下 ⌫ 退掉最后点的一个，候选回到点它之前，打的编码不变；都退完了 ⌫ 才删编码。在键上划开不开都一样。
- **JVM**：`ToneFilterUatTest.aLayoutsFilterKeysAreTheEnginesKeys`；Rust `a_row_of_filter_keys_is_nothing_the_keyboard_lacks`、`a_layouts_commands_are_done_as_a_swipe_does_them`（导入时说的话）。
- **鸿蒙**：harness `BoardsHarness/aRowOfFilterKeysNarrowsTheCandidates`。
- **iOS**：harness 测试 testARowOfFilterKeysNarrowsTheCandidates（KeysUatHarnessTests）。

### ST-735 [P2] 网页：皮肤转换页
- **前提**：手机和电脑的浏览器各一；一个百度或搜狗手机版皮肤，一个有深色的更好；一个不能转的（`.cskin` 或随便一个文件）。
- **操作**：打开 https://sraw.github.io/youmo-ime/theme-maker/convert/ （也从制作页 **新建** 里的 **皮肤转换** 点过去），点 **选择皮肤文件** 选皮肤，电脑上再拖一个进页面；勾、不勾 **带上皮肤的键位** 各点一次 **下载 .theme**，导入 App；点 **去制作页接着改**；再回来选不能转的那个。手机上左右划一划。
- **预期**：选文件时皮肤不是灰的。选了马上显示「正在转换……」，然后是名字、26 键和九键的预览（皮肤有深色的，浅色、深色都有）和没转过来的部分；带键位的才有勾选框，默认不勾，勾上预览换成皮肤的键位。下载的主题能导入，样子和预览一样，勾了的才带键位。制作页里直接是这个皮肤，不用再选文件；制作页有草稿时先问要不要恢复。后选的换掉先选的。不能转的说明原因，和制作页的话一样。360 宽的手机上没有左右滚动。
- **浏览器**：`node web/theme-maker/test/convert-smoke.mjs`（360、1280 宽，浅色、深色）；手机上选文件、导入 App 手工看。
