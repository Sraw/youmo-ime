# 21 引导页和版本介绍

区域代号 `GD`。新装第一次打开应用走完整引导（欢迎、启用、选为默认、导入文字包、选中文输入法、几页功能介绍）；
升级上来的第一次打开看这一版的新功能介绍。规则见 docs/getting-started.md「第一次打开」、specs/app.md「The guide and the version intros」。

脚本里「当成新装」的做法：重置后用 App 自己的身份把设置里的 `guide_pending` 写成 true、`intro_seen` 写成这一版最新的介绍
（和新装时判定写下的一样，资源包留着）；「当成升级」：重置后删掉这几项（留着资源包、清掉设置的 App 就是升级上来的样子）。

鸿蒙和 iPhone：页和规则一样，没有导入文字包那一页，iPhone 也没有选为默认那一页和讲语音的介绍；升级上来的弹 0.8.0 的介绍（安卓各版
按看过的算）。鸿蒙由 `GuideHarness` 查，iPhone 由 `GuideTests` 和 `GuideUITests` 查；不适用的用例见 platforms.tsv。

### GD-01 [P0] 新装：六类页依次出现，上一步和返回键，完成后进首页
- **前提**：B0-设置，然后当成新装（见上），系统里幽默输入法已启用并设为当前键盘。
- **操作**：打开应用；在每一页看底部的按钮，点 **开始**、**下一步** 一页页往后，到输入法页后再按一次系统返回键、点一次 **上一步**，再往后点到最后一页，点 **完成**。
- **预期**：依次是 欢迎（底部 **跳过引导**、**开始**，没有上一步）、启用（标题「启用输入法」，✓ 已启用，下面一行「以前用过？从备份恢复」）、选为默认（标题「选为默认输入法」，✓ 已选好，下面一行「打开系统的输入法设置」）、导入文字包（✓ 已导入文字包 vN 只出现一次，没有「不导入的话键盘不能打字」）、选中文输入法、三页功能介绍（笔画筛选、拆字、上滑和下滑，底部 **跳过介绍**；默认的全键盘全拼，拆字那页写「先按 u」，别的键盘的写法见 GD-03）；每一页都左对齐，标题是同一行：左边小图标、右边标题（欢迎、启用、选为默认、导入文字包、选中文输入法从顶上排起，功能介绍在图下面）；返回键和 **上一步** 都回到上一页；最后一页的按钮是 **完成**，点了进设置首页；再从桌面打开应用直接是设置首页。
- **JVM**：`SetupActivityTest.theGuidesPagesInOrder`（页序、欢迎页的按钮）、`SetupActivityTest.backIsThePreviousPageAndOnTheFirstItLeaves`（返回键 = 上一步，第一页按返回离开、本进程不再弹、引导还算没走完）、`SetupActivityTest.theGuidesEndSeesTheIntroAndGoesHome`（完成写下走完、看过本版介绍，进设置首页）、`SetupPagesTest.theSystemStepsReadAsTheOtherPages`（两个系统步骤的标题、小图标、**去启用**）；设备上留作冒烟。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-02 [P0] 输入法页：按勾的先后排，双拼方案
- **前提**：同 GD-01，打开应用后一路 **下一步** 到选中文输入法页。
- **操作**：勾 **双拼**，在展开的 **方案** 里选「首道」；在拼音下的 **键盘** 里点「九键」；取消 **拼音**；勾 **五笔**；点 **下一步**；点 **跳过介绍**；打开 **输入法** 页，再打开 **输入法 → 双拼** 看 **方案**。
- **预期**：点了的「首道」「九键」亮着（选中）；勾上的行右边依次标 ①②，取消拼音后双拼是 ①、五笔是 ②；输入法列表是 双拼、五笔、英文；双拼的方案是首道；拼音没勾，选的九键不写下（拼音的键盘不变，JVM 上查）。
- **JVM**：`SetupActivityTest.theInputMethodPageWritesWhatIsTickedInTheirOrder`（勾、取消、选方案后点下一步：引擎收到的列表是双拼、五笔、英文，双拼方案是首道，拼音没勾不写键盘）、ime-core `ImPicksTest.numberedInTheOrderTickedAndMovedUpWhenOneIsTakenOff`、`ImPicksTest.thoseThisPageDoesNotListStayInTheirOrderAfter`；设备上留作冒烟（真引擎写进配置）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-03 [P1] 输入法页：拼音选九键；再进这一页不改就不写
- **前提**：同 GD-02。
- **操作**：在拼音下的 **键盘** 里选「九键」，点 **下一步**，往后翻到拆字那页；点 **上一步** 回到输入法页，什么都不改，点 **下一步**。
- **预期**：拼音的键盘是九键；拆字那页按九键说打法：「长按带 U 的键选 U，再打每部分的拼音」（全键盘全拼是「先按 u」，双拼和乱序17 是「全键盘按 ⇧U，其他键盘长按带 U 的键选 U」）；第二次 **下一步** 什么都不写：输入法列表、键盘、方案都和第一次之后一样。
- **JVM**：`SetupActivityTest.pinyinsKeyboardIsWrittenAndThePageAgainUnchangedWritesNothing`（选九键写进键盘设置，列表和方案没变就不调引擎；重新打开、不改点下一步，`setEnabledIme`、`setImOptions` 都没调，键盘还是九键）、ime-core `ImPicksTest.takenAsTheyAreNothingIsWritten`、`ImPicksTest.onlyTheSchemeOrOnlyTheKeyboardWhenOnlyItChanged`、app `IntroPagesTest.eachUserSeesTheChaiziPageOfTheirKeyboard`；设备上不跑。

### GD-04 [P1] 输入法页一个都不勾：什么都不变
- **前提**：同 GD-02。
- **操作**：取消 **拼音**（一个都不勾），点 **下一步**。
- **预期**：页上写「没有选：保持现在的输入法」；点下一步照样往后走，输入法列表还是拼音、英文。
- **JVM**：`SetupActivityTest.noneTickedWritesNothingAndSaysSo`、ime-core `ImPicksTest.noneTickedChangesNothing`；设备上不跑。

### GD-05 [P0] 新装后没开应用就先用了键盘：仍出完整引导，输入法页是当前的样子
- **前提**：B0，然后当成新装（见上）。
- **操作**：在 **输入法 → 拼音** 里把 **键盘** 选成「九键」（脚本直接写设置，相当于先在系统设置里启用、打过字、改过键盘）；从桌面打开应用，一路 **下一步** 到选中文输入法页。
- **预期**：出的是完整引导（欢迎页），不是版本介绍；输入法页上勾着拼音（①），拼音的键盘选着「九键」。
- **JVM**：`GuideClassifyTest.judgedOnceWhatAppearsLaterChangesNothing`（键盘先用了、引擎的文件后来才有：判定只在装好后第一次启动时做，结果不变）、`GuideClassifyTest.aNewInstallTakesTheGuideAndHasSeenThisVersion`；设备上照跑（真进程的先后）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-06 [P0] 引导中途离开：从原来那页接着走；杀进程后勾选还在
- **前提**：同 GD-01。
- **操作**：打开应用，点到导入文字包页，按 Home 键；从桌面再打开应用。点到选中文输入法页，勾 **双拼**；按 Home 键，过一秒，等这一页停下、存好（没停下就杀，系统把这一页丢掉，回来是设置首页；系统自己不会这时杀），`adb shell kill -9 $(adb shell pidof <包名>)`（`am kill` 杀不掉：当前输入法的服务绑着进程）；从最近任务点回应用（从桌面图标打开是新的一次打开，不算）。
- **预期**：第二次打开停在导入文字包页；杀进程回来后还在选中文输入法页，双拼勾着（②），拼音还是 ①。
- **JVM**：`SetupActivityTest.aRotationAndAProcessDeathKeepThePageAndTheTicks`（转屏和只剩保存状态时，页和勾选都在）；设备上照跑（真的 Home 键、杀进程）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-07 [P1] 引导中途停用了输入法：先回到启用页
- **前提**：同 GD-01。
- **操作**：打开应用，点到选中文输入法页，按 Home 键；在系统设置里停用幽默输入法（脚本 `ime disable`）；从桌面打开应用；在启用页重新启用，回到引导，一路 **下一步** 到选中文输入法页，不改就点 **下一步**。
- **预期**：打开时停在启用页（没有 ✓，按钮是 **去启用**），重新启用后显示 ✓ 已启用；输入法页不改就点下一步，列表还是拼音、英文。
- **JVM**：`SetupActivityTest.theListChangedMeanwhileTakesThePicksPlace`（回到这一页时重新读当前的列表，用户没动过的勾选跟着变）；设备上照跑（真的停用）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-08 [P1] 在引导的启用页从备份恢复：输入法页是恢复后的样子
- **前提**：同 GD-01；手机里有一份学习备份（**用户词库 → 学习备份 → 另存一份**，`.fxlb`）。学习备份只带学到的词和用户词库，不带输入法列表和设置（改列表的是整份备份，在设置里恢复，见 GD-14）。
- **操作**：在引导的启用页点「以前用过？从备份恢复」，选这份备份并确认；恢复完回到引导，一路 **下一步** 到选中文输入法页。
- **预期**：恢复完仍在引导里（启用页）；输入法页的勾选和引擎此时的列表一样（学习备份没改它，新装是拼音 ①）。恢复改了列表、拼音键盘或双拼方案的（鸿蒙和 iPhone 在引导里恢复 **备份全部** 的文件），这一页就是恢复后的列表：备份里的在前，恢复前手机上存着的其他输入法接在后面（刚装好、没改过的列表照备份里的）；只勾了、还没点 **下一步** 的不留，再点 **下一步** 也不会写回去；没改的，之前勾的还在。
- **JVM**：`SetupActivityTest.theListChangedMeanwhileTakesThePicksPlace`（回到这一页时重新读引擎的列表）；要一份真的备份文件，手工跑。

### GD-09 [P1] 文字包页：导入中翻走再翻回来能看到结果；导入过的显示 ✓
- **前提**：同 GD-01；文字包 `.youmopack` 放在手机的「下载」里（脚本推过去）。
- **操作**：打开应用，点到导入文字包页，看上面的状态；点 **GitHub 下载**、**123 云盘下载**（Google Play 版没有），看打开的是不是浏览器里的 GitHub 发布页、123 云盘分享页，返回；点 **选择文件**，选这个文字包；导入还在进行时点 **下一步** 翻到输入法页，再点 **上一步** 翻回来，等导入结束。
- **预期**：一进来就是「✓ 已导入文字包 vN」（重置留着资源包），没有「不导入的话键盘不能打字」；导入结束后这一页上写着导入结果（同一个包再导一次是「已经导入过，没有变化」），和 **资源包** 页的说法一样；新导入或换上更新的一版时只有状态行「✓ 已导入文字包 vN」，不再另写一行「文字包：已导入 vN」；翻页没有打断导入。
- **JVM**：`SetupPagesTest.theTextPackImportedIsSaidOnce`、`withoutTheTextPackTheNoteSaysWhy`、`SetupActivityTest.importResultsLeftBeforeThePackPageStay`（引导在文字包页以外离开时，资源包页导入的结果留给资源包页；只在 JVM 上断言：要同一进程里有没看过的结果、再从文字包页以外打开引导，设备上做不出这个前提）；导入本身设备上跑。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-10 [P0] 从键盘的「需要导入文字包」进来：停在引导的文字包页，返回后不再弹
- **前提**：当成新装、还没导入文字包（引导没走完），本进程里在引导第一页按返回离开过。
- **操作**：在测试页点「普通文本」框，点键盘上的「需要导入文字包」；在引导里按返回键一直退到离开引导；切到别的应用再切回来。
- **预期**：打开的是引导，停在导入文字包页；离开引导后回到 **资源包** 页；切回来后引导不再出来。
- **JVM**：`MainActivityGuideTest.thePackGateLeftByBackDoesNotComeBack`（键盘的文字包入口打开引导的文字包页，即使本进程跳过过；按返回退出后，设置页再回到前台不再打开引导）；设备上不跑（要清掉文字包，键盘上那一行由 PackGateView 的用例管）。

### GD-11 [P1] 从键盘上打开设置的某一页：只开那一页，什么都不弹
- **前提**：当成新装（引导等着），或当成升级（介绍等着）。
- **操作**：在键盘的 ⋯ 里打开 **输入法**（或快速输入）；返回；从桌面打开应用。回到前提的状态，强行停止应用，用别的应用交来一个现在导不了的文件打开它：`adb shell am start -W -a android.intent.action.VIEW -d http://example.com/words.txt -n <包名>/org.fcitx.fcitx5.android.ui.main.MainActivity`。
- **预期**：从键盘打开时只出那一页，引导、介绍都不弹；之后从桌面打开时才弹。导不了的文件不问「导入词库」，和从桌面打开一样弹引导（或介绍）。
- **JVM**：`MainActivityGuideTest.aKeyboardsPageOpensNothingAndTheLauncherAfterDoes`（从键盘的路由打开：不启动引导；之后按桌面打开处理，启动引导）、`MainActivityGuideTest.aFileNotOpenedIsTheLaunchersOpening`（导不了的文件按桌面打开处理，启动引导；能导的只问导入）；设备上不跑。

### GD-12 [P0] 从 0.6.3 升级：出 0.8.0 和 0.7.0 的介绍，不出引导，输入法列表不变
- **前提**：装 0.6.3 正式包，导入文字包，在 **输入法** 里加了五笔、删掉拼音（只用五笔）；覆盖装要测的版本。设备脚本模拟这个前提：当成新装，在引导的输入法页只勾五笔，再把设置写成升级后的样子（没看过介绍、没有引导）；真的覆盖装发版时手工跑。
- **操作**：从桌面打开应用，一页页看完介绍；再看 **输入法** 页。
- **预期**：出的是版本介绍（「展开候选分左右」「长句联想」「增强语音包和语音写法」三页，新的版本在前；没有拆字那页：只用五笔的人用不到。用双拼的看到「双拼也能拆字」，用九键、14 键、18 键全拼的看到「九键、14 键、18 键也能拆字」，两样都用的只看双拼那页），不是完整引导；两版一起出，每页上方写着是哪一版（「0.8.0 新功能」「0.7.0 新功能」；只有一版时不写）；看完进设置首页，输入法列表还是五笔、英文。
- **JVM**：`GuideClassifyTest.anyOfThreeSignsIsAnUpgrade`（0.6 的设置判成升级，不出引导）；设备上按模拟的前提照跑，真的从 0.6.3 正式包覆盖装发版时手工跑。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-13 [P0] 介绍页勾「以后不再显示」：之后不弹；关于里还能打开
- **前提**：B0-设置，然后当成升级（见上），系统里幽默输入法已启用并设为当前键盘。
- **操作**：从桌面打开应用；在第一页介绍（0.8.0 的）上勾 **以后不再显示**，按 Home 键；再从桌面打开应用；打开右上角 **⋮ → 关于 → 版本介绍**，点 **0.7.0**，一页页点 **下一步** 看完，最后点 **完成**。
- **预期**：第一次打开出版本介绍（0.8.0、0.7.0 的；底部 **跳过介绍**，上面有 **以后不再显示**；刚开机、引擎还在冷启动时停在首页等它读完再出，可能要几十秒，`adb logcat -s` 里的 `guide:` 行说明走了哪条路）；勾了以后再打开直接是设置首页；关于 → 版本介绍里 0.7.0 一行下面写着「长句联想、增强语音包和语音写法、双拼也能拆字、九键、14 键、18 键也能拆字」，点开一页页往后翻正是这四页（双拼和九键、14 键、18 键的拆字页都在；没有 **以后不再显示**），最后一页点 **完成** 回到版本介绍。
- **JVM**：`MainActivityGuideTest.anEngineAnsweringLateOpensTheIntrosOverTheHomePageOnly`（引擎 11 秒后才答也照出；其间转屏照出，打开了别的页或选文件就不出、不算看过）、`SetupActivityTest.anIntroAfterTheStepsIsSeenOnItsFirstPageAndNeverAtOnce`（第一页介绍出来就算看过，勾不再显示立刻写下）、`SetupActivityTest.aVersionFromAboutShowsEveryPageAndMarksNothing`（关于里打开：每一页，不显示勾选，不改看过）、`SetupActivityTest.aVersionFromAboutHasEachKeyboardsPage`（0.7.0 的四页，两张拆字页都在）、`SetupActivityTest.anIntrosRowNamesEachPageItOpens`（版本介绍里那一行写着这四页的标题）；设备上照跑（真的 Home 键、重新打开）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-14 [P1] 恢复整份备份：0.6.x 的出介绍，看过介绍的不弹
- **前提**：B0-设置；一份 0.6.x 导出的整份备份，一份这一版看过介绍后导出的整份备份。
- **操作**：**备份与恢复 → 从备份恢复**，选 0.6.x 的那份，等应用重启后看；再恢复这一版的那份，重启后看。
- **预期**：恢复 0.6.x 的以后出 0.8.0 和 0.7.0 的介绍；恢复这一版看过介绍的以后不弹。
- **JVM**：`GuideClassifyTest.anyOfThreeSignsIsAnUpgrade`、`GuideClassifyTest.anUpgradeStaysOneWhenItsIntrosAreSeen`（四个键跟着整份备份走，看过的不再判）；要两版的真备份，发版时手工跑。

### GD-15 [P1] 清除应用数据后打开：出完整引导
- **前提**：B0-设置。
- **操作**：`adb shell pm clear <包名>`；从桌面打开应用。
- **预期**：出完整引导（欢迎页）。脚本跑完把资源包重新导入。
- **JVM**：`GuideClassifyTest.clearedDataIsANewInstall`；设备上照跑（真的 pm clear）。

### GD-16 [P1] 新装后重启、在锁屏下用过键盘，解锁后打开：出完整引导
- **前提**：新装要测的那一版，在系统设置里启用并设为当前键盘，设了锁屏密码。
- **操作**：重启手机；不解锁，在锁屏的紧急呼叫或通知回复里调出键盘打几个字；解锁，打开应用。
- **预期**：出完整引导。
- **JVM**：`GuideClassifyTest.directBootWritesNothingAndTheUnlockedStartJudges`（锁屏下的启动什么都不读不写，解锁后的启动按那时的样子判）；真机手工跑。

### GD-17 [P2] 横屏、深色：图在左、字在右，转屏页不变，深色用深色的图
- **前提**：同 GD-01。
- **操作**：打开应用，点到第一页功能介绍，截图；转成横屏，截图；`cmd uimode night yes`，截图；转回竖屏、`cmd uimode night no`。
- **预期**：竖屏图在上、字在下；横屏图在左、字在右，图不超过窗口的 45%；转屏后还是同一页；深色下页面和图都是深色的。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-18 [P1] 读屏：翻页读「第几页，共几页，标题」，图读说明，输入法行读「已选，第 N 个」
- **前提**：同 GD-01，打开 TalkBack。
- **操作**：一页页翻；在功能介绍页摸图；在输入法页摸勾着的行。
- **预期**：翻页时读出「第 2 页，共 8 页，启用输入法」这样的话；图读出它的说明；勾着的输入法行读「已选，第 1 个」；页码点不单独拿焦点，按钮都能摸到。
- **JVM**：`SetupActivityTest.theReaderHearsThePageItsCountAndEachTicksPlace`（翻页后的窗格标题、输入法行的状态说明、图的说明）；读出来的声音手工听（20-accessibility.md 开头的说明：探索触摸在模拟器上自动摸不了）。模拟器的界面树（Dumper）读不到 View 的状态说明（连 MaterialCheckBox 自带的也读不到），所以状态说明设没设上只有 JVM 断言。

### GD-19 [P1] Android 10 上走一遍引导和输入法页
- **前提**：youmo29 模拟器（Android 10，API 29），手工做到：`uat/tools/uat.py packs --port <youmo29 的端口> --no-voice`，按 uat/README.md「重置」的命令重置，再把 `guide_pending` 写成 true、`intro_seen` 写成这一版最新的介绍（当成新装）。
- **操作**：照 GD-01、GD-02 的操作做。
- **预期**：和 GD-01、GD-02 一样。
- **JVM**：`SetupActivityTest` 整个类在 SDK 29 也跑（`:app:testDebugUnitTestAt29`）；测试页在 youmo29 上打不开（PY-121a），运行器做不了基线，手工跑。

### GD-20 [P1] 选为默认页：打开系统的输入法设置
- **前提**：同 GD-01。
- **操作**：打开应用，点到选为默认页，点 **打开系统的输入法设置**；按返回。
- **预期**：页上按钮下面有一行「打开系统的输入法设置」（启用页没有这一行），点了打开系统的输入法设置页（「屏幕键盘」/「管理键盘」一类，能设默认键盘、开关各个输入法）；返回回到引导的选为默认页。系统的选择框弹不出来或里面没有幽默时，从这里设。
- **JVM**：`SetupPagesTest.theSelectPageOpensTheSystemsKeyboardSettings`（只有选为默认页有这一行，点了发出 `Settings.ACTION_INPUT_METHOD_SETTINGS`）；设备上照跑（不同系统的设置页不一样）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：引导和版本介绍看没看过直接写进 App 的设置文件（`run-as`，正式包不让）。

### GD-21 [P1] 输入法页滑过去也写下
- **前提**：同 GD-02。
- **操作**：勾 **双拼**，不点按钮，手指左滑到下一页；打开 **输入法** 页看。再来一次，点 **跳过**。
- **预期**：滑过去的写下了双拼；写不进时自动回到这一页说明原因；跳过的不写。
- **JVM**：`SetupActivityTest.theInputMethodPageSwipedPastIsWrittenToo`、`oneSwipedPastAndNotWrittenComesBackAndSaysWhy`、`oneSkippedIsNotWritten`；设备上不跑。

### GD-22 [P1] 没导入文字包就走完：最后一页和首页说明
- **前提**：同 GD-01，没有文字包。
- **操作**：一路 **下一步** 到最后一页。
- **预期**：下面写着「还没有导入文字包，导入后才能打中文」；文字包损坏或版本不合的，写的是那个原因。首页的 **资源包** 一行也写着，导入后变回原来的说明。
- **JVM**：`SetupPagesTest.theLastPageSaysNoTextPackIsIn`、`theLastPageSaysWhatIsWrongWithTheTextPack`、`MainFragmentVoiceRowTest.thePacksRowSaysTheTextPackIsNotIn`；设备上不跑。

### GD-23 [P1] 引导里选「备份全部」的文件
- **前提**：同 GD-01，手机上有一份 `.youmobackup`。
- **操作**：在启用页点「以前用过？从备份恢复」，选它。
- **预期**：打开 **备份与恢复** 的确认框，写着会换什么；确定后全部恢复。
- **JVM**：`LearningRestoreTest.aWholeBackupGoesToTheBackupPage`；设备上不跑。

### GD-24 [P1] 鸿蒙：引导的页、系统设置、横屏和深色
- **前提**：B0，然后当成新装（写 `guide_pending`）。
- **操作**：打开应用，一页页点 **下一步**；在选为默认页点 **打开系统的输入法设置** 再返回；到第一页功能介绍，开深色、转横屏、转回；按返回键，再往后翻到拆字，点 **跳过介绍**；重新打开应用。
- **预期**：依次是欢迎、启用（✓ 已启用，下面有「以前用过？从备份恢复」）、选为默认、选中文输入法、功能介绍，没有导入文字包；从系统设置返回还在选为默认页；横屏图在左、字在右，还是同一页，深色下页面和图都是深色的；返回键回到上一页；跳过介绍后是首页，再打开不再出引导。

### GD-25 [P1] 鸿蒙：引导开着时键盘把首页提上来：引导只有一个，关得掉
- **前提**：同 GD-24；没导入语音包，或没允许麦克风。
- **操作**：翻到选中文输入法页；到别的应用里点键盘上的麦克风，点提示里的 **去导入**（或 **去允许**）；回桌面，从图标再打开应用；按返回键；点 **下一步**，再点 **跳过介绍**；再从桌面打开。
- **预期**：点提示后是首页，再打开还是首页，没有第二个引导；返回后是选中文输入法页；跳过介绍后到首页，再打开不再出引导。
