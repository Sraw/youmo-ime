# 15 隐私、密码框、备份与恢复

区域代号 `PR`。

## 隐私与权限

### PR-01 [P0] 不联网
- **前提**：设备上装了要测的版本。
- **操作**：在系统 **设置 → 应用 → 幽默输入法 → 权限**（或"应用详情"）里看权限；在电脑上跑 `adb shell dumpsys package io.github.sraw.youmo | grep -A20 "requested permissions"`。
- **预期**：没有"网络"或 `android.permission.INTERNET`；只有振动和录音（录音只在第一次用语音输入时才问）。Google Play 装的版本另有五个：`FOREGROUND_SERVICE`、`FOREGROUND_SERVICE_DATA_SYNC`、`WAKE_LOCK`、`ACCESS_NETWORK_STATE`、`RECEIVE_BOOT_COMPLETED`，和隐私政策「Google Play 版」写的一样。
- **JVM**：`BackupUatTest.noNetwork`（合并后的清单只要振动和录音、没有 INTERNET）；设备上不跑。

### PR-02 [P1] 存储、通讯录等权限一个都不要
- **前提**：同 PR-01。
- **操作**：看系统的权限页。
- **预期**：没有通知、通讯录、位置、存储、相机权限；导入导出文件走的是系统文件选择器。
- **JVM**：`BackupUatTest.noStorageContactsOrOtherPermissions`（没有通知、通讯录、位置、存储、相机、录音）；设备上不跑。

### PR-03 [P0] 密码框打开时是英文，字母直接上屏
- **前提**：B0（当前是拼音）。
- **操作**：点「密码」框，看空格键；点 n i h a o。
- **预期**：空格键上显示"英文"；没有候选，框里是 5 个圆点（内容是 nihao）。
- **JVM**：`KeyboardUatTest.passwordFieldTypesEnglishWithNumberRow`（告诉引擎是密码、英文时空格写着英文、上方点 **数字行** 后是一排数字、字母发给引擎；图）；设备上留作冒烟：密码框里切到英文是宿主（`InputContexts`）做的，只有设备上看得到。

### PR-04 [P1] 离开密码框回到原来的输入法
- **前提**：B0，添加了五笔并切到五笔。
- **操作**：点「密码」框；再点「普通文本」框，看空格键，点 q。
- **预期**：在密码框里是英文；回到「普通文本」框后空格键上是"五笔"，q 出五笔候选（「我」）。
- **JVM**：`HostCasesUatTest.leavingAPasswordFieldGoesBackToTheInputMethodBefore`（密码框英文，离开回五笔）；设备上不跑。

### PR-106 [P0] 密码框里换成中文，只管这一个框
- **前提**：B0（拼音、英文，当前是拼音）。
- **操作**：点「密码」框，点地球键，看空格键；点 n i h a o，看候选栏（截图）；点空格；再点 m i m a，选第一个；长按候选里的一个字；点地球键，点 a b；点「普通文本」框，看空格键；再点「密码」框，看空格键。
- **预期**：地球键后空格键上是"拼音"；打 nihao 时编码在键盘上方、候选第一个是「你好」，框里还是空的；选了才进框，框里的内容是「你好密码」（屏幕上是圆点）；上屏后没有联想；长按候选只出读音和卡，没有菜单项；地球键回到英文，ab 直接上屏，内容是「你好密码ab」。「普通文本」框里是"拼音"；再点进「密码」框又是"英文"。
- **JVM**：`PasswordInputMethodHostTest.theGlobeSwitchesToChineseAndBackForThatFieldAlone`（真的宿主：换成别的框用的那个、再回英文；下一个密码框、再进来的同一个框是英文；普通框的输入法和地球键回到的那个不变）、`PasswordInputMethodHostTest.whatIsTypedShowsAboveTheKeysAndOnlyWhatIsPickedGoesIn`（编码不进框，选了才进，没有联想）、`PasswordInputMethodHostTest.withoutEnglishEnabledItIsSwitchedBackToAllTheSame`（只添加了拼音也能换过去再换回英文）、`PasswordInputMethodHostTest.theMenuAndThePickerOfferThemToo`（滑动的选输入法菜单、长按地球键的列表）；设备上照跑。

### PR-107 [P1] 密码框里换成中文后，转屏、换深浅色、输入重新开始都不变
- **前提**：B0。
- **操作**：点「密码」框，点地球键换成拼音，点 n i；把屏幕转成横屏，再转回来，看空格键；系统换成深色，再换回浅色，看空格键。
- **预期**：一直是"拼音"；再点别的框又点回来才是"英文"。
- **JVM**：`PasswordInputMethodHostTest.restartedTurnedOrMadeAnewTheFieldKeepsIt`（同一个框重新开始输入、转屏、键盘收起再弹出、换深浅色后应用重做页面，都还是拼音；过了 2 秒再进来是英文）、`PasswordInputMethodHostTest.aChangeToldAgainOnceTheFieldIsFinishedKeepsItAndTheCode`（尺寸变化报了两次、中间应用收了这个框：还是拼音，打到一半的编码还在、没有当字母进框）、`PasswordFieldTest`（怎样算同一个框）；设备上照跑。

### PR-108 [P0] 密码框里打的中文什么都不留
<!-- learning: U-87 -->
- **前提**：B0，在「普通文本」框打 w a n g x i a o m i n g，第一个是「王小明」，清空。
- **操作**：点「密码」框，点地球键；点 w a n g x i a o m i n g，依次点「汪」「小明」，这样做两次；回「普通文本」框再打 w a n g x i a o m i n g，看第一个；打开 **词库与短语 → 用户词库**。
- **预期**：第一个仍是「王小明」；用户词库里没有「汪小明」。
- **JVM**：`PrivacyUatTest.chineseTypedInAPasswordIsNotLearned`（:lib:ime-eval:uatTest，真数据）（密码框里换成拼音、选两次「汪小明」后，普通框里仍是王小明，学习记录没有变）、`PrivacyUatTest.aWordMadeInAPasswordIsNotLearnedByTablesAndStrokes`（五笔逐字打三次「王红」、笔画用分词打「日王」也一样）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testNothingOfAPasswordIsLearned。

### PR-109 [P1] 密码输错、应用清空了框，重输时还是中文
- **前提**：B0。
- **操作**：打开测试台的登录页（`--es page login`），点「输错就清空的密码」框，点地球键换成拼音；点 n i h a o，点空格，点回车键（应用把框清空）；看空格键；再点 n i h a o，点空格；点「用户名」框，再点回「输错就清空的密码」框，看空格键。
- **预期**：清空后还是"拼音"，第二次打的 nihao 也是在键盘上方、选了才进框，框里是「你好」；从别的框再点回来是"英文"。
- **JVM**：`PasswordInputMethodHostTest.emptiedByItsAppForAnotherTryItKeepsIt`（清空后重新开始输入，还是拼音，编码不进框）、`PasswordFieldTest.emptiedByItsAppAFieldOfItsOwnGoesOn`（有自己编号的原生框清空了还是同一个；Compose、Flutter、网页一个 View 里有几个框，清空了当另一个）；设备上照跑。

### PR-110 [P0] 密码框里换成中文后，语音、手写、滑行照样不能用
- **前提**：B0-语音；**在键上划** 选滑行输入。
- **操作**：点「密码」框，点地球键换成拼音；看工具栏（截图）；按住空格几秒，按着时看屏幕，再松手；从 m 不抬手依次划过 i、n、g、t、i、a，到 n 抬手（mingtian）；看候选栏和框里。再把 **在键上划** 选成笔画/声调筛选，同样换成拼音，点 n i，从 v 键往左下划一撇。
- **预期**：工具栏上没有能用的麦克风，手写按钮灰着；按着空格时不出现「准备中…」「加载中…」「正在听…」，也不要录音权限；划的时候没有轨迹，不出「明天」，框里不多字（首尾两个键在同一行：从一个键划到上面一行抬手，是这个键的上滑，会打出它的角标）；划一撇也没有轨迹、不筛选，候选还是 ni 的。
- **JVM**：`VoiceKeyboardUatTest.aPasswordFieldHasNoVoice`（拼音状态下没有语音）；`HandwritingUatTest.aPasswordIsTypedOnAndHandwritingComesBackAfter`（HW-16，拼音和英文下手写都灰着）；`StrokeUatTest.anAddresssFieldDrawsStrokesAPasswordsNone`（拼音下密码框里划不出笔画）；滑行的 `KeyboardFieldsUatTest.noGlideInAPasswordInChinese`（换成拼音后滑行不问引擎，普通框里问）。

### PR-111 [P1] 密码框里换成中文后，点应用的「显示密码」再藏起来，还是中文
- **前提**：B0（拼音、双拼、英文都启用，别的框用拼音）；测试台的登录页（`--es page login`），「能显示的密码」框（`login_show`）上方的「显示密码」按钮用 `setInputType` 切换（Material 的眼睛图标不改输入类型，测不到）。
- **操作**：点「用户名」框，换成双拼，打「你好」的双拼编码，记下第一页候选的顺序，删掉编码，换回拼音。点「能显示的密码」框，长按地球键选双拼；点「显示密码」，看空格键；打同样的编码，选第一页最后一个候选；点「隐藏密码」，看空格键；再打同样的编码，选同一个候选；点「输错就清空的密码」框，看空格键；点「用户名」框，看空格键，换成双拼打同样的编码，看候选，再换回拼音。重新打开登录页，不换输入法，点「能显示的密码」框，点「显示密码」再点「隐藏密码」，每次看空格键。
- **预期**：显示时、藏起来后都是"双拼"；别的密码框是"英文"，普通框是"拼音"。「用户名」框里候选的顺序和开始时一样：两种状态下打的字都不学。没换过的：显示时是"拼音"（和一直显示明文的密码框一样），藏起来是"英文"。
- **JVM**：`PasswordInputMethodHostTest.shownAndHiddenByItsAppItKeepsItForThatFieldAlone`、`aShownPasswordNothingWasChosenInIsOnWhatOtherFieldsAre`、`theHostRestartedAShownPasswordIsAsAnyOtherField`（引擎重启后忘掉）、`PasswordFieldTest.shownAndHiddenByItsAppItIsTheSame`。

### PR-05 [P1] 密码框里工具栏展开着，数字行是工具栏上的一个按钮
- **前提**：B0。
- **操作**：点「密码」框，看键盘上方（截图）；点工具栏上的 **数字行**（截图）；点那一排里的 1、2、3；在数字行上往右划一段；点最左边的菜单键；再点一次菜单键；再点一次菜单键（收起→展开→再收起）；在 ⌄ 上往左划一段；点「普通文本」框，看工具栏，再展开工具栏看；工具栏展开着再点「密码」框，点菜单键收起，回「普通文本」框看。
- **预期**：键盘上方是展开的工具栏，菜单键后面第一个是 **数字行**（1 2 3 4 的图标，读屏念「数字行」），后面是自己选的工具栏按钮和 **⋯**，右边的按钮照常（密码框里没有麦克风、手写灰着）；两边的按钮放满、没有工具栏可展开时，**数字行** 在栏上空着的那一格（语音的），点了也出数字键；一格不空时它是 **⋯** 面板的第一个。点 **数字行** 后键盘上方换成 1–0 一排数字键；点 1、2、3 后框里多了 3 个圆点（内容是 123）；往右划后回到展开的工具栏。点菜单键工具栏收起，接着打字、退格都不自己展开（再点才展开；收起键盘再点进这个框，又回到展开）；在 ⌄ 上往左右划也出数字行（和以前一样）。「普通文本」框里工具栏是收着的（前提里它收着，在密码框里收起→展开→再收起不会让下个框展开），展开后工具栏上没有 **数字行**；在「普通文本」里自己展开过的工具栏，到密码框里收起后回来仍是展开的（收的只是密码框那一次）。密码框里换成数字键盘（自带数字的键盘）时没有 **数字行**，工具栏照普通框的样子（收着，展开过就展开）。
- **JVM**：`ToolbarSituationsUatTest.aPasswordsBarIsTheToolbarItsDigitsRowAButton`（密码框切到英文后栏上是展开的工具栏、第一个是数字行；点了是 1–0 一排，点 1 2 3 发 1 2 3 的键；划走回工具栏；⌄ 侧划出数字行；菜单键收起后不自己展开；普通框没有数字行）、`ToolbarSituationsUatTest.aFullBarHasAPasswordsDigitsInAFreeSlotOrInThePanel`、`ToolbarSituationsUatTest.foldingAPasswordsToolbarLeavesTheUsersOwnOpen`（普通框里展开的工具栏，密码框里收起后回来仍展开；没展开过的，密码框里收起→展开→再收起后下个框仍收着）；设备上手工跑（还没写成脚本）。
- **iOS**：密码藏着时是系统键盘；App 里点「显示密码」后是幽默，App 说了是密码框的才有 **数字行**，上面的别的都一样（框里看得见数字）。BarUatHarnessTests 的 testAPasswordsNumberRow、testAPasswordShownByItsEyeHasTheNumberRow、testTheNumberRowOverTheNineKeys，`PanelsUITests.testAPasswordShownByItsEye`。

### PR-07 [P1] 不要个性化学习的输入框里不学习
<!-- learning: U-87 U-90 -->
- **前提**：B0；打开一个要求"不要个性化学习"（`IME_FLAG_NO_PERSONALIZED_LEARNING`，浏览器无痕标签页里的框都这样要求）的输入框，点它。模拟器上用调试包的测试宿主：`TypingHostActivity` 带 `--ez noLearning true`（见 README"测试宿主"）；真机上也可以用 Chrome 的无痕标签页打开测试页的「普通文本」框。
- **操作**：在这个框里点 w a n g x i a o m i n g，依次点「汪」「小明」，清空，再这样做一次；第三次点 w a n g x i a o m i n g；然后打开 **词库与短语 → 用户词库**。
- **预期**：第三次第一个仍是「王小明」（不学，排序照旧）；用户词库里没有「汪小明」。
- **JVM**：`PrivacyUatTest.aFieldThatAsksNotToLearnLearnsNothing`（:lib:ime-eval:uatTest，真数据）（不要个性化学习的框里选两次后仍是王小明，用户词库没有汪小明）；设备上不跑。

### PR-119 [P1] iOS：用户名、密码、验证码、卡号框里不读光标前的字
- **前提**：iOS，B0；开着、关着 **允许完全访问** 各一遍。
- **操作**：在标着用户名、密码、新密码、验证码、卡号的框里，和不说自己是不是密码框的框里，光标前有「前文」时弹出键盘；再到名字、邮箱、地址、电话、网址框和普通框里看。
- **预期**：前一类框里光标前的字一律不读，候选不看它；后一类照读。开没开完全访问都一样。
- **iOS**：harness 的 `FullAccessHarnessTests.testASensitiveFieldIsNotReadWithFullAccess`、`testASensitiveFieldIsNotReadWithoutFullAccess`。

### PR-08 [P1] 敏感的剪贴板内容显示为圆点
- **前提**：B0，**剪贴板与表情 → 隐藏敏感信息** 开着（默认）；设备是 Android 13 或更新。把一段标为敏感（`ClipDescription.EXTRA_IS_SENSITIVE`）的文字「mima1234」放上剪贴板，就像密码管理器复制密码：模拟器上用调试包的测试宿主 `TypingHostActivity` 带 `--es sensitiveClip mima1234`（见 README"测试宿主"），真机上也可以用 Bitwarden、Google 密码管理工具复制一个密码。
- **操作**：回测试页点「普通文本」框，看剪贴板提示；打开剪贴板面板。
- **预期**：提示和面板里那一条都显示成圆点（•），哪里都没有明文「mima1234」。
- **iOS**：harness 的 `PanelsHarnessTests.testClipboardPrivate`、`ClipOfferHarnessTests.testTheOfferSaysWhatTheCopyLooksLike`（栏上也是圆点）。真机上用密码管理器复制一个密码再看一遍。
- **JVM**：`ImeSwitchUatTest.aSensitiveClipIsShownAsDots`（标为敏感的剪贴板内容在栏上和面板里都是圆点，没有明文；图）；设备上不跑。

## 备份与恢复

### PR-10 [P0] 备份全部，从备份恢复；恢复时设置、短语照备份覆盖，剪贴板的最近条目不动
<!-- learning: U-100 -->
- **前提**：B0-设置，在 **词库与短语 → 自定义短语** 里加 `dz` → 北京市海淀区，手动加一个词「澜境花园」（拼音 lan jing hua yuan；没加时这个拼音第一个是整句拼出的「蓝鲸花园」），按 WD-11 把 `dict-words.txt` 并入基础词库。
- **操作**：**备份与恢复 → 备份全部**，存到"下载"；重置应用（README「重置」）；**备份与恢复 → 从备份恢复**，选那个文件并确认；等应用重启；回测试页打 d z，再打 lanjinghuayuan，看词库页，打 k e m i a o t a n g p u。接着加一个短语 `yx` → test@example.com，把 **实体键盘 → 每页候选数** 改成 5，在「长文本」框里选中「公园」复制；从同一个备份再恢复一次；看 **实体键盘 → 每页候选数**；回测试页点底排的 **，**，打 y x，打开剪贴板面板。
- **预期**：备份得到 `youmo_<时间>.youmobackup`，提示「已备份到 …」；选好文件后的确认框写着「这是幽默输入法 … 做的备份。恢复会覆盖设置、自定义短语、常用词、生僻字屏蔽、语音写法和快速输入，标点用自带的…剪贴板最近记录不动…恢复前的样子留 7 天…」（字符串 `confirm_import_android_backup`）；应用自动重启；`dz` 出「北京市海淀区」，「澜境花园」排第一；词库页"基础词库"一节列出 dict-words 和它的词数；合好以后（备份不带合成的 `merged.ymd`，恢复后重新合，小词库几秒）kemiaotangpu 候选里有「氪喵糖铺」；备份里的词库是 `data/pinyin/dictionaries/dict-words.txt.gz`，没有 `merged.ymd` 和 `.tmp` 文件（`unzip -l` 看）；第二次恢复后每页候选数回到 7（设置被备份覆盖），`yx` 那条短语没有了（自定义短语照备份覆盖），点 **，** 打出「，」（自带的标点表：0.6.1 起备份里的标点表不恢复，PR-62），剪贴板最近页里备份之后复制的「公园」还在（备份不带最近条目，恢复不动手机上的；收藏合并，见 PR-70）。
- **JVM**：`BackupUatTest.aBackupRestoredReplacesSettingsAndPhrasesItsPunctuationTableDropped`（备份里是 dict-words.txt.gz、没有 merged.ymd 和 .tmp；恢复后设置、短语照备份覆盖，标点表没有了，启动后有氪喵糖铺）、`MergedDictionaryHostStartTest.dictionariesCompiledWhileTheHostStartsAreReadOnceItIsReady`（键盘还在启动时词库就合好了：启动完再读一次，词在）；设备上留作冒烟（从选文件、确认、重启到打字看整条）。
- **鸿蒙**：设备脚本 PR-140（改过的设置、备份之后加的短语照备份覆盖，备份之后复制的还在最近）；基础词库见 PR-95。

### PR-10a [P1] 在已有导入词库的手机上恢复 0.3.2 的备份
- **前提**：B0-设置，按 WD-11 把 `dict-words.txt` 并入基础词库；按 WD-14u 的做法做好带 dict-words 的 0.3.2 备份 `youmo_032.zip` 放到"下载"；然后在词库页把 dict-words **关闭**。
- **操作**：不重置，**备份与恢复 → 从备份恢复** 选 `youmo_032.zip` 并确认；等应用重启；回测试页打 k e m i a o t a n g p u（没有就过几秒再打，最多一分钟）；看词库页和词库目录（以 root 看 `/data/data/<包名>/files/host-data/pinyin/dictionaries`，模拟器上 `adb root` 后直接 `adb shell`）。
- **预期**：一分钟内 kemiaotangpu 的候选里有「氪喵糖铺」（照备份是开着的）；词库页"基础词库"一节 dict-words 只有一行，已开启；词库目录里只有 `dict-words.txt.gz`（和 `merged.ymd`），没有 `dict-words.txt`、`dict-words.txt.gz.disable`。
- **JVM**：`BackupUatTest.a032BackupOverAnImportOfTheNameOff`（手机上关着的同名词库被 0.3.2 的备份换成开着的一行，有氪喵糖铺）；设备上不跑。

### PR-10b [P1] 恢复这一版的备份，词库在手机上已关闭：照备份开着，只有一行
- **前提**：B0-设置，按 WD-11 把 `dict-words.txt` 并入基础词库（开着）；**备份与恢复 → 备份全部** 存到"下载"；然后在词库页把 dict-words **关闭**。
- **操作**：不重置，**备份与恢复 → 从备份恢复** 选刚才的备份并确认；等应用重启；回测试页打 k e m i a o t a n g p u（没有就过几秒再打，最多一分钟）；看词库页和词库目录。
- **预期**：一分钟内 kemiaotangpu 的候选里有「氪喵糖铺」；词库页"基础词库"一节 dict-words 只有一行，已开启（备份里的较新，胜出）；词库目录里只有 `dict-words.txt.gz`（和 `merged.ymd`），没有 `dict-words.txt.gz.disable`。
- **JVM**：`BackupUatTest.thisBuildsBackupOverItsDictionaryTurnedOff`（备份里开着的较新，胜出：只有 dict-words.txt.gz，有氪喵糖铺）；设备上不跑。

### PR-34 [P1] 保存界面开着时转屏，备份全部仍带着学到的
<!-- learning: U-100 F3094 -->
- **前提**：B0-设置，按 PY-34 让「汪小明」成为你的词（wangxiaoming 第一个是「汪小明」）。
- **操作**：**备份与恢复 → 备份全部**；保存界面开着时把屏幕转成横屏，再点 **保存**；转回竖屏。按 PR-10 重置应用，从这个文件恢复；回测试页点 w a n g x i a o m i n g。
- **预期**：「汪小明」排第一（转屏后页面重建，导出的仍是带学习的那份）。

### PR-12 [P1] 剪贴板的最近条目不进备份，标为敏感的更不进；0.7.1 的备份里敏感的也不在
- **前提**：B0，按 PR-08 的前提把敏感的「mima1234」放上剪贴板，再在「长文本」框里复制「公园」；剪贴板面板里两条都在；然后 **备份全部**。
- **操作**：重置应用，从这个备份恢复；回测试页打开剪贴板面板。
- **预期**：两条都不在（0.7.2 起的备份只带没标敏感的收藏）。换成 0.7.1 做的备份：「公园」在，敏感的那条（圆点那条）不在。
- **JVM**：`LegacyBackupGoldenTest.theNewBackupHasEveryFileTheOldHadButTheClipboard`（没有剪贴板库，敏感的收藏的字哪个文件里都没有）、`BackupUatTest.aSensitiveClipboardEntryIsNotBackedUp`（0.7.1 的格式：恢复后剪贴板只有公园）；设备上不跑。

### PR-13 [P1] 覆盖安装保留数据和资源包
- **前提**：装着正式版，导入了文字包（没有语音包），加了词「澜境花园」（拼音 lan jing hua yuan）。
- **操作**：直接安装同版本的正式包（`adb install -r`，不卸载）；再导入语音包；打 lanjinghuayuan；长按空格。
- **预期**：安装成功；键盘不提示导入文字包；「澜境花园」还在，排第一（同 WD-03）；导入语音包后长按空格是语音输入（第一次会问录音权限）。

### PR-14 [P0] 从上一版升级后设置原样沿用
- **前提**：装着上一版正式版（现在是 v0.6.2，不是要测的这一版），在它的设置里添加 **双拼**、把它拖到英文前面，状态面板切到 **繁体**，**通用输入 → 性能档位** 选「低档」，加自定义短语 `dz` → 「北京市海淀区」，**实体键盘** 里每页候选数设成 5，**外观 → 主题** 里导入一个带背景图的主题（网页制作页做的）并用上；**外观 → 大小与样式** 里 **按键圆角** 选「直角」、**横向间距** 和 **纵向间距** 都选「宽松」，**按键 → 上滑图标位置** 选「底部」；**按键** 里 **上滑**、**下滑** 都关掉。0.4 及更早不再直接升级（要先升到 0.6.2），`uat/fixtures/upgrade` 的 0.3.x、0.4.0 夹具不用在这里；v0.5.x 的夹具还没有（做夹具的 `uat/fixtures/upgrade/make.py` 还是 redroid 的，没搬到模拟器）。
- **操作**：不卸载，直接安装要测的这一版正式版（`adb install -r`），再在 **设置 → 资源包** 导入这一版的文字包（`uat/tools/uat.py packs --port <端口> --no-voice` 只用于模拟器的 debug 包；正式版经文件选择器导入）；打开设置看 **输入法**、**通用输入**（含 **性能档位**）、**实体键盘**、自定义短语、**按键**（**滑动方向**、**滑动图标位置**）、**外观 → 主题**；回测试页弹出键盘，看状态面板，打 g u o j i a、d z，长按 **符** 打 y a w n。
- **预期**：输入法列表和顺序和升级前一样；繁体还开着，guojia 打出「國家」；**性能档位** 仍是低档（摘要是「低档：只按词频和搭配，最省电」）；dz 第一候选是「北京市海淀区」；快速输入里 yawn 出颜文字；每页候选数是 5；导入的主题还在主题列表里、仍在用，键盘上背景图照样显示；键是直角、键之间缝隙比默认宽，**外观 → 大小与样式** 里 **按键圆角**「直角」、**横向间距**、**纵向间距**「宽松」照旧（0.5.1 起这些就是这里的设置，压在主题上，不再存进主题，所以从 0.5.1 及以后升级不提示「跟着主题走」，那条提示只在从 0.5.0 及更早升级时出现）；**按键 → 滑动方向** 写「都关着」；在那里勾回 **上滑** 后，**滑动图标位置** 的上滑是「底部」，字母键的小字在字母下面；**外观 → 主题** 里导出那个主题，解开是最外层一个 `theme.xml`（4.0），背景图在包里，导回来样子不变（键的直角、宽松是 **大小与样式** 的设置，不在包里）；强停应用再弹出键盘，以上都照旧、不再提示（性能档位摘要仍以「低档」开头）。另跑一次档位没改过的分支：升级前 **性能档位** 保持 0.6.2 的默认（高档；特意选了高档的分不出来，一样）；升级后摘要是「自动：根据 CPU 性能推荐（本机：X）」，X 和 **⋮ → 关于** 的 **本机处理器** 一致（同 ST-199），强停后不变。另跑一次动态取色的分支：升级前主题选动态取色的内置主题（Monet），**按键圆角** 选「直角」，设一个字母密码锁屏；升级后先弹出一次键盘（让新版本的输入法进程跑一次，把这个样式存进解锁前也读得到的地方），再重启手机，不解锁，在锁屏的密码框弹出键盘：键是直角（首次解锁前也读得到这个样式）。这一条在发版时用正式版跑。

### PR-75 [P0] 从 0.7.1 升级后学到的词、固定、往后排、加的词、屏蔽都还在（引擎换成 Rust）
- **前提**：装着 v0.7.1 正式版（Kotlin 引擎），导入它的文字包。在「普通文本」框照 PY-34 把「汪小明」一段段选两次；在 **词库与短语** 添加「澜境花园 lan jing hua yuan」；打 s h i，长按第三个候选选 **固定首位**；打 t a，长按第一个候选选 **往后排**；打 n i h a o，长按第二个候选选 **屏蔽** 并确定。记下这三个词。
- **操作**：不卸载，直接安装要测的这一版正式版（`adb install -r`，签名一致）；回测试页弹出键盘，打 w a n g x i a o m i n g、l a n j i n g h u a y u a n、s h i、t a、n i h a o 看候选；打开 **⋮ → 开发者** 看那一行。
- **预期**：「汪小明」「澜境花园」排第一；s h i 的第一个是固定的那个词；t a 的第一个不是往后排的那个；n i h a o 的候选里没有屏蔽的词（升级后第一个键由 Rust 引擎直接读 0.7.1 留下的文件，两个引擎的格式一样）。开发者页那一行是「引擎出错（panic）0 次」，没有「引擎没能加载」。这一条在发版时用正式版跑。

### PR-76 [P1] 恢复的备份里学习记录读不出来：另放一边、提示一次，键盘照常
- **前提**：B0-设置；一份「备份全部」的 zip，里面的学习记录读不出来（更新的版本做的、空的或改坏的）。手工做不出合适的坏文件：设备上用 debug 包 `run-as` 在恢复留下学习记录的地方（`files/engine/learn.restore/<时间>/learning.fxlb`）放 3 个乱码字节代替这份备份的恢复（脚本 pr76）。
- **操作**：先照 PY-34 在手机上学「汪小明」；从这份备份恢复；应用重启后打字，打 w a n g x i a o m i n g；再重启一次。
- **预期**：应用重启后键盘第一次弹出时，键盘上方提示一次（约 2 秒）「恢复的备份里学到的读不出来（更新的版本做的，或文件坏了），没有并进来。手机上原来学到的照常使用。」，日志里记一次「a restored backup's learning does not read: set aside」；那份另放到 `files/engine/learn.restore.unreadable/`，不再每次启动都试，再重启不再提示；手机上原来学到的、加的词照常（「汪小明」仍排第一），键盘照常打字，Rust 引擎不因此 panic；它后面另一份读得出的照样并进来。**清空学到的** 勾上全部清空后，另放的那份也没了（只在 JVM 上断言）。
- **JVM**：Rust `a_clear_of_everything_takes_a_restored_backup_that_did_not_read_too`（全部清空连它一起删，没删成就说没清掉）、Rust 的 restore_stash.rs `a_log_of_another_format_is_unreadable_not_a_panic`、ffi `a_stash_that_does_not_read_is_set_aside_and_told_apart`（报成 `RESTORE_UNREADABLE`）、`RustEnginesTest`（换回 `RestoreStash.Unreadable`）+ `EngineBridgeTest.whatTheEngineCouldNotReadOrWriteIsSaidInItsOwnWords`（这句提示，一个进程一次）；设备上的冒烟只看胶水：提示一次、另放一边、照常打字、再重启不提示（日志和「后面另一份照样并进来」只在 JVM 上查）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：读不出来的存档用 `run-as` 放进去，正式包不让。

### PR-42 [P1] 设置读不出或没搬好时提示，不覆盖、不备份
- **前提**：B0-设置，已有自定义短语 `dz` →「北京市海淀区」（同 WD-18）；设置文件读不出来，或这次启动没能把设置、数据目录放到位（手工触发不了，只在 JVM 上做）。
- **操作**：打开键盘打字；改一项输入设置；键盘上打 `dz`，长按「北京市海淀区」以外的一个候选选 **以自定义短语的方式置顶**、再长按「北京市海淀区」选 **从自定义短语中删除**，再打 `dz`；**外观 → 主题** 里建一个带背景图的自定义主题并保存；**备份与恢复** 里点 **备份全部**、**从备份恢复**。
- **预期**：设置读不出来时提示"部分输入设置读取失败……"，读不出来的那份原样保留、不被默认值覆盖；设置没放到位时提示"输入设置暂时无法就位……"，这次打字可能用的是默认设置，改动在重启手机前不保存；数据没放到位时提示"你添加的内容和设置这次无法就位，暂时不能修改、备份或恢复……"，编辑器和备份、恢复都拒绝操作；`dz` 的置顶、删除都不生效（再打 `dz` 候选和之前一样）；主题页保存时提示这句，主题列表里没有多出主题。
- **JVM**：`KotlinHostTest.anUnreadableFileIsNeverWrittenOverAndTheUserIsTold`、`KotlinHostTest.filesNotSettledAreReadButNotWrittenAndTheUserIsTold`（提示和不写）、`UserDataManagerTest.aBackupAndARestoreAreRefusedWhileNotSettled`（备份、恢复被拒）、`EngineBridgeTest.theKeyboardsPinIsRefusedWhereTheFileWouldBeLost`、`EngineBridgeTest.theKeyboardsPinIsRefusedWhereDataIsNotSettled`、`ThemeFilesManagerTest.themesNotSettledAreNotWritten`（主题不写）；各页面上的提示文字不在内；设备上不跑。

### PR-15 [P1] 本应用自己的输入框什么都不学
- **前提**：B0-设置。
- **操作**：点设置页顶上的搜索框；打 n i h a o，点第二个候选；打开符号面板点一个没用过的符号（例如 ※）；打 `1+1=`（数字键盘）；回测试页「普通文本」框打 n i h a o 看第一、二候选，打开符号面板看"最近使用"；打开 **词库与短语 → 用户词库**。
- **预期**：搜索框里打 `1+1=` 时栏上没有"= 2"（不读本应用框里的字）；回测试页 nihao 的候选和平时一样（第二候选没被学到前面）；符号面板的"最近使用"里没有 ※；用户词库里没有新词（见 docs/keyboard.md「本应用的输入框」）。
- **JVM**：`OwnFieldUatTest.thisAppsOwnFieldLearnsNothing`（引擎被告知不学、不读框里的字）、`OwnFieldUatTest.thisAppsOwnFieldKeepsNoRecentSymbolAndReadsNoSum`（本应用的框里 1+1= 栏上没有「= 2」、点过的符号不进最近使用；别的应用的框里有「= 2」作对照）；设备上不跑。

### PR-16 [P1] 本应用的输入框里退格删掉的字不再当前文
- **前提**：B0-设置。
- **操作**：点设置页顶上的搜索框，切到拼音；打 z a i 记下第一候选；清空；打 w o 选「我」；点 ⌫ 删掉它（框里空了）；再打 z a i。
- **预期**：最后第一页候选的顺序和开头一样（删掉的「我」不影响排序）。这个框不学习，删掉的字也不留作前文（见 docs/keyboard.md「本应用的输入框」）。
- **JVM**：`OwnFieldEngineUatTest.whatWasDeletedInTheAppsOwnFieldIsNotTheTextBefore`（:lib:ime-eval:uatTest，真数据：删掉的「我」不当前文；另有对照行确认「我」当前文时候选会变）；设备上不跑。

### PR-40 [P1] 备份里带着拼音和双拼的键盘
- **前提**：B0-设置。**输入法 → 拼音** 的「键盘」改成「14 键」；添加「双拼」，它的「键盘」改成「18 键」。
- **操作**：**备份全部** 存到"下载"；把两个「键盘」都改回「全键盘」；**从备份恢复** 选刚才的文件并确认；应用重启后看拼音页和双拼页的「键盘」，回测试页点「普通文本」框，再换到双拼。
- **预期**：拼音的「键盘」是「14 键」、双拼的是「18 键」；框里拼音是 14 键，换到双拼是 18 键。
- **JVM**：`BackupUatTest.aBackupBringsPinyinsAndShuangpinsKeyboards`（备份带着拼音 14 键、双拼 18 键，恢复后两项照备份）；这两项决定的键盘见 `PinyinKeyboardScreenshotTest`、`ShuangpinKeyboardScreenshotTest`；设备上不跑。

## 学习的开关和清除

### PR-17 [P0] 不用我的输入习惯：像刚装好，只有屏蔽照常
<!-- learning: U-93 D21 -->
- **前提**：B0，按 PY-34 让「汪小明」成为你的词，打 s h i，长按第五个候选（记作 C）选 **固定首位**，按 PY-29 屏蔽「是」，在 **词库与短语 → 自定义短语** 里加 `dz` → 北京市海淀区，在表情面板里点过「😀」（它在"最近使用"里）。
- **操作**：点工具栏 **⋯**，点 **不用我的输入习惯**；看弹出的提示，点 **返回键盘** 后看工具栏；点 w a n g x i a o m i n g；点 ⌫，点 s h i；点 ⌫，点 d z；打开表情面板；再点 **⋯** 看这一项；打开 **词库与短语 → 用户词库**，看页顶的 **用我的输入习惯**，打开它；回测试页看 **⋯** 里这一项，点 s h i，点 ⌫，点 d z，再打开表情面板。
- **预期**：点的那一刻键盘上方提示 1 秒"已不用我的输入习惯，在 ⋯ 里恢复"（点它就消失，⋯ 面板不受影响），工具栏上不留标记；wangxiaoming 第一个是「王小明」，没有「汪小明」；shi 第一个是原来排在「是」后面的那个（「是」屏蔽了），不是 C，候选里仍没有「是」；dz 没有短语；表情面板里没有"最近使用"；**⋯** 里这一项变成 **恢复我的输入习惯**；用户词库页顶的开关是关着的（和 ⋯ 里的是同一个），打开后 **⋯** 里又是 **不用我的输入习惯**，shi 第一个又是 C、仍没有「是」，dz 第一个是「北京市海淀区」；"最近使用"回来，「😀」还在。
- **JVM**：`WordsUatTest.notUsingMyHabitsAsFreshlyInstalledButForWhatIsBlocked`（:lib:ime-eval:uatTest，真数据：打字和词库这一半）、`HabitsUatTest.offTheEntrySaysToRestoreAndTheRecentEmojiAreGoneTillOn`（⋯ 里关掉后这一项变成恢复、表情的最近使用空了，打开后 😀 回来）、`HabitsUatTest.theSwitchOnTopOfTheUserWordsIsTheSameAsInTheStatusArea`（用户词库页顶的开关是同一个）、`MotionNoticeUatTest.habitsOffAndOnEachSaidTheNewInTheOldsPlace`（提示条的字）；设备上不跑。

### PR-17a [P1] [共用] 不用我的输入习惯：并入基础词库的词照样打得出，拼音和码表都是
<!-- learning: U-93 -->
- **前提**：B0-设置，按 WD-11 把 `dict-words.txt` 并入基础词库；添加五笔，等约 5 秒；在用户词库里手动加「鲸园」（jing yuan）。
- **操作**：点 **⋯ → 不用我的输入习惯**；拼音里打 l i a n g z i w e n h u a c u n、j i n g y u a n；切到五笔点 j b y s；最后 **恢复我的输入习惯**。
- **预期**：拼音里有「量子文化村」（基础词库是设置，不是习惯），jingyuan 里没有手动加的「鲸园」；五笔 j b y s 的候选里有「量子计算机」「量子文化村」。
- **JVM**：`PrivacyUatTest.notUsingHabitsTheBaseDictionaryStillTypes`（:lib:ime-eval:uatTest，真数据）（合并文件里的量子文化村照样打得出，手动加的鲸园没有，五笔 jbys 有量子计算机、量子文化村）；设备上不跑。

### PR-17b [P2] [共用] 不用我的输入习惯：码表里「日期」带出自带的日期，不看自己的短语
- **前提**：B0-设置；添加五笔；在 **词库与短语 → 自定义短语** 里加 `rq` → 我的日期（这时码表里「日期」后面不再带自带的日期）。
- **操作**：切到五笔，点 j j a d；点 **⋯ → 不用我的输入习惯**，再点 j j a d；最后 **恢复我的输入习惯**。
- **预期**：用自己的习惯时 jjad 只有「日期」，后面没有自带的日期；不用习惯时第一个仍是「日期」，后面有今天的日期（如 `2026-11-13`），和刚装好一样，不看自己的短语。
- **JVM**：`EngineCasesUatTest.wubisDateBringsTheBuiltInDatesWithTheHabitsOff`；设备上不跑。

### PR-21 [P1] 清掉最近一段时间
<!-- learning: U-88 -->
- **前提**：B0，按 PY-54 在「他」后面连着选两次「点了」；在表情面板里点「😀」；然后打 s h i，长按第五个候选（记作 C）选 **固定首位**。
- **操作**：点 **⋯ → 清掉最近**，选 **最近 1 小时**，读确认框，确认；回到框里，接着打「他」，点 d l；点 ⌫，点 s h i；打开表情面板。再从 B0 起一遍（刚重置，学习记录里只有接下来打的字）：按 PY-54 在「他」后面连着选两次「点了」，不固定、不屏蔽，同样清掉最近 1 小时；接着打「他」，点 d l；强行停止输入法，再打「他」，点 d l。
- **预期**：确认框写明清掉以后不能"退回恢复前"；确认后键盘上方提示「已清掉」；「他 dl」第一个是没学过时的那个，「点了」也不在第二（这段时间的选择都忘了）；shi 第一个仍是 C（主动做的固定不撤）；表情面板的"最近使用"里没有「😀」。第二遍（记录里只有这段时间的字）同样清掉：「他 dl」第一个是没学过时的那个，提示「已清掉」；强行停止后再打仍是它（文件里也没了，不是只从内存里拿掉）。手机的时间调快过几天、又调回来的，调回来以后打的照样清得掉（只在 JVM 上断言）。
- **JVM**：Rust `the_recent_is_cleared_after_a_clock_days_ahead_was_put_right`（时间调快过又调回来）、`PrivacyUatTest.clearingTheLastHourForgetsItsPicksNotThePins`（:lib:ime-eval:uatTest，真数据）（清掉最近 1 小时后他 dl 第一和没学过时一样、点了不在第二，shi 第一仍 C。表情最近使用的清除由 RecentlyUsedTest，确认框文字是界面）；设备上不跑。

### PR-72 [P1] [共用] 清掉最近：这段时间里码表学到的词一起删掉，之前的留下
<!-- learning: U-88 U-28 -->
- **前提**：B0-五笔。逐字打「李明」（s b ␣、j e ␣），点 `，`，它自动学成你的词；等 30 分钟以上（或在 JVM 里拨钟），清空后再逐字打一遍「李明」，点 `，`。
- **操作**：**⋯ → 清掉最近 → 最近 10 分钟**，确认；点 s b j 看候选。另做一遍：第一次打完不等，直接清掉最近 10 分钟，再点 s b j。
- **预期**：30 分钟前学到的「李明」留着，s b j 的候选里有它；10 分钟内学到的被删掉，s b j 里没有它。密码框里逐字打的不学。备份带着学到的词，恢复后回来。这段时间里带进码表的词（旧版留下的、导入的）留着（只在 JVM 上断言）。
- **JVM**：`EngineCasesUatTest.clearingTheLastMinutesTakesTheTablesWordsRememberedSince`（30 分钟前学到的留着、刚学到的删掉）、Rust `words_taken_in_during_the_minutes_cleared_stay`（带进码表的词留着）、Rust `an_old_backups_table_words_are_the_users_once_restored_but_not_one_deleted_here`（备份里码表的词恢复后回来）；设备上不跑。

## 备份与恢复（学到的）

### PR-49 [P1] [共用] 备份只带用过两次及以上的整句
- **前提**：B0-设置。
- **操作**：在空的「普通文本」框打 n i h a o y a q i n a i d e 按空格，整句「你好呀亲爱的」上屏一次；**用户词库 → 学习备份 → 另存一份到看得见的文件夹**，存到"下载"；重置应用（README「重置」）；**用户词库 → 学习备份 → 从备份恢复** 选那个文件；回测试页再整句打两次（每次打之前清空框）；清空框，点 n i 选「你」，看候选。然后重置应用，整句打两次（每次先清空框），另存备份，重置，恢复，清空框再整句打一次；清空框，点 n i 选「你」，看候选。
- **预期**：第一次（备份前只用过一次）：恢复后再打两次，「你」后面不联想「好呀亲爱的」（用过一次的整句不进备份，新手机上只算两次，联想要三次，见 PY-106）。第二次（备份前用过两次）：恢复后再打一次，「你」后面第一个就是「好呀亲爱的」。
- **JVM**：`PrivacyUatTest.aBackupTakesAWholeSentenceUsedTwiceNotOnce`（:lib:ime-eval:uatTest，真数据）（用过一次的备份恢复到新手机，再打两次不联想；用过两次的再打一次就联想）；设备上不跑。

### PR-74 [P1] [共用] 往后排进备份，恢复时两边合并，固定和屏蔽为准
- **前提**：B0-设置。点 s h i 把第一个候选 A 往后排；**学习备份 → 另存一份**；回测试页取消 A 的往后排，再把第二个候选 B 固定首位。
- **操作**：**从备份恢复** 选那份；点 s h i。
- **预期**：恢复后 A 又在第一页后面（备份里有、手机上后来取消了的回来）；B 仍固定第一。备份里往后排的词在手机上被固定在同一串键下、或被屏蔽时，恢复后不往后排。
- **JVM**：`EngineCasesUatTest.demotionsMergeAtARestorePinsWinning`；设备上不跑。

### PR-25 [P1] 恢复是合并，再退回恢复前
<!-- learning: U-100 D25 C38 -->
- **前提**：B0-设置。按 PY-34 让「汪小明」成为你的词；打 s h i，长按第五个候选（记作 C）选 **固定首位**；在 **用户词库 → 学习备份** 里点 **另存一份到看得见的文件夹**，存到"下载"。然后取消 C 的固定，把 shi 的另一个字 D 固定；手动加词「鲸喵屿」（jing miao yu）。
- **操作**：在 **用户词库 → 学习备份 → 从备份恢复** 里选刚才的文件（同一个文件再恢复一次）；回测试页点 s h i；点 ⌫，点 j i n g m i a o y u；点 ⌫，点 w a n g x i a o m i n g。再在 **用户词库 → 学习备份** 里点 **退回恢复前**（恢复过才能点），读确认框，确认；回测试页点 s h i；点 ⌫，点 j i n g m i a o y u。
- **预期**：恢复后提示"已恢复"；shi 第一个是 D（固定冲突，以手机上的为准）；「鲸喵屿」在（手机上的留下）；「汪小明」第一（备份里的也在）；恢复两次和一次结果一样。退回的确认框写明恢复以后学到的、加的、删的、固定、屏蔽都回到恢复前；确认后提示"已退回恢复前"；退回后 shi 第一个是 D，「鲸喵屿」在。
- **JVM**：`PrivacyUatTest.aRestoreMergesAndIsTakenBack`（:lib:ime-eval:uatTest，真数据）（恢复两次一样：shi 第一是手机上的 D、鲸喵屿在、汪小明第一；能退回，退回后 D 第一、鲸喵屿在）；设备上不跑。

### PR-26 [P1] 清空后从这次安装的自动备份恢复，带不回清掉的
<!-- learning: U-86 C25 -->
- **前提**：B0，按 PY-54 在「他」后面连着选两次「点了」，确认 **用户词库 → 学习备份** 的列表里有这次安装的自动备份（第一个打字日就存了一份）。
- **操作**：**清空学到的**（不勾全部清空）；在 **用户词库 → 学习备份** 的列表里点这次安装的自动备份，选 **恢复**；回测试页接着打「他」，点 d l。
- **预期**：清空后列表里这次安装的旧备份没了，只剩一份清空后的；恢复后提示"已恢复"；恢复它以后「他 dl」第一个仍是没学过时的那个。
- **JVM**：`PrivacyUatTest.clearedThenRestoredFromThisInstallsBackupBringsNothingBack`（:lib:ime-eval:uatTest，真数据）（清空后这次安装的自动备份换成新的一份，恢复它后他 dl 第一仍和没学过时一样）；设备上不跑。

### PR-27 [P1] 自动备份：第一个打字日就有一份，能删
<!-- learning: U-106 D31 -->
- **前提**：B0（重置后）。
- **操作**：在测试页打 n i h a o 空格（今天第一次上屏）；打开 **词库与短语 → 用户词库** 看页顶，点 **学习备份** 看列表；点这份备份，选 **删除**，读确认框，先点 **取消**；再点它选 **删除**，确认。
- **预期**：用户词库页顶 **自动备份** 开着；第一次上屏后马上就有一份今天的、"这次安装存的"自动备份（第 1 个打字日）；页里写着卸载会丢掉学到的东西和自动备份，除非另存过一份；确认框写着"删了不能找回"，点取消后这份还在列表里；确认删除后列表里显示"还没有备份"。（备份里只有学到的和词表，不带剪贴板：`BackupControl` 只写这两样。）
- **JVM**：`PrivacyUatTest.anAutomaticBackupOnTheFirstTypingDayDeleted`（:lib:ime-eval:uatTest，真数据）（第一次上屏就有一份这次安装的自动备份，删除后没有备份（页面和确认框的文字是界面））；设备上不跑。

### PR-32 [P1] [共用] 恢复时屏蔽优先：备份里屏蔽的字，本机的固定让位
<!-- learning: U-100 C9 -->
- **前提**：B0-设置。按 PY-29 屏蔽「是」，在 **用户词库 → 学习备份** 里 **另存一份到看得见的文件夹**，存到"下载"；重置应用（README「重置」），打 s h i，长按「是」选 **固定首位**。
- **操作**：**从备份恢复** 选刚才的文件；打开 **用户词库** 的"屏蔽的词"和"固定的词"；回测试页点 s h i。
- **预期**：「是」在"屏蔽的词"里，不在"固定的词"里；shi 的候选里没有「是」。
- **JVM**：`PrivacyUatTest.aBlockInTheBackupWinsOverThePhonesPin`（:lib:ime-eval:uatTest，真数据）（恢复后「是」在屏蔽的词、不在固定的词，shi 没有它）；设备上不跑。

### PR-35 [P1] 0.3.0 做的备份被拒绝，什么都不变
- **前提**：要测的这一版正式版，重置过（README「重置」）；`uat/fixtures/upgrade/v0.3.0/backup.zip` 放到"下载"。
- **操作**：**备份与恢复 → 从备份恢复** 选它并确认；读弹出的提示；回设置看 **输入法**、**通用输入**、自定义短语，回测试页打 d z。发版时用 gate 3（`python3 uat/gates/gates.py backups <new.apk> --old <dir>`，uat/gates/README.md）跑：它对 v0.3.0 的 `backup.zip` 期望被拒绝、设置不变，过了就算这一条过，不用再手工做一遍。
- **预期**：恢复被拒绝，提示写着这个备份来自 0.3.0 或更早的版本，要先在 0.4.x 里恢复、打几个字、停一下、重新备份；应用不重启，设置和词都没变（输入法还是默认的，自定义短语里没有 dz，dz 打不出「北京市海淀区」）。这一条在发版时用正式版跑。

### PR-36 [P1] 恢复 0.3.1 做的备份
- **前提**：同 PR-35，换成 `uat/fixtures/upgrade/v0.3.1/backup.zip`。
- **操作**：同 PR-35（发版时同样由 gate 3 跑），照 `v0.3.1/README.md` 核对。
- **预期**：README 列的设置和学到的词都在；没有报错。这一条在发版时用正式版跑。

### PR-37 [P1] 恢复 0.3.2 做的备份
- **前提**：同 PR-35，换成 `uat/fixtures/upgrade/v0.3.2/backup.zip`。
- **操作**：同 PR-35（发版时同样由 gate 3 跑），照 `v0.3.2/README.md` 核对：看输入法（拼音、英文、双拼）、性能档位、括号成对、键盘高度；打 g u o j i a、d z、j i n g m i a o y u。
- **预期**：双拼在列表里、顺序照旧；性能档位中档、括号成对关、键盘高度高；guojia 出「國家」；dz 第一候选是「北京市海淀区」；「鲸喵屿」排第一；`,` 是自带的「，」（0.6.1 起备份里的标点表不恢复）。这一条在发版时用正式版跑。

### PR-39 [P1] 系统「文件」应用里没有幽默输入法
- **前提**：设备上装了要测的版本。
- **操作**：`adb shell dumpsys package <包名> | grep -i -A3 provider`；打开系统「文件」应用，看左侧的根目录列表。
- **预期**：没有 `DocumentsProvider`（没有 `android.content.action.DOCUMENTS_PROVIDER` 的 provider）；文件应用的根目录里没有幽默输入法。
- **JVM**：`BackupUatTest.noDocumentsProviderForTheFilesApp`（manifest 里的 provider 没有一个是 DocumentsProvider，也没有应答 `DOCUMENTS_PROVIDER` 的；没有它文件应用就列不出）；设备上不跑。
- **备注**：脚本只查 `dumpsys`；文件应用的根目录手工看一眼。

### PR-44 [P1] 备份带上网址和邮箱的列表和记下的内容
- **前提**：B0-设置，在 **通用输入 → 网址和邮箱** 改过列表、关掉了「记住打过的邮箱地址」，并记住过地址。
- **操作**：**用户数据 → 备份全部**；**清除数据** 后重新设置，**从备份恢复** 刚才的文件；回到 **网址和邮箱**。
- **预期**：两个列表、开关、记住的地址都和备份前一样；后缀的排序（用过的次数）也恢复。
- **JVM**：`BackupUatTest.aBackupBringsTheAddressListsAndWhatTheyLearned`（备份里的次数、地址、两个列表、开关原样恢复，读得回来）；设备上不跑。

### PR-45 [P1] 学习备份带上后缀次数和记住的邮箱地址，恢复时合并
- **前提**：B0，记住过 zhang@gmail.com，@gmail.com 用过几次。
- **操作**：**用户数据 → 学习备份 → 复制备份**（或等自动备份）；然后在邮箱框打 li@qq.com 离开；**从这份备份恢复**；看 **通用输入 → 网址和邮箱**；再点「退回恢复前」再看。
- **预期**：恢复后两个地址都在，li@qq.com 在前；@gmail.com 的次数取两边大的（不相加）。退回后只有 li@qq.com。用 0.4 做的学习备份恢复，不动这里的地址。
- **JVM**：`BackupUatTest.aLearningBackupBringsWhatTheAddressBarLearned`（引擎做的备份带上地址，恢复时合并、取大次数、手机上的在前，退回恢复前回到原样）；设备上不跑。
- **iOS**：`youmo-typist` 的 `tests::addresses`（按学习目录登记的地址簿随学习备份导出、恢复时合并、退回恢复前换回）；设备上不跑。学到的词、加的词随 **备份全部** 走、恢复、撤销，只有 App 自带的文字包时也一样：BackupTests 的 testTheLearningWithTheAppsOwnPackAlone；界面上走一遍是 `ios/tools/sim-test.sh` 的 testBackup。

### PR-46 [P1] 从「备份全部」恢复时邮箱地址也是合并，退回恢复前是手机原来的
- **前提**：B0，旧手机记住过 zhang@gmail.com（@gmail.com 用过 3 次），做了「备份全部」；这台手机记住过 li@qq.com。
- **操作**：**用户数据 → 从备份恢复** 旧手机的文件；看 **通用输入 → 网址和邮箱**；再到 **学习备份** 点「退回恢复前」再看。
- **预期**：恢复后两个地址都在，li@qq.com 在前，@gmail.com 是 3 次；退回后只有 li@qq.com。其余设置是文件里的。
- **JVM**：`BackupUatTest.aSettingsBackupsAddressesMergeWithThePhones`（文件带着学习备份时设置里的地址留手机的，引擎启动时合并文件里的，退回恢复前回到手机的）；设备上不跑。
- **iOS**：`ffi-ios` 的 `addresses_door` 单测 `a_backups_addresses_are_merged_as_the_engine_opens_and_go_with_a_revert`（恢复留下的学习在下次打开引擎时把地址并进 App Group 的 `addresses`，退回恢复前换回）；设备上不跑。

### PR-73 [P1] 恢复 0.4 的备份：九键拼音从列表去掉，和直接升级一样
- **前提**：要测的这一版，重置过；手机里有一个 0.4.x 导出的用户数据 `.zip`，导出前在 0.4 里加了九键拼音并拖到最上面（列表：九键拼音、拼音、英文）。没有现成的文件（`uat/fixtures/upgrade/v0.4.0` 的 `backup.zip` 里没有九键拼音），手工做：在模拟器上装 v0.4.0 的正式包（`gh release download v0.4.0 -p '*text-arm64*'`），**输入法 → 添加** 九键拼音并拖到最上面，**备份与恢复 → 备份全部**，把 zip 拉出来；再装要测的这一版、重置，把 zip 放进「下载」。
- **操作**：**备份与恢复 → 从备份恢复**，选这个文件并确认；应用重启后看 **输入法** 列表和 **输入法 → 拼音 → 键盘**。
- **预期**：恢复成功；列表是拼音、英文，没有九键拼音（和从 0.4 直接升级到这一版一样，见 docs/pinyin.md 九键一节）；拼音的 **键盘** 照备份里的（0.4 没有这项，是全键盘），要用九键自己选「九键」。
- **JVM**：`KotlinHostTest.aZeroFourBackupsNineKeysPinyinIsDroppedFromTheList`（恢复带 `engine-t9` 的 0.4 profile 后重启，列表是拼音、英文，拼音的键盘不变）；设备上不跑。

### PR-50 [P2] 恢复备份时手机空间不够：停下提示，什么都不改
- **前提**：B0-设置，加词「澜境花园」，**备份与恢复 → 备份全部** 存到"下载"；然后以 root 用一个大文件把 `/data` 填满（模拟器上 `adb root` 后 `adb shell fallocate -l <剩余大小> /data/local/tmp/fill`，剩余大小看 `adb shell df /data`）。
- **操作**：**备份与恢复 → 从备份恢复** 选那份备份，确认；看提示；回测试页打 lanjinghuayuan；再删掉大文件（`adb shell rm /data/local/tmp/fill`），再恢复一次。
- **预期**：第一次提示「备份放不下：手机剩余空间不够」，应用不重启，设置和词库都还是恢复前的（「澜境花园」还在）；删掉大文件后恢复成功，应用重启。
- **JVM**：`UserDataManagerTest.aBackupBiggerThanTheRoomLeftStopsAsItIsUnpacked`。

### PR-51 [P1] 删除与同名主题包并存的 3.0 主题：只删选的那张卡
- **前提**：B0-设置；有一个自定义的 3.0 主题 `X`（例如 ST-09 推的 `uat-theme.theme` 导入后的那个）。
- **操作**：**备份与恢复 → 备份全部**；在 **外观 → 主题** 里导出 `X` 再导入导出的文件（4.0 包 `X` 替换了 3.0 的 `X`）；从刚才的备份恢复（这时 3.0 的 `X` 和包 `X` 并存，两张卡）；长按 3.0 的那张卡 **删除**，确定，看主题列表并点剩下那张。再从备份恢复一次，这回长按包的那张卡删除。
- **预期**：每次只删选的那张卡，另一张还在，点它键盘照常换成它（背景图正常），没有退回默认主题或丢图。
- 真机或模拟器上手工跑（要恢复备份造出两张同名卡），不在自动跑里。

### PR-52 [P1] 从备份恢复：改过名的备份能恢复，不是备份的文件、条目太多的被拒绝
- **前提**：B0-设置，加词「澜境花园」，**备份与恢复 → 备份全部**。
- **操作**：从备份恢复三种文件：这份备份改名成 `youmo_backup.bak`；一个不是备份的 zip（`other.zip`）；条目（文件和文件夹）超过 10 万个的 zip。
- **预期**：`other.zip` 提示「找不到用户数据的元数据」，应用不重启，什么都没变；`youmo_backup.bak` 照常恢复（名字不以 `.zip` 结尾也行），「澜境花园」在；条目太多的马上提示「备份里的条目超过 10 万个，不是本应用的备份」（先读 zip 末尾的目录记录数条目，不先解开），什么都不恢复。不是 zip 的文件（开头不是 zip 的头）马上提示「这个文件不是本应用的备份」，不先复制；zip 被截掉末尾、读不到目录记录的也这样提示；超过 2 GB 的提示「文件超过 2 GB，不是本应用的备份」；比剩余空间的一半还大的提示「备份放不下：手机剩余空间不够」。键盘一直没启动完时提示「键盘还在启动，没等到它启动完：什么都没有恢复。请稍后再试」，什么都不恢复（设备上造不出）。
- **JVM**：`BackupEntriesTest.aFileIsCopiedOnlyIfAZipOfSizeAndRoomAndReadByItsEndRecord`（视频只读了开头 4 字节就拒绝、没复制；超过上限的、比剩余空间一半大的，复制时拒绝、什么都没解开；截掉末尾记录的、末尾记录说的条目放不进目录的，不是备份；65 536 个条目读 zip64 的记录；一小时前留下的副本删掉、刚建的留着）、`BackupEntriesTest.aFullFieldIsReadFromZip64OnlyWhereItsRecordIsThereAndHolds`（正好 65 535 个条目、没有 zip64 的照常读；字段全满却没有 zip64 定位记录、定位记录指到文件外或放不下、zip64 记录里的数读成负数的，都不是备份）、`BackupEntriesTest.aBackupOfTooManyEntriesIsRefusedBeforeAnyIsUnpacked`（11 个条目、上限 10：按 zip 末尾的目录记录拒绝，一个都没解开；目录只记了 1 个的照样在解开时拦下；10 个通过；zip 的临时副本都删掉）、`UserDataManagerTest.aBackupOfTooManyEntriesStopsAsItIsUnpacked`（11 个条目、上限 10 报错，10 个通过）、`UserDataManagerTest.aFileWithoutTheMetadataIsRefusedAndNothingChanges`（不是备份的拒绝、什么都没变）；名字不以 `.zip` 结尾的照常恢复：恢复只读选中文件的内容、不看名字，没有能因名字失败的 JVM 测试，选择器里选得到并恢复见 PR-52a（手工）；键盘还在启动：`HostRestartTest.aHostStuckStartingIsNotStoppedAndSaidSo` 只断言 `HostDaemon` 等不到启动完时不停、返回 false，恢复页由此提示的那一句没有测试（`BackupFragment` 直接调 `HostDaemon.stopFcitx()`，没有接缝）；设备上不跑。

### PR-52a [P1] 从备份恢复：系统文件选择器里选得到改过名的备份和任何文件
- **前提**：B0-设置，加词「澜境花园」，**备份与恢复 → 备份全部** 存到"下载"；在"下载"里把它复制一份改名成 `youmo_backup.bak`；另放 `other.zip`（`fixtures` 里任何一个文件压成的 zip）和 `many.zip`（电脑上 `python3 -c "import zipfile;z=zipfile.ZipFile('many.zip','w');[z.writestr(f'd{i}/','') for i in range(100001)];z.close()"`，几 MB，`adb push` 到 `/sdcard/Download/`）；再放一张图片 `shot.png`（`adb shell screencap -p /sdcard/Download/shot.png`）。
- **操作**：**备份与恢复 → 从备份恢复**，在系统文件选择器里先选 `other.zip`，看提示；再选 `many.zip`，看提示；再选 `shot.png`（误选了照片），看提示；再选 `youmo_backup.bak` 并确认。
- **预期**：选择器里四个文件都列着、都能选（选择器不按文件类型过滤：`.bak` 不算 zip，图片也列着）；`other.zip` 提示「找不到用户数据的元数据」，`shot.png` 马上提示「这个文件不是本应用的备份」，`many.zip` 马上（几秒内，不长时间显示「加载中」）提示「备份里的条目超过 10 万个，不是本应用的备份」，这三次应用都不重启、什么都没变；`youmo_backup.bak` 照常恢复，应用重启，「澜境花园」在。
- 系统文件选择器是系统界面，在真机或模拟器上手工跑；拒绝和恢复本身见 PR-52 的 JVM 测试（`UserDataManagerTest.aFileWithoutTheMetadataIsRefusedAndNothingChanges` 的两行：不是备份的 zip、根本不是 zip 的文件）。

### PR-52b [P2] 条目太多的 zip 马上被拒绝（设备）
- **前提**：B0-设置；电脑上 `python3 -c "import zipfile;z=zipfile.ZipFile('many.zip','w');[z.writestr(f'd{i}/','') for i in range(100001)];z.close()"`，`adb push` 到 `/sdcard/Download/`。
- **操作**：**备份与恢复 → 从备份恢复**，确认后在文件选择器里选 `many.zip`，计时到出提示。
- **预期**：几秒内（脚本限 8 秒，含点下去后的 1 秒等待和读屏）提示「备份里的条目超过 10 万个，不是本应用的备份」，不长时间显示「加载中」；应用不重启，什么都没变。0.6.1 以前要先「加载中」约 31 秒（先解开十万个文件夹再拒绝）。
- 拒绝本身见 PR-52 的 JVM 测试（`BackupEntriesTest.aBackupOfTooManyEntriesIsRefusedBeforeAnyIsUnpacked`）；这里在设备上看等多久。

### PR-53 [P1] 恢复备份后单手模式仍在记住的那一侧
- **前提**：B0-设置；按 TB-20 把单手模式切到左侧再关掉。
- **操作**：**备份与恢复 → 备份全部**，再 **从备份恢复** 这一份；应用重启后回测试页，点工具栏 **⋯ → 单手模式**。
- **预期**：键盘缩到左侧（恢复后不把记住的一侧改回右侧）。
- **JVM**：`AppPrefsTest.theOneHandedSideRememberedIsKeptAfterAnImport`（导入备份后的那次启动，记住的左侧不变）；设备上不跑。

### PR-54 [P1] 无痕框里长按候选：只有读音行和卡，没有菜单项，不学
- **前提**：B0，测试页无痕框（不学习）。
- **操作**：打 yinhang，长按「银行」，点读音行，点「行」；清空，再打 yinhang。
- **预期**：只有读音行，点开词卡、字卡照常，没有屏蔽、固定首位等菜单项；之后打 yinhang「银行」的位置不变（没学）。
- **JVM**：app `CandidateMenuUatTest.aFieldThatLearnsNothingHasTheCardAndNoLines`；设备上不跑。

### PR-55 [P1] 从 0.6.0 升级：手写在列表第一个
- **前提**：0.6.0 装着，输入法列表是手写、英文；装 0.6.1 覆盖升级。
- **操作**：打开键盘；看 **输入法** 列表；看工具栏。
- **预期**：列表变成拼音、英文（拼音顶替了手写的第一位）；打开键盘时手写已经开着（工具栏的 **手写** 亮着、钉在常驻区），可以接着写；键盘上方提示一次「手写已并入工具栏……拼音顶替了它在输入法列表里的位置」，以后不再提示。
- **JVM**：`KotlinHostHandwritingTest.zeroSixsHandwritingInputMethodMovesOntoTheToolbarAndTheUserIsToldOnce`（列表、开着、写回的 profile 没有手写、只提示一次）、`HandwritingRetireTest.eachGroupWithoutHandwriting`（ime-core：各种组里去掉手写）；设备上不跑。

### PR-56 [P1] 从 0.6.0 升级：手写不在第一个，在键上划是键盘手写
- **前提**：0.6.0 装着，列表是拼音、英文、手写，**在键上划** 选了键盘手写；装 0.6.1 覆盖升级。
- **操作**：打开键盘；看列表、**通用输入 → 在键上划**、工具栏。
- **预期**：列表是拼音、英文；在键上划变成「关」；手写关着，按钮钉在常驻区；两条提示各一次（列表那条、在键上划那条）。
- **JVM**：`AppPrefsTest.zeroSixsKeyHandwritingIsOffWithTheToolbarsHandwritingPinned`（键盘手写变成关、要提示；没排过的工具栏和排过的都把手写钉上；滑行输入不动）、`KotlinHostHandwritingTest.zeroSixsHandwritingInputMethodMovesOntoTheToolbarAndTheUserIsToldOnce`、`HandwritingRetireTest.eachGroupWithoutHandwriting`；设备上不跑。

### PR-57 [P1] 恢复 0.6.0 的「备份全部」
- **前提**：一份 0.6.0 的「备份全部」：列表里有手写（第一个），手写里学过「澜」（选过几次）。
- **操作**：**备份与恢复 → 从备份恢复** 这一份；应用重启后打开键盘，写「澜」。
- **预期**：和 PR-55 一样：列表是拼音、英文，手写开着、按钮钉上，提示一次；写「澜」的候选排序和 0.6.0 里一样（学过的手写记录照旧读）。
- 要 0.6.0 做的备份，在真机或模拟器上手工跑；恢复后每次启动读 profile 时去掉手写，和升级走同一条路（PR-55 的 JVM 测试）。

### PR-58 [P1] 从 0.6.0 升级：手写切成了繁体
- **前提**：0.6.0 装着，列表是手写、英文，手写里打开了繁体；装 0.6.1 覆盖升级。
- **操作**：打开键盘（手写开着），写「门」上屏；关掉手写打 men。
- **预期**：上屏「門」；拼音打 men 也出繁体（拼音顶替了手写的第一位，也接过它的繁体，用户定 Q12）。手写不在第一个时它的繁体没了，提示里说一句「现在写的字跟着所在输入法的简繁」。
- **JVM**：`KotlinHostHandwritingTest.zeroSixsTraditionalHandwritingIsPinyinsWhereItTookItsPlace`（拼音顶替时繁体给拼音；不在第一个时去掉并在提示里说）、`HandwritingRetireTest.traditionalHandwritingGoesToPinyinWhereItTookHandwritingsPlace`（ime-core）；设备上不跑。

### PR-59 [P1] 从 0.6.0 升级：分体、单手、悬浮换成两种键盘样式，样子不变
- **前提**：0.6.0 装着，依次用这四组设置各升级一次（或做 0.6.0 的「备份全部」再在 0.6.1 恢复）：① 分体键盘关、单手模式靠右；② 分体键盘总是；③ 悬浮键盘开；④ 分体键盘屏幕够宽时、单手模式开。
- **操作**：装 0.6.1 覆盖升级（或恢复），竖拿、横拿各点一次框；打开 **外观 → 大小与样式** 看两项。
- **预期**：竖拿横拿都和 0.6.0 一样：① 竖屏单手靠右、横屏单手；② 两边都分体；③ 两边都悬浮，拖回底部是原来的（不分体 / 宽屏横屏分体）；④ 竖屏单手，宽 ≥ 600 dp 的横屏仍分体（0.6.0 分体时不单手），宽不到 600 dp 的横屏是普通（唯一的例外，0.6.0 在这里是单手）。设置页两项显示的就是看到的样子。单手的那一侧照旧。
- **JVM**：`KeyboardStyleTest.from060EachShapeAsItShowed`、`KeyboardStyleTest.from060FloatingOverWhatShowedDocked`（ime-core：换算表）、`KeyboardStyleMigrationAppTest.onTheWideScreenTheLandscapeOneIsNotWritten`（④：横屏不写，按屏宽定）、`KeyboardStyleMigrationAppTest.alwaysSplitFloatingIsFloatingOverSplitBothWays`、`KeyboardStyleMigrationAppTest.onlyOnceAndAStyleStoredIsKept`（只换一次，旧的三项留着）；真的升级发版时手工看一次。

### PR-62 [P1] 恢复带改过标点表的备份：用自带的标点
- **前提**：0.6.0 里 **通用输入 → 中文标点** 把 `,` 改成「、」，**备份全部**（或上游 Fcitx5 for Android 改过标点后导出的用户数据）；装 0.6.1。
- **操作**：**备份与恢复 → 从备份恢复** 选这份备份；应用重启后回测试页点底排的 **，**，看备份里的自定义短语。
- **预期**：打出「，」（自带的），不是「、」；备份里的短语等照常恢复。备份全部仍把标点表目录打进去（没有就没有），只是恢复时不用。
- **JVM**：`PunctuationRestoreTest.aRestoredPunctuationTableIsDropped`（本应用和上游的备份各一次：标点表删掉，同目录的其它文件和短语照常）、`BackupUatTest.aBackupRestoredReplacesSettingsAndPhrasesItsPunctuationTableDropped`；设备上不跑。

### PR-60 [P2] 0.6.1 的备份恢复到 0.6.0，再升回来
- **前提**：0.6.0 升到 0.6.1 前分体键盘关；0.6.1 里把横屏键盘样式改成悬浮，做「备份全部」。
- **操作**：装回 0.6.0 恢复这份备份，看键盘和设置；在 0.6.0 里把悬浮键盘打开；再装 0.6.1 覆盖升级。
- **预期**：0.6.0 不崩，照升级前的设置（不分体、不悬浮；0.6.1 的样式它不认）；升回 0.6.1 后用的是降级前 0.6.1 的样式（横屏悬浮、竖屏普通），0.6.0 里打开的悬浮不再换算过来。
- **设备**：手工（要 0.6.0 的包）；只换一次由 `KeyboardStyleMigrationAppTest.onlyOnceAndAStyleStoredIsKept` 钉住。

### PR-61 [P1] 从 0.6.0 升级：横屏高度
- **前提**：0.6.0 装着，**键盘高度** 选"高"，开过悬浮键盘并在横屏把它拖到中间；做一份「备份全部」。装 0.6.1 覆盖升级。
- **操作**：看设置里的键盘高度；横屏点「普通文本」框；开悬浮键盘看；恢复刚才的备份再看；再装回 0.6.0。
- **预期**：设置里仍显示"高"；横屏按新表（手机每行约 54 dp，碰到给应用留的 120 dp 时压矮）；横屏悬浮键盘的大小和位置和 0.6.0 一样；恢复备份后一样；装回 0.6.0 回到原来的高度（同一个数按 0.6.0 的百分比用）。
- **JVM**：`KeyboardAreaTest.aPhoneTurnedAsksForFourRowsOf48`（横屏 4 × 48 dp、悬浮基准是屏高的 49%）；升级、降级在设备上做。

### PR-63 [P1] 从 0.6.0 升级：已装主题包的 ⇧ 变分词；恢复 0.6.0 的备份带进来的也变，0.6.1 的备份的不变
- **前提**：发版前、正式签名；0.6.0 装着，「下载」里有 ST-143 的 `uat-shift060.theme`、`uat-shift060b.theme`，再改名做一个 `uat-shift060c.theme`。
- **操作**：0.6.0 里导入 `uat-shift060` 并选用，再导入 `uat-shift060b`，做「备份全部」（备份 A），删掉 `uat-shift060b`。装 0.6.1 覆盖升级，打 `xi` 看 ⇧ 那格。恢复备份 A，重启后选用 `uat-shift060b` 打 `xi`。再在 0.6.1 里删掉 `uat-shift060b`、导入 `uat-shift060c`，做「备份全部」（备份 B），删掉 `uat-shift060c`，恢复备份 B，选用它打 `xi`。
- **预期**：升级后 `uat-shift060` 打字时那格是「分词」；备份 A 带进来的 `uat-shift060b` 也是分词；备份 B 带进来的 `uat-shift060c` 仍是 ⇧。
- **JVM**：`ThemeSeparatorMigrationTest.aRestoreOfABackupOfBefore061RecordsItsPacks`（0.6.0 的备份记下它的包，0.6.1 的不记）、`ThemeSeparatorMigrationTest.thePacksRestoredFromABackupOfBeforeAreGivenItAtTheNextStart`（记下的包下次启动改、手机上别的不动）；升级、恢复在设备上做。

### PR-64 [P1] 导入的键盘布局随备份走，恢复时和手机上的合并
- **前提**：B0-设置；**外观 → 布局** 导入了 `uat-qwerty-1.0.layout`（ST-148）。
- **操作**：**备份与恢复 → 备份全部**；导入 `uat-qwerty-1.1.layout` 替换它；**从备份恢复** 选刚才的备份，等应用重启后看 **外观 → 布局**，长按 UAT 26 键看信息。再恢复一份 0.6.0 做的备份（没有布局），看布局页。
- **预期**：恢复后 UAT 26 键是备份里的 1.0（备份里有的同 id 换掉手机上的）；恢复 0.6.0 的备份后 UAT 26 键还在（备份里没有布局，不动手机上的）。
- **JVM**：`BackupLayoutsTest.theLayoutsGoWithABackupAndAreLaidOverThePhones`（备份里有 `layouts/`、没写完的不进、同 id 换掉、手机上别的留着、`.converted` 合并）、`BackupLayoutsTest.aBackupWithoutLayoutsLeavesThePhonesAndOneForgedIsNotTakenAsItSays`（没有布局的备份不动手机上的；文件名和 id 对不上、读不了的不恢复）；设备上不跑。

### PR-68 [P1] 恢复 0.6.0 的备份：备份里主题带的 18 键放进 外观 → 布局，选着它的输入法换上
- **前提**：B0-设置；一份 0.6.0 做的备份，里面有用着的主题包「薄荷」（带 `layouts/k18.xml`，17 键），拼音的 **键盘** 是「18 键」；一份 0.6.1 做的备份，备份时「薄荷」带的布局已经在 外观 → 布局 里。
- **操作**：**从备份恢复** 选 0.6.0 的那份，等应用重启；看 **外观 → 布局**、**输入法 → 拼音 → 键盘**，到测试页弹出键盘。再恢复 0.6.1 的那份。
- **预期**：恢复 0.6.0 的备份后，布局页有「薄荷 · 17 键」，拼音的 **键盘** 是它，键盘和 0.6.0 里一样是 17 键，提示一次「主题「薄荷」带的17 键已放进 外观 → 布局，拼音正在用」。恢复 0.6.1 的备份不再转、不改选择（备份里的布局和选择本来就是转过的）；0.6.1 的备份带进来、备份里还没转过的主题，它的布局放进列表，不换选择；导入时没勾 **一起导入** 的主题恢复后也不放进列表。换不换看备份里的转换记录有没有 0.6.1 的标记（`#l7`），不看版本号：0.6.1 测试版的备份也换。升级后第一次启动还在把主题带的布局放进列表时恢复：被拒的备份（太旧等）什么设置都没拷进来，升级该换的照样换上、提示照样出，不因为这次恢复丢掉；换已经开始了才来的恢复等它换完，再拷备份的设置（备份的盖过换的）。
- **JVM**：`ThemeLayoutsToListTest.aBackupOf060sPacksIsListedAtTheStartAfterItsRestoreItsChoicesSwitched`（0.6.0 的记下要换、0.6.1 的转过的不记、没转过的只放进列表、测试版的（有布局没有 `#l7`）要换、0.6.1 没有布局的只放进列表、两次恢复之间没启动时有一次要换就换、下次启动放进列表并换上、只动备份带来的主题）、`ThemeLayoutsToListTest.aRestoreOf061sPacksListsThemAndChoosesNone`、`onePackImportedUntickedIsRecordedNotListed`（没勾一起导入的记下、不放进列表）、`aRestoreAsTheStartListsDropsItsSwitchOnlyPastItsChecks`（升级后第一次启动还在后台转换时恢复：等转换做完；过了检查的不再换，恢复记下的留给下次启动；被拒的照样换上、提示照样出）、`aRestoreWaitsForASwitchBegunBeforeIt`（换已经开始时来的恢复等它换完，备份的设置盖过换的）；要 0.6.0 的备份，设备上不跑。

### PR-69 [P1] 收藏进备份，敏感的收藏不进
- **前提**：B0，复制「公园」并收藏；按 PR-08 的前提放上标为敏感的「mima1234」并收藏。
- **操作**：**备份与恢复 → 备份全部**；重置应用（README「重置」）；从这个文件恢复；打开剪贴板面板点 **收藏** 标签。
- **预期**：收藏页只有「公园」（敏感的不进备份）。
- **JVM**：`BackupFavoritesTest.theFavouritesGoInTheBackupTheSensitiveOnesNot`；设备上不跑。

### PR-70 [P1] 恢复时收藏和手机上的合并
- **前提**：B0，复制「公园」并收藏，放上标为敏感的「mima1234」并收藏；**备份全部**；再复制「散步」并收藏。
- **操作**：**不重置**，从这份备份恢复，看确认框；恢复后看收藏页和最近页；再恢复一次。再拿一份 0.6.2 的备份（置顶了「钉」）恢复。
- **预期**：确认框写着「输入法列表、学到的词、导入的词库和剪贴板收藏与手机上现有的合并，剪贴板最近记录不动」；收藏页「公园」「散步」「mima1234」都在，「公园」只一条，再恢复一次不多；最近页不变；0.6.2 备份里置顶的「钉」也在收藏里。手机上的剪贴板库一时打不开（读写出错、被占用、空间满了、没有权限）时恢复失败、什么都不改；库文件坏了的照样恢复（只在 JVM 上断言）。
- **JVM**：`BackupFavoritesTest.aRestoreReplaces最近AndMergesTheFavouritesThePhonesSensitiveOnesKept`、`BackupFavoritesTest.aDirectoryWhereTheFavouritesAreKeptIsMovedOutOfTheWay`、`BackupFavoritesTest.aLibraryUnopenableForNowFailsTheRestoreBeforeAnythingIsReplaced`（手机上的库一时打不开：恢复失败，什么都不改）、`BackupFavoritesTest.aCorruptLibraryIsRestoredOver`（库文件坏了：照样恢复）、`BackupFavoritesTest.anOlderBackupsPinIsAFavouriteBesideThePhones`（按 0.6.2 的表写入置顶的一行当夹具）、`BackupFavoritesTest.aRestoreNotYetOpenedKeepsItsPhonesFavouritesThroughTheNext`、`BackupFavoritesTest.theFavouritesKeptAtARestoreNeverGoInABackupNorComeFromOne`、`ClipboardFavoritesTest.theFavouritesKeptAtARestoreAreMergedAtTheNextOpen`、`ClipboardFavoritesTest.aKeptFileNeverReadableIsDroppedNotTriedAtEveryStart`；设备上手动，发版时跑。

### PR-77 [P0] 备份全部再在同一台恢复：都和备份时一样，剪贴板最近不动
- **前提**：B0-设置，按 PR-10 加好短语、词和词库；每页候选数 5；收藏「公园」。
- **操作**：**备份全部**；删掉那条短语、每页候选数改回 7、取消收藏；复制「散步」；从这份备份恢复。
- **预期**：确认框是新的（PR-10）；重启后短语、词、词库、每页候选数 5、收藏「公园」都回来；最近页里「散步」还在。Android 10 和 11 以上各跑一次（数据在两个存储上，备份里要有 `external/` 下的文件）。
- **JVM**：`LegacyBackupGoldenTest.theNewBackupRestoresAsTheOldOneWithoutItsClipboard`（空的和用着的手机上，恢复结果和 0.7.1 的备份去掉剪贴板一样）、`PortableRestoreTest.androidsOwnGoesByTheOldRulesOnBothVolumesTheClipboardKeptAndIsUndone`。

### PR-79 [P1] 一个入口认两种备份
- **操作**：**从备份恢复** 先选 0.7.1 正式版做的 `.zip`，再选这一版做的 `.youmobackup`。
- **预期**：`.zip` 的确认框和恢复结果同 0.7.1（剪贴板最近条目照备份覆盖）；`.youmobackup` 的是新确认框。两种都能撤销。

### PR-81 [P1] 更新的版本做的备份
- **操作**：恢复一份 `format` 是 2 的；恢复一份自定义短语那一项 `v` 是 2 的。
- **预期**：第一份提示「这个备份来自更新的版本，请先升级应用」，什么都不变；第二份其余的恢复，短语留手机上的，详情里说「自定义短语：要更新的版本才能恢复」。
- **JVM**：`PortableRestoreTest.aSkippedItemLeavesThePhonesOwn`；格式和各项的版本由 youmo-backup 的测试查；设备上手工。

### PR-82 [P1] 坏的 .youmobackup 被拒，什么都不变；备份写到一半失败时说清楚
- **操作**：恢复截断的、中间改了一个字节的、空的（0 字节）。再 **备份全部**，选一个旧备份替换，写到一半让它失败（只在 JVM 上）。
- **预期**：提示「备份不完整：什么都没有恢复」或「这个文件不是本应用的备份」，应用不重启，设置和短语不变，`files/.youmo-restore` 里没有留下东西。空的不出确认框，直接提示「这个文件不是本应用的备份」。备份失败时旧文件不删，弹出对话框说失败原因和「选的那个文件可能已经不完整，别当备份用」；已经离开这一页时用短提示，这句在最前。条目超过 5 万个（50,001）的 .youmobackup 被拒，提示「备份里的条目超过 5 万个，不是本应用的备份」，什么都不变（安卓、鸿蒙同）。
- **JVM**：`BackupPageUatTest.anEmptyFileIsRefusedBeforeTheConfirmation`（空文件：只有提示，没有确认框）、`BackupPageUatTest.aPickedFileMaybeDamagedIsToldInADialog`、`BackupPageUatTest.withThePageAwayItIsFirstInTheToast`、`PortableRestoreTest.whatHasNoFirstEntryIsNoBackupOfEitherKind`、`RestoreTextsTest.aFailureIsToldInItsOwnWords`（文案，含超过 5 万个条目那句）；其余在设备上。超过 5 万个条目的备份设备上不造：拒绝由 youmo-backup 的 `tests/hostile.rs` `memory_stays_small_whatever_the_file_says` 和 `src/tests.rs` 的条目上限断言（`TooManyEntries`）。

### PR-83 [P1] 撤销上次恢复
- **操作**：恢复后改一项设置、加一个短语，点 **撤销上次恢复** 并确认；另一遍恢复后不弹键盘直接撤销；再恢复一次，**清空学到的**（或清空剪贴板），看这一行。
- **预期**：两遍都回到恢复前：设置、短语、主题、学到的词；第二遍的确认框不说「这次不退」；清空后这一行灰掉；清空没做成（没清掉、先重启、未导入文字包、开机后未解锁）时这一行仍可用。说明里有到期日。
- **JVM**：`LearningClearedTest.onlyAClearThatHappenedDropsARestoresUndo`（只有清成了才丢掉恢复的撤销）。

### PR-85 [P1] 这一版的备份拿到 0.7.1：被拒，什么都不变
- **操作**：这一版 **备份全部**；在 0.7.1 正式版里 **从备份恢复** 选它。再在这一版的用户词库里另存一份学习备份，在 0.7.1 的用户词库里恢复。
- **预期**：提示「找不到用户数据的元数据」，设置和词不变；学习备份恢复成功，词和次数都在。这一条在发版时手工跑。

### PR-86 [P1] 恢复中途杀掉应用
- **操作**：恢复一份大的备份，确认后在不同时刻 `kill -9` 应用；重开。
- **预期**：数据是恢复前或恢复后的完整一份，没有半份；恢复后的那种「撤销上次恢复」可用；马上再选另一份备份，结果里没有两份混在一起。

### PR-87 [P1] 0.7.1 的备份和这一版的备份恢复出来一样，只差剪贴板最近
- **操作**：0.7.1 正式版上放满数据，**备份全部** 得 A；升级到这一版，**备份全部** 得 B；新装这一版，分别恢复 A、B。
- **预期**：设置、收藏、主题、布局、学到的词逐项相同；最近记录只有 A 带回。这一条在发版时手工跑。

### PR-89 [P1] 恢复做不完：说原因，3 次后能放弃
- **前提**：模拟器 debug 包，`adb root`。
- **操作**：(1) 让恢复提交后一步一直失败（对手机上要换掉的 `files/host-data/pinyin/customphrase` 做 `chattr +i`，目录不行：会在恢复前就被拒），点 **接着做上次恢复** 3 次，点 **放弃这次恢复，退回恢复前**。(2) 恢复一份 iOS 的备份，设置文件 `chattr +i` 让它写不进；停掉应用，`chattr -i`，把 `/data` 填满后重开；再腾出来重开。(3) `touch files/debug-one-volume` 后恢复一份带 `external/` 文件的备份。
- **预期**：(1) 「从备份恢复」变成「接着做上次恢复」，下面说「上次恢复还没做完…」，「撤销上次恢复」灰着；每点一次应用重启再试；3 次后出现放弃那一行，点了之后数据回到恢复前，「撤销上次恢复」仍指上一次；放弃后清空剪贴板，最近和收藏都空。(2) 说「存储空间不够」，腾出来重开后做完。(3) 马上提示「「…」所在的存储没法和应用数据一起安全地换，什么都没有恢复…」，什么都不变。

### PR-97 [P1] 备份全部点名说恢复时会跳过的项，恢复时手机上的那项不动
- **前提**：debug 包，B0-设置；以 root 把 `/data/data/<包名>/files/host-data/pinyin/customphrase` 换成一个超过 16 MB 的自定义短语文件（照原来的格式，多复制几遍；模拟器上 `adb root` 后 `adb push`，`chown` 回应用的用户）。
- **操作**：**备份与恢复 → 备份全部** 存到"下载"，看备份完的提示；再 **从备份恢复** 选它，看确认框，确认；等应用重启后看自定义短语页。
- **预期**：备份成功，提示里点名「自定义短语 (customphrase)：这一项太大，恢复时会跳过」；确认框把自定义短语列在跳过的里面；恢复后手机上的自定义短语还是那个大文件里的，没有被清空，别的项照常恢复。

### PR-98 [P1] iOS、鸿蒙的备份恢复到安卓：和自带主题包同名的主题跳过，确认框里说
- **前提**：B0-设置；iOS 或鸿蒙上导入一个名字（theme.xml 里的 name）叫「素雅」的主题，选它，**备份全部**。
- **操作**：在安卓上 **从备份恢复** 选这份，看确认框和「详情」，确认；看 外观 → 主题。
- **预期**：确认框把这个主题列在跳过的里面；恢复后主题页的「素雅」只有一个，是自带的那个，`theme/v4/` 下没有放进名叫「素雅」的目录；手机上原来选的主题不被换成它。
- **JVM**：youmo-backup `a_themes_directory_is_its_names_whatever_the_files_id`（安卓上名字和自带主题包相同的跳过）；设备上手工。

### PR-99 [P1] iOS：连着恢复两次、恢复完马上备份，恢复来的剪贴板收藏都在
- **前提**：iOS，剪贴板收藏是空的；两份备份 A、B，A 的收藏里有「甲」，B 的收藏里有「乙」。
- **操作**：**从备份恢复** A；不打开键盘、不复制东西，马上 **从备份恢复** B；再马上 **备份全部** 得 C。删掉收藏里的「甲」「乙」，**从备份恢复** C；打开键盘看剪贴板的收藏。
- **预期**：恢复 B 之后收藏里甲、乙都在（A 的没被 B 的盖掉）；C 带着甲和乙，备份完的提示不说收藏没带上；恢复 C 后两个都回来。
- **JVM**：没有：门在 XCTest 外；收藏的并入由 youmo-kept `restored_favourites_past_the_room_are_left_out_the_oldest_first` 查；设备上手工。

### PR-100 [P1] 鸿蒙：连着恢复两次、恢复完马上备份，恢复来的剪贴板收藏都在
- **前提**：鸿蒙；其余同 PR-99。
- **操作**：同 PR-99。
- **预期**：同 PR-99；另外 A 的收藏这时收不进来（键盘一直占着剪贴板）时，恢复 B 提示没做成，什么都不变。
- **JVM**：没有：门在 hypium 外；收藏的并入同 PR-99 由 youmo-kept 查；设备上手工。

### PR-143 [P1] iOS、鸿蒙：恢复安卓的备份后，说清哪些命令这台手机用不了，都留着
- **前提**：iPhone 或鸿蒙；安卓上做的备份：滑动里有 **选中至文首**、**选中至文尾**、**滑选**，滑动列里有 **撤销**，两指上滑是 **悬浮键盘**，点宠物是 **全选**（`uat/fixtures/backups/android-commands.youmobackup`）。
- **操作**：**从备份恢复** 它，看恢复完的提示；字体调到最大再恢复一次；开着旁白（屏幕朗读）再看一次。在这台手机上 **备份全部**，拿回安卓恢复，看这些命令。另外在这台手机上恢复一份它自己的、没动过这些设置的备份。
- **预期**：iPhone 上弹窗写「已恢复，键盘下次打开时生效」和「有 7 个命令这台手机用不了：全选、撤销、选中至文首、……。都留着，换回原来的手机照常。」（鸿蒙上写「换回安卓照常」），每个只说一次，名字和设置里的一样；鸿蒙上只有「撤销」（不是短提示，要点 **确定**）。只说自己改过的：安卓出厂就有的（A 键上的全选、栏上的撤销、重做、手写、麦克风）不说；选用的自己的布局里，键上的命令也算；什么都没改过的备份还是原来那句。备份来自鸿蒙、鸿蒙上都能用的，写「换回鸿蒙照常」。恢复没做完、同一次打开 App 里 **接着做上次恢复** 做完的，也说；App 重开以后才做完的不说。最大字体下能滑着看全，按钮点得到；读屏整句念。拿回安卓后每个命令都在原来的位置。安卓什么都做得到，不出。
- **Rust**：youmo-backup `a_backup_nobody_set_anything_in_says_nothing`、`each_list_the_user_set_is_looked_into`、`the_keys_of_a_layout_chosen_are_looked_into`、`it_works_on_the_phone_it_is_from_or_on_android`；来回一趟都还在、在那边改了别的也在：ffi-ohos `androids_commands_come_back_from_the_phones_that_do_not_do_them`（两个平台各一遍）。
- **iOS**：`BackupTests/testWhatThisKeyboardDoesNotDoIsSaidAndKept`、`BackupUITests` 的 `testRestoredFromAndroid`（两种字体各一张图）。
- **鸿蒙**：设备脚本 PR-143；`Backup.test.ets` 的 `names what a restore brought that this keyboard does not do`。

### PR-145 [P1] 鸿蒙：学习备份的恢复、退回还没做时，不备份也不恢复
- **前提**：鸿蒙；**学习备份** 里有备份，也恢复过一次。
- **操作**：点一份备份的恢复（或 **退回恢复前**），不打开键盘，去 **备份与恢复** 点 **备份全部**，再选 **从备份恢复**。打开一次键盘，回来再做。
- **预期**：两样都提示先打开一次键盘，什么都没动；打开过键盘就能做，备份里有刚恢复的学习。只排着删除时不拦。
- **单测**：`Settings.test.ets` 的 `a_restore_or_a_revert_not_done_yet_is_waited_for`。

### PR-147 [P1] iPhone、鸿蒙：备份里没有的那几样清空，太大没带上的不清
- **前提**：iPhone 或鸿蒙，加了自定义短语和常用词；一份同一平台做的、没有常用词的备份。
- **操作**：**从备份恢复** 它，看确认框；恢复后看 **常用词**；再 **撤销上次恢复**。另外恢复一份自定义短语超过 16 MB、没能带上的备份。
- **预期**：确认框写着会清空常用词，这个平台有页面、备份里没有的都列出来，手机上本来就没有的也列：生僻字屏蔽、快速输入、标点等配置，鸿蒙还有语音写法（iPhone 只带着它，不列也不清）。备份里有一部分的（安卓的备份常有简繁的配置、没有标点的），标点等配置只列在「会换成备份里的」；恢复后常用词是空的，撤销后回来。没带上短语的那份不清手机上的短语。学到的词只合并，从不清。
- **Rust**：youmo-backup 的 `export/tests.rs`（太大的不在 `owns` 里）、`inspect/tests.rs`；`inspect/tests.rs` 的 `a_kind_is_told_as_replaced_or_as_cleared_never_both`；ffi-ohos 的 `tests/backup.rs` 的 `what_this_platforms_backup_has_none_of_is_cleared_and_back_with_an_undo`。
- **iOS**：`BackupTests/testWhatTheBackupHasNoneOfIsClearedAndSaidAndBackWithUndo`。
- **鸿蒙**：harness 的 `RestoresHarness/whatTheBackupHasNoneOfIsClearedAndBackWithUndo`；确认框的字见 `Backup.test.ets`。

### PR-144 [P1] 资源包正在导入时不恢复备份
- **前提**：**资源包** 里正在导入一个包。
- **操作**：**备份与恢复 → 从备份恢复**，选一份备份。
- **预期**：提示正在导入，不出确认框；导入完再选就行；资源包页在问要不要替换时，提示先去那里选。反过来，恢复正在做时不开始导入，提示正在恢复备份。选的是学到的词的备份（`.fxlb`）时，和学习备份页的 **恢复学到的词** 一样问要不要合并，确定后合并。
- **JVM**：`BackupFragmentTest.aBackupPickedWhileAPackIsImportedWaits`、`nothingIsImportedOrRestoredWhileARestoreRuns`、`aLearningBackupPickedAsksToBeMerged`、`aLearningBackupPickedWithTheEngineNotLoadedSaysSo`（引擎没加载时照说，不说成不是本应用的备份），`PackImportsTest.theReplaceQuestionWaitsForThePagesAnswerOneFileAtATime`（问着要不要替换时的那句）；设备上不跑。

### PR-101 [P1] 上次恢复留下的旧文件导出成 zip；写到一半失败时说清楚
- **前提**：B0；留下一次中断的恢复（恢复中 `am force-stop`），备份页出现「上次恢复留下的旧文件」。
- **操作**：点它 → **导出**，存为 下载/kept.zip。再导出一次，写到一半让它失败（只在 JVM 上）；另一遍点导出后马上离开这一页。
- **预期**：提示「已备份到 kept.zip」（用文件名，不是 uri 末段），zip 里有旧文件；失败时旧文件不删，标题「上次恢复留下的旧文件」的对话框说原因和「选的那个文件可能已经不完整，别当备份用」；已经离开这一页时用短提示，这句在最前；原因的说法同 **备份全部**（PR-82）；导出中离开这一页，导出照样做完、提示「已备份到 kept.zip」，zip 完整。
- **JVM**：`BackupPageUatTest.theOldFilesCutShortAreToldInADialogUnderTheirTitle`（写到一半失败：对话框、标题、原因和那句）、`BackupPageUatTest.theOldFilesAreWrittenWholeWithThePageAway`（离开这一页后写完：提示用文件名，zip 里是旧文件）；其余在设备上。

### PR-102 [P1] 鸿蒙：别的程序不能让 App 打开键盘才开的页、分享剪贴板
- **前提**：B0，鸿蒙；剪贴板里至少有一条；App 停在首页，切到桌面。
- **操作**：`hdc shell aa start -a EntryAbility -b io.github.sraw.youmo --ps page pages/Clipboard --pi share 0`；看屏幕；再在输入框里点键盘的 ⚙。
- **预期**：命令只把 App 带到前台，停在首页：不进剪贴板页、不弹系统分享面板，也不提示「这一条已经删除」（id 0 那一条可能不存在：提示了就是参数被当真了）；点 ⚙ 照常打开设置（键盘是 App 自己的 uid）。
- **设备**：手工照做；App 只认自己的 uid 在 `EntryAbility.asked()`。

### PR-103 [P2] 鸿蒙、iOS：上次恢复的收藏放不进读不出的剪贴板时，恢复被拒、说清出路
- **前提**：鸿蒙模拟器或 iOS 模拟器；两份带剪贴板收藏的备份 A、B。
- **操作**：**从备份恢复** A；不打开键盘，把共享数据目录（鸿蒙的数据组目录、iOS 的 App Group）下的 `clipboard/clips.json` 换成读不懂的内容（如只写一个 `{`）；**从备份恢复** B，看提示。再到设置的 **剪贴板** 里 **全部清空**，**从备份恢复** B。
- **预期**：第一次恢复 B 被拒，提示「上次恢复的剪贴板收藏还没放进剪贴板，剪贴板现在读不出：什么都没有恢复。稍后再试；一直这样的话，在设置的「剪贴板」里全部清空（收藏也会删掉），再恢复」（iOS 是「在「剪贴板」里全部清空」），不是笼统的「没恢复成」，设置、词都没变；全部清空后恢复 B 做成，键盘剪贴板的收藏里是 B 的。
- **设备**：手工照做；拒绝在鸿蒙 `Restores.restore`、iOS `Restores.restore`，读不懂时报错由 youmo-kept `Clips::all` 给出。

### PR-90 [P1] 鸿蒙：安卓的备份、清空后自己的备份都能恢复，撤销换回去
- **操作**：鸿蒙版 设置 → **备份与恢复** → **从备份恢复** 选 `lib/engine-rs/backup/tests/handed-round.zip`，看确认框和「详情」，恢复，看主题页；打 `youmohou` 选第二个候选，选两次（选一次不一定排到第一；留在框里，马上删掉就不学了），再打一次看它在第一个。**备份全部** 存到下载；清空应用数据，恢复刚存的；**撤销上次恢复**。
- **预期**：确认框说是安卓手机（第二次是鸿蒙手机）上做的、换哪些、合并哪些、跳过几项。两次恢复后主题里都有薄荷，只有一份；剪贴板的「收藏」里都有「收藏」这一条；第二次之后 `youmohou` 第一个是选过的那个；撤销后主题没了，第一个换回原来的。不用重启应用，键盘下次打开就是新的。

### PR-91 [P1] 鸿蒙：恢复中途杀掉应用
- **操作**：确认恢复后马上、0.15 s、0.4 s 各杀一次应用和键盘（`aa force-stop`），重开应用看备份页、主题。
- **预期**：要么全是恢复前的、「没有可以撤销的恢复」，要么全是恢复后的、能撤销，撤销后回到恢复前。没有半份。

### PR-92 [P1] 鸿蒙：键盘上清掉最近，撤销上次恢复跟着没了
- **操作**：鸿蒙版 设置 → **备份与恢复** → **从备份恢复** 选 `lib/engine-rs/backup/tests/handed-round.zip`，恢复；回到输入框，点 **⋯** → **清掉最近** → **今天** → **清掉**；再进备份页。
- **预期**：恢复后「撤销上次恢复」能点；在键盘上清掉以后备份页写「没有可以撤销的恢复」（撤销会把清掉的词带回来，同安卓）。上次恢复留下了旧文件时，键盘另提示「上次恢复留下的旧文件里可能还有清掉的内容，可以在「备份与恢复」里删除」。

### PR-96 [P1] 鸿蒙：记住的邮箱地址随备份走，恢复时合并，退回恢复前换回
- **前提**：B0，鸿蒙。
- **操作**：在邮箱框打 zhang、点栏上的 @qq.com，换个框；**备份全部**；设置 → 通用输入 → **网址和邮箱**，**全部清空** → 删除；邮箱框里同样记住 li@qq.com；**从备份恢复** 刚才的文件；点一下输入框，看网址和邮箱页；回备份页 **退回恢复前**，点一下输入框，再看。
- **预期**：恢复后记住的地址有 zhang@qq.com 和 li@qq.com 两个（合并，不是替换）；退回后只剩 li@qq.com（同安卓 PR-46，簿子随学习备份走：typist 按学习目录登记、App 在打开引擎前 backUpAddresses）。

### PR-95 [P1] iOS、鸿蒙：基础词库随备份走，恢复后键盘照样用
- **前提**：B0，iOS 或鸿蒙；基础词库里并入了一个词库（WD-71）。
- **操作**：设置 → **备份与恢复** 做一份备份；删掉这个词库；恢复这份备份，不开基础词库页，打它的一个词；再撤销这次恢复。
- **预期**：备份里有这个词库（`data/pinyin/dictionaries/`）；恢复后它回到 `host/pinyin/dictionaries`（iOS 在 App Group 里，鸿蒙在数据组里，都是键盘读的地方），基础词库页列出它、已开启，应用随即重新整理 merged.ymd，键盘打得出它的词；撤销后它又没了。
- **iOS**：单测 BackupTests 的 testRestoredThenUndone（来回一趟，查词库回到 `Shared.dictionariesPath`、开着；撤销后没了）。
- **鸿蒙**：`RestoreTurn.test.ets` 的 compiles_the_dictionaries_a_backup_brought_once_they_are_in_place（恢复、撤销一放好文件就重新整理）和 the_start_goes_on_with_what_is_committed_sweeps_what_is_left_and_clears_a_stale_note（整理到一半 App 没了，下次打开 App 接着整理）；Rust `base_dictionaries_tests.rs` 的 what_ended_its_process_is_done_once_more_unasked_and_what_failed_not_at_all（接着整理又没了的不再自动试，打开基础词库页才试）、a_text_on_is_owed_till_it_is_converted（备份里没转换的 `.txt` 也算要整理）；设备上脚本照做。

### PR-104 [P1] 安卓上恢复 iOS、鸿蒙 0.7.2 的备份：码表的自动上屏关着，顶字也还关着
- **前提**：B0-设置（安卓），加五笔；备份用 `uat/fixtures/upgrade/v0.7.2-portable/ios-wubi.youmobackup`（照 iOS、鸿蒙 0.7.2 写的：设置里有 Wubi/AutoSelect=false，没有 0.7.3 才有的 TopOnNext；`make.py` 重做），`adb push` 到 `/sdcard/Download/`。
- **操作**：**备份与恢复** → **从备份恢复** 选这份备份，恢复；到 **输入法 → 五笔** 看 **打满码只有一个字时直接上屏** 和 **再按接不上的键时顶第一个上屏**；回测试页在「普通文本」框切到五笔，点 f t j b，再点 w。
- **预期**：两项都关着；打完 ftjb「都」留在候选里不上屏，点 w 也不把它顶上屏（和 0.7.2 一样，见 TBL-91 两项都关时）。
- **JVM**：`PortableRestoreTest.aTablesAutoSelectFromBeforeTopOnNextTopsAsItDid`；设备上照跑（手工，驱动还没有看五笔这两项的步骤）。

### PR-105 [P1] 鸿蒙：恢复、撤销做完了，不说「上次恢复还没做完」
- **前提**：B0，鸿蒙；一份带基础词库和学到的词的备份。
- **操作**：设置 → **备份与恢复** → **从备份恢复**，连着做二十次，中间撤销五次，每次看这一页和提示；再恢复一次，点了「恢复」马上结束 App，重新打开。
- **预期**：每次都是「已恢复」「已撤销」，这一页照常能备份、恢复、撤销，词库和学到的词跟着换。中途结束的，重新打开后是恢复前或恢复后的完整一份。（622 及以前偶尔说「上次恢复还没做完」：恢复其实做完了，什么都没丢，只是把正在后台删的临时文件当成了还没做完；离开这一页再进来就好。）
- **鸿蒙**：`harmony/tools/harness.sh` 的 RestoresHarness.aRestoreLetGoOfIsOver（删到一半的不算）、aRestoreAtAnyOfItsStagesIsNot（真没做完的每一步都算）。

### PR-113 [P1] 手机上删掉的导入词，恢复备份后不回来；手动加的会回来
- **前提**：B0；导入一份只有 `妮浩 ni'hao` 一行的 `.txt` 到用户词库，再手动加「拟好」（ni hao）。
- **操作**：在 **学习备份** 里另存一份；打 n i h a o，展开候选，长按「妮浩」点 **删除**、确认，「拟好」同样删；从这份备份恢复；再打 n i h a o，展开看候选。另做一遍：重新导入、另存一份，在 **导入的词** 里点 **撤掉这批**，再从备份恢复。再从 B0 做一遍：同样导入「妮浩」、手动加「拟好」，各选用两次；记下 **用户词库 → 自动学到的词** 里「妮浩」写的「打过 N 次」，看 **手动添加的词** 里「拟好」写着「最近用于 <今天>」（这一页不写次数）；另存一份；在候选里把两个都删除；重新导入那份 `.txt`，重新手动加「拟好」，再看 **手动添加的词**；从备份恢复，再看这两页。
- **预期**：删掉的「妮浩」不回来；「拟好」回来了。撤掉这批不是删词：恢复后这一批和「妮浩」都回来。最后一遍：重新加的「拟好」没有「最近用于」；恢复后两个词都在，「妮浩」又在 **自动学到的词** 里（不只在导入的词里），「打过 N 次」和另存之前一样，「拟好」又写着「最近用于 <今天>」。
- **JVM**：Rust `what_was_learned_of_a_word_deleted_here_is_not_back_with_a_backup_unless_the_user_has_it_again`（重新有了的是「deleted, then added by hand here」「deleted, then imported here」「one deleted, imported again and that batch taken back」三行；用过两次的词比次数，手动加的词比最近一次用的日子：重新加的没有，恢复后回来）；设备上手工跑。

### PR-118 [P1] 退回恢复前：恢复以前就有的词还在，备份带来的词走了以后还能再恢复回来
- **前提**：B0。**手动添加的词** 里加「拟好」（ni hao），**学习备份** 里另存一份，记作甲；清空（勾 **全部清空**）。打 n i h a o，先点「拟」再点「好」，做两遍，「拟好」成为你的词。
- **操作**：从甲恢复；看 **手动添加的词**；点 **退回恢复前**，确认；看 **手动添加的词** 和 **自动学到的词**；打 n i h a o。再从 B0 导入一份只有 `拟好 ni'hao` 的 `.txt` 到用户词库，代替打两遍，做同样的恢复和退回。
- **预期**：恢复后 **手动添加的词** 里有「拟好」。退回后它不在 **手动添加的词** 里，但还是自动学到的词（第二遍：还在 **导入的词** 里），「打过 N 次」和恢复前一样，n i h a o 的候选也和恢复前一样，固定、屏蔽都没变。
- **JVM**：Rust `a_word_the_user_had_before_a_restore_added_it_is_theirs_after_going_back`、`a_word_only_a_restore_brought_goes_with_it_and_comes_back_from_the_next`、`going_back_puts_the_lists_back_without_unblocking_or_unpinning`；设备上手工跑。

### PR-140 [P0] 鸿蒙：备份全部再在同一台恢复，短语、快速输入的条目和先后、关掉的表都和备份时一样
- **前提**：鸿蒙，B0；自定义短语 dz → 北京市海淀区；快速输入有 addr、gh 两条，用过一次 addr（它在前），关掉一张自带的表；**按键 → 长按延迟** 选「长」。
- **操作**：**备份全部**；删掉那条短语和一条快速输入，打开那张表，加一条短语 yx → test@example.com，长按延迟改成「短」；复制「公园」，在剪贴板面板里点 **粘贴**；从这份备份恢复，看两页和长按延迟，打 dz、打 yx，打开剪贴板。
- **预期**：确认框说是鸿蒙手机上做的；恢复后短语、两条快速输入、先后、关掉的表都回来，dz 第一个是「北京市海淀区」；长按延迟回到「长」，yx 没有了；剪贴板最近里还有「公园」。

### PR-141 [P0] 鸿蒙：不用我的输入习惯，像刚装好，只有屏蔽照常
- **前提**：鸿蒙，B0；短语 dz → 北京市海淀区；shi 的第五个候选固定首位，屏蔽「是」；在表情面板点过 😀。
- **操作**：看 shi、dz 的候选和表情面板；**⋯ → 不用我的输入习惯**；再看一遍；**设置 → 词库与短语** 里看 **用我的输入习惯**，打开它；再看一遍。
- **预期**：不用时提示「已不用我的输入习惯，在 ⋯ 里恢复」，shi 首选不是固定的那个、仍没有「是」，dz 没有短语，表情面板没有最近，**⋯** 里那一项变成「恢复我的输入习惯」，设置里的开关关着；打开后都和之前一样，一直没有「是」。

### PR-142 [P0] 鸿蒙：不联网
- **前提**：鸿蒙，装好要测的包。
- **操作**：`hdc shell bm dump -n io.github.sraw.youmo` 看包要的权限。
- **预期**：没有 `ohos.permission.INTERNET`；只有振动、读取剪贴板、录音。

### PR-148 [P1] [共用] 备份带着辅助码的两个开关；0.8.1 以前的备份恢复后是默认的
- **前提**：无（引擎级）。
- **操作**：关掉 **候选栏显示「形」**，打开 **辅助码直接接着打**，**备份全部**，两项改回来，恢复。在没动过这两项的手机上恢复一份 0.8.0 的备份（开着辅助码，没有这两项）。
- **预期**：第一次恢复后一关一开；0.8.0 的恢复后「形」开着、直接接着打关着。这份新备份恢复到 0.8.0 上，这两项不认识，跳过，别的照常。
- **JVM**：Rust `the_two_ways_into_the_aux_code_are_switched_apart`、`a_backup_carries_the_two_ways_into_the_aux_code`。

### PR-149 [P1] 鸿蒙：恢复备份后马上打字，按下的键都在
- **前提**：鸿蒙，B0；**学习备份** 里存过一份。
- **操作**：在 App 里从备份恢复，马上点一个输入框，键盘一出来就打 dz；在空的框、有字的框、一点进去就全选着字的框（浏览器的地址栏）里各做一遍。再打到一半时让 App 去恢复（分屏）。**编码行** 选「输入框里」，全选着字的框再做一遍。
- **预期**：编码行是 d z，两个字母都在，先后不变；打到一半的编码还在。打完以后点框里别的地方，编码照旧清掉。「输入框里」时，全选着字的框里编码在键盘上方，选中的字到上屏才换掉。
- **自动**：harness `TypingHarness/keysTypedBeforeTheFieldTellsItsCursorAreKept`、`TypingHarness/keysTypedAsTheEngineIsLetGoAreKeptInOrder`、`TypingHarness/theFirstKeyBeforeAFieldTellsItsSelectionIsKeptWithTheCodeInTheField`；youmo-engine-ohos `editing::tests` 的 `what_a_new_field_has_selected_told_after_a_code_was_begun_is_no_move`、`what_an_app_selects_as_its_field_is_focused_is_no_move`，`field_code::tests::a_code_begun_before_the_field_tells_what_it_has_selected_is_on_the_strip`。

### PR-150 [P0] 收藏的分类随备份走，恢复时合并，三个平台互相恢复
- **前提**：备份的手机：分类「工作」「空的」，「工作」里有 `甲`、`乙` 和一条标了敏感的；收藏里还有未分类的 `丙`。另一台：分类「家」「工作」，「家」里有 `甲`，未分类的有 `乙`。
- **操作**：**备份全部**，在另一台上恢复；安卓、鸿蒙、iPhone 两两各做一遍；在同一台上恢复同一份第二次；把这份备份拿到 0.8.0 上恢复。
- **预期**：恢复后的分类依次是「家」「工作」「空的」；`甲` 仍在「家」，`乙` 进了「工作」，`丙` 未分类；敏感的那条不在。第二次恢复什么都不多。0.8.0 上收藏一条不少，只是没有分类。一条收藏都没有、只有分类时，分类也带得过去。
- **JVM**：`BackupFavoritesTest.theFoldersGoInTheBackupAndJoinThoseThere`、`BackupFavoritesTest.foldersWithNothingInThemGoTooAndABadNameCostsNoFavourite`；Rust `a_restores_folders_join_the_phones`、`favorites_go_with_their_folders_which_080_passes_over`。
- **鸿蒙**：harness `RestoresHarness/aBackupsFoldersJoinThePhones`。
- **iOS**：BackupTests.testARestoresFoldersJoinThePhones。

### PR-151 [P1] 旧备份、0.7.1 的 zip 恢复后，手机上的分类还在
- **前提**：手机上有分类「工作」，里面两条收藏；0.8.0 的 `.youmobackup` 和 0.7.1 的 `.zip` 各一份，都带收藏。
- **操作**：恢复 0.8.0 的；再恢复 0.7.1 的（安卓）；用 0.8.0 装过、有收藏的手机直接升级上来。
- **预期**：手机上的分类和里面的都在，备份里的收藏是未分类；升级后收藏一条不少，没有分类，能新建。
- **JVM**：`BackupFavoritesTest.a071sZipLeavesThePhonesFoldersAsTheyWere`；Rust `a_restores_folders_join_the_phones`、`put_back_to_080_and_up_again_no_clip_is_lost`。
- **鸿蒙**：harness `RestoresHarness/aBackupsFoldersJoinThePhones`。
- **iOS**：BackupTests.testARestoresFoldersJoinThePhones（没有分类的备份）。

### PR-152 [P0] 接连恢复两次，中间不打开键盘，收藏都在，再撤销
- **前提**：两份备份甲、乙，各有一条不同的剪贴板收藏和自定义短语；一台刚装好的手机，一台用过的、自己也有一条收藏。
- **操作**：在 **备份与恢复** 里恢复甲，不打开键盘，马上恢复乙，再恢复一次乙；打开键盘看剪贴板的 **收藏**；回来点 **撤销上次恢复**，再看收藏和短语。另做一遍：恢复甲以后马上把 App 划掉，重开再恢复乙；键盘开着（分屏）时恢复。
- **预期**：每次都写「已恢复」，不说剪贴板读不出，不叫人清空。收藏里甲、乙的和手机上原有的各一条，不重复。撤销只退最后一次：短语等回到最后一次恢复前的样子，并进来的收藏都留着，恢复后打没打开过剪贴板都一样；再没有可以撤销的。剪贴板或快速输入正被别处占着时，写「剪贴板或快速输入正忙，没等到：什么都没有动。过一会儿再试」；存储空间满了时写「存储空间不够，剪贴板存不下：什么都没有动。腾出一些空间再试」，备份也这样说；没放进去的收藏还在，再试就好。空间满着打开键盘的剪贴板，原来的条目照常显示，提示「上次恢复的收藏还没放进来：存储空间不够，剪贴板存不下：腾出一些空间再试」。只有剪贴板的内容坏了、或是更新的版本写的，才说可以全部清空；系统一时不给读的说「剪贴板现在用不了，过一会儿再试」。剪贴板读不出时也能撤销，没放进来的收藏等它读得出再进来，之后的恢复、撤销都不带走。恢复带来的那份收藏自己读不出时，剪贴板照常显示，说一次「上次恢复的收藏读不出，没有放进来，可以把那份备份再恢复一次」。
- **Rust**：ffi-ohos `the_restored_favourites_go_to_the_clipboard_whatever_becomes_of_the_restore`；youmo-kept `a_full_disk_keeps_a_restores_favourites_waiting_and_the_clips_shown`、`a_restores_favourites_that_do_not_read_are_told_once_and_the_clips_stay_shown`、`an_undos_favourites_wait_for_the_clips_to_read_and_no_later_restore_takes_them`。
- **鸿蒙**：harness `RestoresHarness/restoresInARowWithNoKeyboardBetween`、`PanelsHarness/aClipboardBusyOrUnwrittenIsNotToBeCleared`；设备脚本 PR-152。
- **iOS**：BackupTests.testRestoresInARowWithNoKeyboardBetween、testAClipboardOnlyBusyIsNotToBeCleared、testOnlyAClipboardThatDoesNotReadIsToBeCleared、testAnUndoKeepsTheFavouritesOfAClipboardThatDoesNotRead、LowStorageTests.testAClipboardWithNoRoomIsNotToBeCleared；harness `PanelsHarnessTests.testAClipboardBusyIsNotToBeCleared`。

### PR-153 [P1] 恢复备份时输入法列表是合并：手机上在用的一个也不少，新手机照备份的
- **前提**：备份的手机输入法列表是五笔、英文；另一台是拼音、双拼、英文；再一台刚装好，没改过列表（拼音、英文）。
- **操作**：在另一台上 **从备份恢复**，看确认框，恢复；看 **输入法** 列表；**撤销上次恢复**，再看；再恢复同一份两次。在刚装好的那台上也恢复两次。安卓、鸿蒙、iPhone 做的备份各来一遍，安卓上再恢复一份 `.zip`。
- **预期**：确认框写着输入法列表与手机上现有的合并；恢复后依次是五笔、英文、拼音、双拼；撤销后是拼音、双拼、英文；恢复两次和一次一样。刚装好的那台只有五笔、英文，两次也一样；备份里只剩英文时（比如 0.4 的九键拼音、英文，九键拼音已经没有了），拼音还在，排在英文后面。备份里有、这个平台没有的输入法不加。安卓的备份里没有输入法列表或读不出时，手机上的不变；0.6.0 的备份里排第一的手写变成拼音。
- **JVM**：`PortableRestoreTest.theInputMethodsInUseStay`、`PortableRestoreTest.androidsOwnListIsMergedToo`、`PortableRestoreTest.aProfileThatSaysNoneLeavesThePhones`、`PortableRestoreTest.aListOnTheExternalStorageIsMergedThere`、`PortableRestoreTest.aBackupLeftWithEnglishAloneKeepsThePinyinInstalled`、`PortableRestoreTest.aRestoreBrokenOffHalfWayMergesTheListOnceItGoesOn`、`UserDataManagerTest.aZipsInputMethodsJoinThePhones`；Rust `input_methods_are_the_backups_then_the_phones_others`、`a_list_as_installed_gives_way_to_the_backups`。
- **鸿蒙**：harness `RestoresHarness/theInputMethodsInUseStay`。
- **iOS**：BackupTests.testTheInputMethodsInUseStay、testRestoredThenUndone（刚装好的）。

### PR-154 [P0] iOS：真机上恢复、撤销、放弃都做得完，做完后不再说「上次恢复还没做完」
- **前提**：iPhone 真机（模拟器上系统的回话不一样，这个问题出不来），开着 **允许完全访问**，键盘打过字；**联想** 关。
- **操作**：(1) **备份全部**；打开 **联想**；从这份备份恢复；完全退出 App 再打开，看备份页；**撤销上次恢复**。(2) 让恢复连着三次启动都做不完（调试版带 `-testSettingsFail 1` 启动三次），点 **放弃这次恢复，退回恢复前**；再恢复一次。(3) 装着 0.7.3、停在「上次恢复还没做完」时，覆盖安装这一版，打开 App，什么都不点。
- **预期**：(1) 提示「已恢复」，**联想** 关；重开后备份页是 **从备份恢复**，**备份全部**、**撤销上次恢复** 能点；撤销提示「已撤销」，**联想** 开。(2) 第三次启动后才出现「放弃」；提示「已退回恢复前。」，**联想** 开；再恢复提示「已恢复」。(3) 打开后自己做完，备份页不再说没做完。设置真没写进去时仍说「上次恢复还没做完」，不当成做完。
- **iOS**：真机上跑 testBackup、testRestoreGivenUp、testDeviceRestore（后一条先看刚打开时有没有没做完的；`RESTORE_FILE` 是放在 App 的 tmp 里的备份）；单测 BackupTests 的 testDoneWhereThePhoneSaysTheSettingsWereNotWritten、testASettingNotKeptIsNotDone、testGivenUpOnAPhone、testWithNoRoomTheSettingsFileIsWaitedFor、testSpaceFreedAndTheFileStillOld 用的设置和真机一样总回「没写成」。
