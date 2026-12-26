# 提示条、动画、始终显示悬浮条、候选字号

规则见 [specs/app.md](../specs/app.md) 的提示一节；用户文档 [键盘](../docs/keyboard.md) 的提示和悬浮键盘两节、[设置](../docs/settings.md) 的外观一节。

## 提示条

### MN-01 [P0] 提示从键盘上沿出来，点一下收起，没人管一秒后自己走
- **前提**：B0，在「长文本」框。
- **操作**：工具栏 → 文本编辑 → 全选 → 复制；看提示；点一下提示；再复制一次，不碰它，等 3 秒。
- **预期**：「已复制」出现在键盘上方、紧贴键盘上沿，不盖候选栏（截图看：从键盘里滑出、淡入）；点一下立刻收起；不碰它的那次 1 秒多就没了。
- **JVM**：`BarUatTest.noticeAboveKeysTapAndTimeout`（提示出来、点一下收起、不碰 1 秒多自己走，虚拟时钟）；设备上不跑。位置由 ime-core 的 `UndoChipPlacement` 测；滑入、淡入的动画发版时人工看一眼。
- **iOS**：提示在键盘里候选栏的位置，不盖任何按键；点一下收起，不点到时候自己走：BarUatHarnessTests.testTheNotice；真的手指点：testANoticeTapped。

### MN-02 [P1] 「不用我的输入习惯」关和开都提示，新提示替换旧提示
- **前提**：B0。
- **操作**：工具栏 → ⋯ → **不用我的输入习惯**；提示还在时马上再点一次（恢复）。
- **预期**：第一次提示「已不用我的输入习惯，在 ⋯ 里恢复」；第二次换成「已恢复用我的输入习惯」，屏幕上同时只有一条提示。
- **JVM**：`MotionNoticeUatTest.habitsOffAndOnEachSaidTheNewInTheOldsPlace`（关、开各说一次，新提示在旧提示的位置）；设备上不跑。

### MN-03 [P1] 悬浮键盘的提示在键盘朝屏幕中间的一侧：贴顶在下方，横屏贴左在右侧
- **前提**：B0，状态面板里打开 **悬浮键盘**，拖着横条把键盘拖到屏幕最上面。
- **操作**：工具栏 → 文本编辑 → 全选 → 复制。再转横屏，状态面板里再打开 **悬浮键盘**（横屏的样式另记），拖着横条把键盘拖到屏幕最左边，再复制一次。
- **预期**：「已复制」在悬浮键盘的**下面**（朝屏幕中间），不在屏幕外，也不盖键盘。横屏贴左时提示在键盘**右侧**，整条在屏幕里，不压键。
- **JVM**：`MotionNoticeUatTest.floatingAtTheLeftTheNoticeGoesRight`（悬浮键盘靠左时提示往右，靠上时在下面（另见 floatingAtTheTopTheNoticeGoesBelow））；设备上不跑。

### MN-04 [P1] 剪贴板删条目用同一个提示条撤销，配色跟着主题
- **前提**：B0，复制过「公园」。
- **操作**：工具栏 → 剪贴板，长按「公园」→ 删除；看提示；点 **撤销**；回到输入框复制一句，看「已复制」，和刚才带撤销的提示对比高度。再在系统深色模式下做一遍。回到浅色，再复制「散步」，在剪贴板里把「散步」向右滑掉，提示还在时长按「公园」→ 删除，点 **撤销**。
- **预期**：提示和别的提示同一个样子、同一个位置、同样高（带「撤销」的不比只说一句的「已复制」高）（不是屏幕底部的黑条）；「撤销」是文字按钮，和提示底色同一块，不是另贴的色块；点了以后「公园」回来。亮、暗两种主题下截图都协调、看得清。滑掉「散步」提示「已删除 1 项」，接着删「公园」同一条提示变成「已删除 2 项」，点 **撤销** 两条都回来。
- **JVM**：`MotionNoticeUatTest.clipboardDeleteUndoneOnTheNoticeInEitherTheme`（亮暗主题下删条目都在同一提示条上撤销，接连删两条变成已删除 2 项、一起撤销）、`UndoChipTest.aNoticeWithUndoIsAsTallAsOneThatOnlySays`（带撤销的和只说一句的一样高，撤销自己的内边距）；设备上不跑。

### MN-05 [P1] 切输入法时冒出的小标签不挪提示条
- **前提**：B0-五笔，空框。
- **操作**：长按一个候选选 **删除**（或做别的会出带 **撤销** 的提示条的事），提示条还在时点地球键，键盘左上角冒出小标签「拼」的那一下点提示条上的 **撤销**。再在窄屏（320 dp 宽）、横屏、单手（靠左、靠右）、悬浮、宠物站在键盘上时各看一遍，亮暗各看一遍。
- **预期**：小标签出来和消失时提示条都不动，点 **撤销** 就撤销，不会点到后面的应用。小标签不压提示条，也不压宠物：提示条旁边空着时在原处（键盘左上角），提示条宽到那里时在提示条上面（悬浮键盘贴着屏幕顶时在下面）。没有提示条时小标签和以前一样。正在打的编码不同：输入法自己报的提示照旧给编码行让位。
- **JVM**：`NoticeLabelUatTest`（各种键盘样式、窄屏、横屏、宠物、亮暗下提示条的位置不变，小标签不压提示条和宠物；标签还在时出来的提示；编码换成标签时提示条落回）、Rust `a_label_keeps_off_the_notice_which_stays`、`with_no_room_past_the_notice_no_label`、`under_a_board_at_the_top_the_label_goes_under_the_notice`；设备上手动看。

### MN-06 [P1] 鸿蒙：提示条在键盘上方，不盖工具栏和按键
- **前提**：鸿蒙，B0，「长文本」框。
- **操作**：打几个字，退格上滑（清除），看「已清除 | 撤销」；再分别在这些情况下各做一次看提示条：打着 ni（编码浮在键盘上方）、**编码行** 选「嵌在键盘里」时打着 ni、编码那条上单独显示文字包的状态时（「文字包还读不到，先只能打字母」这类）、悬浮键盘、单手（靠左、靠右）、横屏、横屏把键盘调到最高再打着 ni、展开候选页、宠物站在键盘上、系统深色、系统显示大小和字号调到最大（1.45 倍）；再看一段很长的提示（语音改错后问「让语音记住『…』？」）。把两个键的上滑都设成「切换笔画/声调筛选」，提示还在时连滑两次。
- **预期**：提示条都在键盘上沿上方（打着字时在编码那条上方），不盖候选栏、工具栏的按钮和第一排键；键盘上方矮得放不下时盖在编码那条上，仍不盖按键；带「撤销」的点得到（按钮整个高度都点得到）；字多时折行或末尾省略，不伸到状态栏里；文字包状态那条在提示条出来时挪到提示条上面或先不显示，提示条不动；提示条两旁点到后面的应用；键盘高度（应用看到的）不跳。第二次换成新的文字（笔画筛选 / 声调筛选），不停在第一次的。
- **鸿蒙**：鸿蒙上没有「拼」小标签（切输入法时提示条先收起，拼音反查键也不在编码那条上冒「拼」）。手工照做截图（`dev/shots/hm-notice/`）。位置由 `ffi-ohos` 的 `bar::tests` 断言：`a_notice_is_over_the_keyboard_and_the_code_never_over_the_bar`、`a_notice_in_a_short_band_keeps_whole_within_it`（最矮的带子打着字时提示条整个在面板里）、`with_no_band_a_notice_is_over_the_bars_top_and_seen`（面板矩形设不上时盖在候选栏上沿，看得见、点得到）、`a_label_goes_past_the_notice_which_stays`；ArkTS 单测 `NoticePlace` 只测哪些是标签、点按区域的换算（被面板顶切掉的部分不收点按）。
  - 2026-12-18 Pura 90 模拟器（fix/hm-notice 的 UAT 调试包）：清除、打着 ni、编码行嵌在键盘里和在框里、悬浮、单手、横屏（分体）、展开候选页、宠物站在键盘上、深色、「要记住『汪小明』吗？编码 iije | 记住」，提示条都在键盘上沿上方，没盖工具栏和按键，键盘上沿没动；提示条左边点「汪」前面，光标挪到了框的开头（再打「汪」成了「汪汪小明」），点到了后面的应用。修之前（dev/0.8.0）「已清除 | 撤销」在工具栏正中。
  - 2026-12-18 Pura 90 模拟器，审查修改后再看：清除、编码行嵌在键盘里、单手、悬浮、「要记住『汪小明』吗？」、宠物，提示条照旧在键盘上方，「撤销」上下居中。**文字包状态 + 提示条同时出现那一步没测**：模拟器上做不出只显示状态的那一条（要文字包读不到、没打开，或者安装包没有应用数据组；拿默认签名的包试过，它照样读到了文字包），只有上面的 Rust 单测。横屏把键盘调到最高、面板矩形设不上两种也没在设备上做出来。
  - 2026-12-18 Pura 90 模拟器（release/hm-073-bp 的调试包）：「试一试」多行框打字后退格上滑，「已清除 | 撤销」在键盘上沿上方，没盖工具栏和第一排键；马上点 **撤销**，字回来了（截图 `dev/shots/hm-notice/cleared-notice.jpeg`、`after-undo.jpeg`）。别的几种情况这次没在设备上做，只有上面的单测。

## 始终显示悬浮条

### MN-10 [P1] 打开后停靠的键盘也有悬浮条，按键高度不变
- **前提**：B0-设置。
- **操作**：**外观 → 大小与样式** 打开 **始终显示悬浮条**；回测试页点「普通文本」框；再把 **悬浮键盘拖动条** 改成"上面"看。
- **预期**：停靠的键盘下面（改成上面后在按键上面）多一条带短横的条，右端什么都没有；按键行和没开时一样高，整个键盘高出那一条。
- **JVM**：`MotionNoticeUatTest.theDockedHandleUnderOrOverTheKeysTheKeysAsTall`（停靠时悬浮条在下或在上，按键高度不变）；设备上不跑。

### MN-11 [P0] 长按悬浮条中间脱离成悬浮键盘，手指不松接着拖
- **前提**：同 MN-10，悬浮条在下面。
- **操作**：按住条中间的短横不动，觉得一震后不松手往上拖到屏幕中间，松手；再拖着横条往下拖到屏幕底部松手。再长按短横，一震后不松手稍往上再一路拖进屏幕底部那条空位松手；然后 ⋯ → **悬浮键盘**。
- **预期**：长按后键盘变成悬浮的小键盘，在手指下面跟着手指走，松手停在屏幕中间；拖到底部松手又放回底部，悬浮条还在。第二次长按后不松手拖进底部空位，松手就放回底部；再悬浮时回到第一次停的屏幕中间。
- **JVM**：`MotionNoticeUatTest.aLongPressOnTheHandleLetsItFloatUnderTheFinger`（长按悬浮条脱离成悬浮键盘并跟着手指）；设备上不跑。

### MN-12 [P2] 单手模式时悬浮条和键盘一样宽
- **前提**：同 MN-10；状态面板里打开 **单手模式**。
- **操作**：看悬浮条。
- **预期**：悬浮条只有靠边那块键盘那么宽，短横在那块键盘的正中。
- **JVM**：`MotionNoticeUatTest.oneHandedTheHandleAsWideAsTheKeyboard`（单手时悬浮条和键盘一样宽）；设备上不跑。

### MN-13 [P2] 读屏时用把手分离的悬浮键盘，转屏、换主题后还在原处
- **前提**：同 MN-10；能开 TalkBack 的真机或模拟器（AVD youmo 的 google_apis 镜像带 TalkBack），打开 TalkBack；**外观 → 大小与样式 → 横屏键盘样式** 选"悬浮"（转过去也是悬浮）。
- **操作**：在「普通文本」框里让键盘出来；用 TalkBack 选中悬浮条的把手，双击并按住（读屏把它当一次长按，没有手指可拖，键盘在原处脱离成悬浮的）；记下悬浮键盘的位置；转屏再转回来；再换一个主题（或切深色模式）回来看。
- **预期**：双击按住后键盘变成悬浮键盘，停在脱离的地方；转屏和换主题后悬浮键盘仍在原处，没有跳回底部或别的位置。

## 候选字号

### MN-20 [P1] 候选字号调大调小，候选栏跟着变，按键不变
- **前提**：B0-设置。
- **操作**：**外观 → 大小与样式 → 候选字号** 拉到最大（28 sp）；回测试页在「普通文本」框打「公园」，选中复制，让剪贴板有条目；打 n i h a o 看候选栏，点 ⌄ 展开看；再打开剪贴板面板看左上的返回键盘和右上的清空，打开状态区域看设置键，打开文本编辑面板看剪贴板键；每种字号下打字前都点空闲栏的 › 展开工具栏看一眼再收起；再把字号拉到最小（14 sp），打字前先看空闲栏的几个键，再同样看一遍。
- **预期**：28 sp 时候选字明显变大、候选栏变高，展开的候选格子里字也变大；展开的候选格子一行也变高；14 sp 时都变小，打字前空闲栏的 ›（展开工具栏）、表情、语音输入、收起键盘几个键完整、每个不窄于 40 dp，两种字号下展开的工具栏的键（撤销、重做、文本编辑、剪贴板、状态区域、手写……）都完整、和栏一样高；默认的十个键每个 40 dp 要 400 dp 宽，屏幕不比这宽（或 28 sp 时放不下）就可以挤窄，但不窄于 28 dp（再窄就改成左右滑动），比这宽时 14 sp 下每个不窄于 40 dp；候选栏右边的 ⌄ 和剪贴板面板的返回键盘仍完整、不被裁；剪贴板面板的清空、状态区域的设置键、文本编辑面板的剪贴板键两种字号下也都完整、和栏一样高、图标居中，14 sp 时不窄于 40 dp；按键行的高度两次都一样（整个键盘跟着候选栏高矮）。设置里实体键盘那一项叫 **浮动候选窗字号**，和这一项分开（名字由 ST-33 查）。
- **JVM**：`BarUatTest.candidateTextSizeChangesBarNotKeys`（28/14 sp 下栏变高变矮、按键行一样高、空闲栏的键不窄于 40 dp，默认工具栏（钉着手写）的键不窄于 28 dp、屏宽超过 400 dp 时 14 sp 下不窄于 40 dp，剪贴板的清空、状态区域的设置、文本编辑的剪贴板和栏一样高；四张图）；设备上不跑。

### MN-22 [P1] 外观页预览的候选栏跟着候选字号变高变矮
- **前提**：B0-设置。
- **操作**：**外观 → 大小与样式**，看本页上方的键盘预览；把 **候选字号** 拉到最大（28 sp），确定；再看预览；再拉到最小（14 sp），确定，再看。
- **预期**：28 sp 时预览的候选栏马上变高（按键行跟着往下挪），14 sp 时变矮；不用离开本页；预览按键行的高度三次都一样。
- **JVM**：`SettingsPagesUatTest.thePreviewsBarFollowsTheCandidateSizeOnThePage`（大小与样式页上候选字号改成 28、14，预览的按键行跟着下移、上移，高度不变，不离开本页）；设备上不跑。

### MN-23 [P1] 候选字号小时候选之间更紧，第一页放得下更多
- **前提**：B0-设置。
- **操作**：**候选字号** 设 20 sp，在「普通文本」框打 n i h a o，数候选栏上不展开能看到几个候选；再设 14 sp，同样数；再设 28 sp 看一眼。
- **预期**：14 sp 时看到的候选比 20 sp 时多；候选之间的空隙随字号变小变大；单个字的候选也不会窄到难点（至少 32 dp）；候选少到一行放得下时靠左挨着排，不会摊满整栏。
- **JVM**：`BarUatTest.candidateSpacingFollowsTextSize`（14/20/28 sp 时每个候选左右留白 6/9/10 dp（最多 10 dp），单字量出的宽不小于 32 dp、放得下时不拉宽）；第一页放几个看设备。

### MN-21 [P2] 横屏时候选字号最大也给应用留 120 dp
- **前提**：同 MN-20 拉到 28 sp，**始终显示悬浮条** 打开；**键盘高度** 选"很高"。
- **操作**：转横屏，回测试页点「普通文本」框。
- **预期**：整个键盘区（候选栏、悬浮条、按键）上方仍给应用留至少 120 dp（同 LS-27；脚本只量这一条），按键被压矮（截图看），每行不矮于 36 dp；小手机手势导航时键已在每行 36 dp，应用降到约 88 dp。
- **JVM**：`MotionNoticeUatTest.landscapeLargestCandidatesStillLeaveTheApp120dp`（横屏最大候选字号、始终显示悬浮条时，悬浮条和栏上方仍有 120 dp）；设备上不跑。

### MN-80 [P1] 候选栏最多显示几个词：设了个数，栏上最多这么几个、每个更宽
- **前提**：B0-设置。
- **操作**：**外观 → 大小与样式 → 候选栏最多显示几个词** 保持「自动」，在「普通文本」框打 n i h a o，数候选栏上不展开看到几个；改成「4 个」，再打 n i h a o，截图；点 ⌄ 展开看；打 h a o 上屏，看联想；再改回「自动」打一次。
- **预期**：自动时和以前一样（20 sp 下竖屏七八个）；4 个时栏上正好 4 个候选，每个约占候选栏（⌄ 左边那段）的四分之一宽，字号不变；⌄ 展开的表格从栏上没显示的那个接着排；联想词也最多 4 个；改回自动又和以前一样。实体键盘的 **每页候选数** 不受影响。
- **JVM**：`BarUatTest.aCapShowsAtMostSoManyWiderCandidates`（12 个短候选：自动时多于 4 个，4 个时正好 4 个、每个不窄于栏宽四分之一减分隔线，比自动时宽；两张图）；排法另由 `CandidateFramesParityTest` 里设 4、6、8 个的几组和 Rust `bar_layout` 单测对着；设备上不跑。
- **鸿蒙**：手工照做（截图看 4 个、每个四分之一宽）；排法是同一份 Rust（`Bar::row`），`ffi-ohos` 的 `replay_doors` 用安卓的那几组对着，`bar` 单测查设置读成几个，设置页的读法由 `SizeStyle.test` 查。
- **iOS**：XCUITest `testBarCount`（设 4 个：打字时一屏正好 4 个、每个约四分之一宽，联想出 × 后不超过 4 个，⌄ 的表从第 5 个接着排，转横屏后又是 4 个，改回自动多于 4 个；三张图）；候选栏是一页候选左右滑，有提示的候选连提示算一份，一屏可能少于 4 个；⌄ 的表从看不见的第一个接着排由 harness 测试 LooksHarnessTests 的 testTheExpandedListStartsAfterTheCandidatesInView 断言（4 个、自动）；几个由 `ffi-ios` 的 `bar_most` 读（sizes_door 单测对着设置表）。

### MN-24 [P1] 手写并入工具栏的提示只出一次，没看到的下次再出
- **前提**：从 0.6.0 升级（列表里有手写，同 PR-55）。
- **操作**：升级后不打开键盘就把应用进程杀掉（`adb shell am force-stop`）；再打开键盘；收起再打开。
- **预期**：提示在第一次真正显示键盘时出现一次；之后不再出现。进程被杀前没看到的，下次启动后照样出。
- **JVM**：`KotlinHostHandwritingTest.theHandwritingNoticeNotSeenIsToldAtTheNextStart`；设备上不跑。

### MN-25 [P2] 两条手写的提示各说一条
- **前提**：从 0.6.0 升级，列表里有手写（不在第一个）、在键上划是键盘手写（同 PR-56）。
- **操作**：打开键盘，看提示。
- **预期**：两条提示各出一次：「手写已并入工具栏……」和在键上划那条，不合成一条、不重复。
- **JVM**：`KotlinHostHandwritingTest.bothHandwritingNoticesAreToldEachOnce`；设备上不跑。

### MN-26 [P2] 应用的 toast 1 秒、2 秒就收起，无障碍调长的照系统建议
- **前提**：系统的无障碍超时是默认：Android 10 是 无障碍 →「操作执行时长（无障碍功能超时）」，Android 16 是 无障碍 → 定时控制 →「等待操作的时长（无障碍功能超时）」。这一项同时设「阅读」和「操作」两个时长（`accessibility_non_interactive_ui_timeout_ms`、`accessibility_interactive_ui_timeout_ms`，API 29、36 上实测），系统设置里没有单独的阅读时长；toast 和只说一句的提示按阅读时长，带按钮的提示两个都看。
- **操作**：在本应用设置里做一件会弹 toast 的事（比如 **开发者** → 清空剪贴板数据库，弹「完成」），数着看它停多久。再把上面那一项调成 10 秒，回来再做一次。
- **预期**：第一次的 toast 约 1 秒就收起（不是系统的 2 秒）；长 toast（比如主题没保存）约 2 秒。调成 10 秒后，toast 停约 10 秒（系统自己按这个设置延长，本应用不提前收起）。
- **JVM**：`ToastTest`（短 1 秒、长 2 秒后取消，按 `getRecommendedTimeoutMillis` 延长，新的一条马上顶掉还在的一条；SDK 29 和 35）、`UndoChipTest.aLongerTimeoutAskedOfTheSystemIsKept`（键盘上方提示同样延长：只说一句的按阅读时长，带按钮的也按操作时长）；设备上见 impl report 的模拟器核对。

### MN-27 [P2] 皮肤转来的按下缩放受「键盘动效」开关管
<!-- dev/design/063-skin-import §1 -->
- **前提**：B0-设置，**跟随系统深色模式** 关掉；脚本现做的百度皮肤 `uat-skin-press.bds`：退格按下时缩到 90%、255 ms（放在退格上：字母键按住时有气泡盖着键面）。
- **操作**：导入、选用；按住退格。到 **外观 → 大小与样式** 关掉 **键盘动效**，再按住退格；最后把它打开。
- **预期**：开着时按住的退格比松开时窄，约九成，动画很短（不超过 80 ms）；关掉后不缩。
- **JVM**：转换出的 `press-scale`、`transition`（最长 80 ms）由 `BaiduClassicTest` 断言，这个样本只在退格上写由 `SkinImportUatTest.aSkinsPressShrinkComesOverOnBackspace` 断言；按下后缩没缩在设备上看（动画，同 ST-26，`19-motion-notices.py` 截图量退格键面的宽度）。

## 宠物

格式和规则见 [theme-pet.md](../docs/theme-pet.md)。宠物都用 `scripts/19-motion-notices.py` 现画的帧图：`uat-pet.theme` 每个状态一种颜色（idle 紫、typing 红、delete 蓝、enter 绿、space 黄、sleep 深灰、wake 青），帧上写着状态名和帧号，动作状态每秒 2 帧、6 帧，截图赶得上。

### MN-28 [P1] 宠物跟着按键换动作
- **前提**：B0-设置，导入 `uat-pet.theme` 并选用，在「普通文本」框。
- **操作**：依次按字母、退格、回车、空格，每下之后看宠物、等它播完；打 n i h a o 空格，等宠物回到 idle，在空格上按住左右滑动移光标；连按两个字母；点一下宠物盖住的那个键；不按键等 30 s；按一个键；按一个字母后马上点同一页的另一个输入框；切到表情面板再切回来；收起键盘再弹出。
- **预期**：每一下宠物换成对应颜色的那组帧，播完回 idle；在空格上滑动移光标时宠物停在 idle，不换成 typing 或 space（方向键也一样，只在 JVM 上断言）；连按字母时 typing 接着播、不从头重播；点宠物盖住的键，打出的是那个键（宠物手势都没设，默认）；30 s 后变成 sleep，按一个键醒来（先 wake 再 typing）；换到同一个 App 的另一个输入框时接着播，不藏起、不回 idle；表情面板上看不到宠物，回来、以及重新弹出后都是 idle 第一帧。
- **JVM**：`PetUatTest.thePetChangesWithEachKindOfKey`（Robolectric 主线程 Looper 推时间，每个状态截一张）、`PetTriggersTest.whatIsNoKey`（空格滑动发出的方向键、Home/End、PageUp/PageDown 不算按键）；设备上留作冒烟（四类键、空格上滑动、睡着醒来、收起再弹出，看键盘右上角的颜色）。

### MN-29 [P1] 「键盘动效」关掉时宠物不动
- **前提**：同 MN-28。
- **操作**：键盘开着时到设置里关掉 **键盘动效**，回来按这几类键、等 30 s；再打开，按一个字母。再把系统的动画时长缩放关掉（开发者选项「动画程序时长缩放」，或 `adb shell settings put global animator_duration_scale 0`），按几个键；改回 1（`… animator_duration_scale 1`），按一个字母。
- **预期**：宠物马上停在 idle 第一帧、一直不动，按键也不变；再打开后按键又会动。系统动画缩放关着时宠物也不动；改回 1 后按的第一个字母宠物就播 typing（系统不通知这项变了，按键时才发现），不只是回到 idle。
- **JVM**：`PetUatTest.thePetStandsStillWithKeyboardMotionOff`、`PetViewTest.aKeyFindingMotionBackWithoutACallbackPlays`（系统动画缩放 0 时按键不动，改回 1 后的第一下就播）；设备上不跑（系统动画缩放那一段可以在模拟器上手工照做）。

### MN-30 [P2] 候选栏右端的宠物
- **前提**：导入 `uat-pet-bar.theme`（`place="bar-end"`；跑过并通过 MN-40 的设备 下载 里有）并选用。
- **操作**：打 n i h a o 出一排候选，再点开工具栏。
- **预期**：宠物在候选栏最右、竖直居中；候选不压在它下面，能滑到最后一个候选；工具栏按钮也不压在它下面。
- **JVM**：`PetUatTest.aBarPetLeavesItsWidthToTheCandidates`；设备上不跑。

### MN-31 [P1] 低端机的预算
- **前提**：模拟器（测试页的浏览器要 API 34+，youmo29 跑不了），B0-设置。脚本先记下 `dalvik.vm.heapgrowthlimit`（不超过 192 MB 时按低内存手机的 3 MB 预算，否则 6 MB）。
- **操作**：先选用另一个不带宠物的主题（`uat-warm.theme`）打几个字再清空（进程第二次换主题时不管有没有宠物都会长 2–3 MB，先换掉这一次）；再把同一个主题不带宠物（`uat-nopet.theme`）和带宠物（`uat-pet.theme`）各选用一次，打几个字再清空，量 `dumpsys meminfo` 的 TOTAL PSS（先让 ART 回收一次，取三次的中位数）；两个主题下都在空输入框里连按退格 1000 下再量（不带宠物的先按一轮热身）。
- **预期**：带宠物比不带的多出的不超过预算 + 1 MB；带宠物连按 1000 下比不带宠物时多长的不超过 1 MB（按键时不解码、不分配）。按键到画出的时间和不带宠物时一样（perf 的噪声范围内，发版时用 `uat/tools/perf.py` 人工比）。
- 只能在设备上。解码次数（启动那一次之外为 0）和重复排帧用同一个 `Runnable` 由 `PetFramesTest`、`PetViewTest` 在 JVM 上查。

### MN-32 [P2] 宠物跟着键盘走；写错的宠物
- **前提**：同 MN-28；另有 `uat-pet-broken.theme`（`<pet>` 少了 idle）。
- **操作**：开单手模式（靠左、靠右各一次），再开悬浮键盘拖到别处；再导入 `uat-pet-broken.theme` 并选用。
- **预期**：单手、悬浮时宠物都在键盘区的右上角，不在侧边按钮那一列；`uat-pet-broken` 照常导入、能选用，没有宠物；主题列表的缩略图里都没有宠物。
- **JVM**：`PetUatTest.thePetGoesWithTheBoardAndABrokenPetIsLeftOut`（单手靠左、靠右、悬浮各截一张，核宠物在键盘区的角上、在字母键的范围里；坏的那个导入成功、没有宠物）；设备上不跑。

### MN-33 [P1] 切换系统深色模式后宠物照常动
- **前提**：同 MN-28（`uat-pet.theme` 有浅色、深色两版；**跟随系统深色模式** 开着，新装默认）。
- **操作**：键盘开着时把系统切到深色（`adb shell cmd uimode night yes`），回测试页点「普通文本」框，按一个字母；再切回浅色（`… night no`），按一个字母；不按键等 30 s。
- **预期**：每次切换后键盘换成对应的那一版，宠物是 idle，按字母后播 typing；30 s 后睡着。
- **JVM**：`PetUatTest.thePetStillPlaysAfterTheSystemsDarkModeSwitches`（切深色、浅色各一次，每次照系统那样收起再马上弹出键盘、窗口不离开，按键要播 typing，最后 30 s 睡着）；`InputViewShownTest`；设备上冒烟（深色版键盘的底色接近 sleep 的深灰，那一步只在其余几种颜色里认）。

### MN-34 [P1] 站在键盘上面的宠物：只挡画出来的地方
- **前提**：B0-设置，导入 `uat-pet-above.theme`（`<pet place="above">`，`scripts/19-motion-notices.py` 现做，不在 fixtures 里）并选用，在「普通文本」框。
- **操作**：看键盘上沿右头；点宠物旁边、它上面的 App 空白处。
- **预期**：宠物的脚踩在键盘上沿（脚下和键盘之间没有空隙，帧按整数倍放大比框小时也一样）、右边和按键对齐，身子在 App 上；App 的排版还是到键盘上沿为止；宠物透明的地方、旁边点的都是 App（输入框不失焦、键盘不收）。
- **JVM**：`PetAboveUatTest.itStandsOnTheKeyboardsTopEdgeTakingOnlyItsDrawnPixels`（帧图只画下半截：下半截在可触摸区里，上半截、旁边不在；`contentTopInsets` 是键盘上沿）、`PetViewTest.standingAboveItsLowestDrawnRowIsTheBoxBottom`（帧图不是方的也一样）、`theCellsItTakesFollowItsFeet`（画出来的最下一行就是框底，点宠物的格子跟着）；设备上冒烟（键盘上沿右头是 idle 的颜色）。

### MN-35 [P1] 点宠物做 App 设置里定的事，刚按过键时不算
- **前提**：同 MN-34；**按键 → 按键字符和快捷键 → 宠物** 里 **轻点** 设成「全选」。
- **操作**：框里打几个字，停一秒，点宠物；再按一下空格后马上点宠物。再把 **轻点** 改成「复制」，在「普通文本」框打 hello、全选，停一秒点宠物，看剪贴板；在「密码」框打 secret、全选，停一秒点宠物，再看剪贴板。
- **预期**：第一次全选了框里的字，宠物播 `tap`；按空格后马上点的那下不算（不全选），也不漏给下面的 App：什么都不做。设成复制后，普通文本框里点宠物把「hello」复制进剪贴板；密码框里点了剪贴板不变（还是「hello」，没有「secret」：密码不复制）。
- **JVM**：`PetAboveUatTest.aTapRunsWhatTheUserSetButNotRightAfterAKey`、`aTapSetToCopyCopiesNoPassword`（轻点设成复制：密码框里剪贴板不变）；设备上不跑（设置卡片在 `PetActionsCard`）。

### MN-36 [P1] 长按拖着宠物换位置，记住
- **前提**：同 MN-34。
- **操作**：长按宠物，拖到屏幕左边、往上一截，松手；收起键盘再弹出。再把 **轻点** 设成「全选」，框里打几个字，开 TalkBack：摸到宠物，双击；在读屏的操作菜单里选「宠物回到主题定的位置」；把光标移到宠物身后（宠物变淡）再摸它。
- **预期**：长按时宠物稍微放大、底下有影子、振一下；拖近左边时吸到和按键左边对齐；松手停在那里，收起再弹出、换了主题再换回来都还在那里。设置里 **宠物位置恢复默认** 后回到右头。TalkBack 念「宠物」，双击等于轻点（全选了框里的字）；选「宠物回到主题定的位置」后宠物回到右头，拖过的位置忘掉；变淡时读屏摸不到它，也没有这些操作。
- **JVM**：`PetAboveUatTest.heldItIsDraggedAndStaysWhereLetGo`（位置存进 `petSpots` 的 `port-docked`，键盘重建后同一位置）、`aScreenReaderTapsAndMovesItBackAndFadedFindsNothing`（读屏双击即轻点、回到原位清掉位置、变淡后无标签无动作）；设备上冒烟（拖到左上，收起再弹出后还在左上）。

### MN-37 [P1] 光标走到宠物身后，宠物变淡，手指穿过去
- **前提**：同 MN-34。
- **操作**：在多行框里打字，让光标走到宠物身后；再让光标离开。
- **预期**：光标在宠物框里时宠物淡到约三分之一，点它点到的是 App；光标离开后恢复，又能点到宠物。
- **JVM**：`PetAboveUatTest.theCursorUnderItFadesItAndTheAppGetsTheTouches`；设备上不跑（光标位置跟输入框排版走，模拟器上不好稳定复现）。

### MN-38 [P2] 上面放不下、或关了开关，回到候选栏右边
- **前提**：同 MN-34；**按键 → 按键字符和快捷键 → 宠物** 里 **轻点** 设成「全选」。
- **操作**：横过来，框里打几个字，停一秒，点宠物；再竖回来，到 **外观 → 大小与样式** 关掉 **宠物可以站到键盘上面**，框里打几个字，停一秒，点宠物；看设置里的宠物卡片。
- **预期**：横屏时键盘上方太矮，宠物缩小待在候选栏右头，不挡 App；关掉开关后竖屏也待在候选栏右头。两处点它都全选了框里的字（拖不动）；宠物卡片不变灰，三行都能改。
- **JVM**：`PetAboveUatTest.shortOfRoomOrTurnedOffItSitsAtTheBarsEnd`（两处轻点都全选）、`PopupOverridesFragmentTest.PetActions.theCardIsOnWhereverThePetStands`；设备上不跑。

### MN-39 [P2] 沉进候选栏一头，站在 ⌄ 里面，⌄ 不动
- **前提**：导入 `offset-x="16dp" offset-y="32dp"` 的站上面的宠物主题并选用；另做一次：不用 `offset`，把宠物拖到右头偏左一点、往下沉进栏里松手；再做一次：主题写 `align="top-start" offset-x="16dp" offset-y="24dp"`（放在起始端，沉进栏的左头）。
- **操作**：看工具栏；打 n i h a o 出候选。
- **预期**：两次宠物都挪到 ⌄ 左边紧挨着它、下半截沉进候选栏，不盖住 ⌄ 也不盖住别的按钮；⌄ 和宠物站着时一样在栏的最右头，打字前后都不动；候选字在宠物左边结束，滑得到最后一个；没候选时右边的常驻按钮按整格往左让，顺序不变。放在起始端（`top-start`）时宠物在栏的左头，没打字时空闲条的中段、打字时的候选字都从宠物右边开始，不被它盖住。
- **JVM**：`PetAboveUatTest.sunkIntoTheBarsEndItStandsInsideTheEndButtonWhichStays`（主题的 offset 和拖过的位置各一次）、`sunkIntoTheBarsStartTheWordsAndTheIdleMiddleBeginPastIt`（主题放在起始端：候选和空闲中部从宠物之后开始）、`RustBarTest.theToolbar`；设备上不跑。

### MN-40 [P0] 站在聊天 App 的「发送」上：透明处和变淡时点到的是 App
- **前提**：B0-设置，导入只在框的右下四分之一画了东西的 `size="64dp"` 站上面的宠物主题（`scripts/19-motion-notices.py` 现画）并选用；装好输入测试台（uat/TESTBED.md 的 `chat` 页）。
- **操作**：打开测试台 `chat` 页，点底部输入框；点宠物框里透明的左下角；点宠物画出来的地方；看 `adb shell dumpsys input` 里输入法窗口的 `touchableRegion`；
  点输入行正上方右对齐的多行框（光标在右头、宠物身下），再点宠物画出来的地方；再导入选用设了 `offset-x="16dp" offset-y="24dp"` 的同样大小的宠物，回到 `chat` 页点输入框。
- **预期**：宠物站在键盘上沿右头，正好盖着「发送」；点透明的角，测试台记一次 `send`，输入框不失焦、键盘不收；点画出来的地方什么都不做，不记 `send`；
  `touchableRegion` 在键盘上方只多宠物画出来的那块（4 dp 的格，不含透明的四分之三）；光标在宠物身下时宠物变淡（还看得见，不是没了），点它中心又记一次 `send`；
  沉下去的宠物下半截在栏里，右边紧挨在 ⌄ 里侧，⌄ 和没沉时一个位置，栏里的按钮没有压在它底下的。
  模拟器 youmo 和 youmo29（Android 10）各跑一遍（youmo29 上运行器的 B0 要测试页的浏览器，打不开：起模拟器、`uat.py packs` 后停在设置首页，直接调脚本的 `mn40`，它不用测试页）。
- **JVM**：`PetAboveUatTest.itStandsOnTheKeyboardsTopEdgeTakingOnlyItsDrawnPixels`、`theCursorUnderItFadesItAndTheAppGetsTheTouches`；设备上跑（`MN-40`）。

### MN-41 [P1] 角上和候选栏右边的宠物也接手势，没设时不挡键
- **前提**：B0-设置，导入一个宠物在键盘右上角、`size="56dp"`、帧图只画了下半截（上半截透明）、有 `tap` 状态的主题（`PetUatTest` 现画；手工做用 `uat-pet-corner-half.theme`：在这台设备上跑过并通过 MN-40 后 下载 里有）并选用，在「普通文本」框；**按键 → 按键字符和快捷键 → 宠物** 三个手势都是「不做什么」（默认）。
- **操作**：框里打 hello，停一秒，点宠物画出来的地方；再把 **轻点** 设成「全选」，回来停一秒点宠物；点宠物框里透明的地方；按一个字母后马上点宠物；停一秒，按住宠物约 1 秒再松手；
  点一下候选栏空着的地方后马上点宠物；打开键上手写，停一秒点宠物。关掉键上手写，再把 **双击** 也设上，停一秒点一下宠物，马上按逗号键；
  框里改回 hello，先点开工具栏（候选清掉后），停一秒点一下宠物，马上点剪贴板。
  再导入并选用 `uat-pet-bar.theme`（`place="bar-end"`，有 `tap` 状态；同样在 下载 里），停一秒点宠物。
- **预期**：手势都没设时点宠物打出的是它盖住的键，宠物不播 `tap`。设了轻点后点宠物画出来的地方全选了框里的字、宠物播 `tap`，不打出下面的键；
  点透明处、按完字母马上点、点完候选栏马上点、手写开着时点，都不全选（按到的是下面的键或笔画）；按住约 1 秒松手什么都不做（不全选、不打出键、宠物不拿起来）；
  设了双击时点一下后马上按逗号：框里只剩一个「，」（先全选，逗号再把它换掉；要是先打出逗号再全选，框里是全选着的「hello，」）；
  点一下后马上点剪贴板：也是先全选了框里的字，剪贴板随后打开（点一下后马上换主题、等单击的那一下就丢掉，靠 JVM 测：设备上切深色赶不进双击等待的 300 ms）。候选栏右边的宠物点了也全选，手势都没设时点它就是点候选栏。
- **JVM**：`PetUatTest.aCornersPetTakesTheGesturesSetOnItsDrawnCellsOnly`（画出来的格子、透明处、刚按过键、长按、读屏双击）、`withNoGestureSetEveryPetIsDecorationOverTheKeys`、`theBarsEndPetTakesATouchOnlyWithAGestureSet`、`whileTheKeysTakeHandwritingACornersPetTakesNoTouch`、`aScreenReaderFindsTheCornersPetOnABoardThatWritesNothing`（读屏节点跟着显示的键盘写不写字变）、`rightAfterATouchThatTypedNothingThePetTakesNone`、`aSecondFingerOnThePetRunsNothing`、
  `aTapWaitingForASecondIsDroppedWithTheKeysItWasMadeOn`、`aTapWaitingForASecondRunsBeforeTheKeyTypedMeanwhile`、`PetAboveUatTest.shortOfRoomOrTurnedOffItSitsAtTheBarsEnd`、
  哪些触摸归宠物（画出来的格子、接不接、扫到的、别的手指）由 youmo-board 的 pet_parity 金样查；设备上不跑。

### MN-42 [P1] 角上的宠物：两根手指和读屏（真机或手工）
- **前提**：同 MN-41（`uat-pet-corner-half.theme`：在这台设备上跑过并通过 MN-40 后 下载 里有），轻点设成「全选」、划一下设成「撤销」。
- **操作**：按住一个字母不放，另一根手指点宠物；一根手指按住宠物，另一根也落到宠物上，两根先后抬起。开 TalkBack，摸到宠物，双击；在宠物框透明的地方摸；把三个手势都设回「不做什么」再摸宠物的地方。
- **预期**：另一根手指按着键时点宠物，打出的是下面的键，不全选；两根手指都落在宠物上时什么都不跑（不全选、不撤销）。TalkBack 念「宠物」，双击等于轻点（全选），
  操作菜单里有设了的手势、没有挪宠物的几项；手势都没设时读屏摸不到宠物，摸到的是下面的键。读屏的宠物框是整个方框，在透明处摸也是宠物（已知，不改）。
- **JVM**：Robolectric 分不开多指事件，读屏的触摸浏览也不在 JVM 上，只断言闸门那一半：`PetUatTest.aSecondFingerOnThePetRunsNothing` 直接把双指事件发给宠物。

## 鸿蒙的主题按键音、按键特效和宠物

### MN-60 [P1] 鸿蒙：主题带的按键音
- **前提**：鸿蒙模拟器，B0；「下载」里有 `uat/fixtures/theme-sounds-icons/` 打成的 `uat-sounds.theme`（五类按键音：letter、function、space、enter、backspace）。
- **操作**：设置 → 外观 → 主题 → ＋ → 导入主题文件，选它，看确认框；导入、选用。按键音设成 **启用**（按键音音色默认 **跟随主题**），回到框里按一个字母；再把按键音音色设成 **跟随系统**（`key_sound_source=System`），按一个字母。
- **预期**：确认框写「带按键音：字母键、功能键、空格、回车、退格。」，不再说「还不放主题自带的按键音」。跟随主题时第一次按键后主题的五个声音都载进来（键盘的日志 `theme sounds: backspace,enter,function,letter,space`），每类键放它自己的声音，没给的类放字母键的；跟随系统时不载主题的声音，放键盘自己的「嗒」。按键声音量（`button_sound_volume`，0 为默认）照设的大小放，主题的默认放一半音量（同 Android 的 −6 dB）。
- **鸿蒙**：设备上跑 `MN-60`（听不到声音，只核载进来的那行日志和确认框）；选哪个声音由 `ffi-ohos` 的 `fx::tests` 断言（board 的 `key_sound::choose`）。

### MN-61 [P1] 鸿蒙：按键特效（涟漪、粒子），受「键盘动效」管
- **前提**：鸿蒙模拟器，B0；脚本现做的 `uat-effects.theme`：`uat-sounds-icons` 加 `key.space:pressed` 的 `ripple-image(fx.png, 200%, 600ms)` 和 `key.function:pressed` 的 `particles(fx.png, 8, 40dp, 600ms)`，`fx.png` 是一个品红的圆。
- **操作**：导入、选用，看确认框；点一下空格，马上截图；点一下退格，马上截图。再把 **键盘动效** 关掉（`keyboard_motion=false`），点一下空格马上截图。
- **预期**：确认框不再说「还不显示按键特效」。开着时空格上从按下处长出品红的圆、裁在空格的键面里、600 ms 内淡出；退格四周飞出 8 个品红小圆并淡出；关掉键盘动效后按键没有特效（省电模式下也没有）。按住、连按时每次按下都播，同时最多 8 个涟漪、48 个粒子（多的挤掉最早的）。
- **鸿蒙**：设备上跑 `MN-61`；粒子的飞法由 `ffi-ohos` 的 `fx::tests::particles_fly_as_the_scene_says` 对照 scene 的 `KeyEffect::ends`（和 Android 同一个随机数）。

### MN-67 [P1] 鸿蒙：键盘角上的宠物跟着按键换动作，「键盘动效」关掉时不动
- **前提**：鸿蒙模拟器，B0；脚本现做的 `uat-pet.theme`（同 MN-28 的帧图，`<pet>` 默认在键区右上角）。
- **操作**：导入、选用，看确认框；依次按字母、退格、回车、空格，每下之后截图、等它播完；把 **键盘动效** 关掉（`keyboard_motion=false`），按一个字母。
- **预期**：确认框不再说「还不显示宠物」，键盘的日志 `pet: idle,typing,…` 列出载进来的状态；宠物在键区右上角，是 idle 的颜色；每一下换成对应颜色的那组帧，播完回 idle；动效关掉后停在 idle 第一帧，按键也不换。
- **鸿蒙**：设备上跑 `MN-67`；哪类键播什么由 `ffi-ohos` 的 `pet::tests::keys_play_as_android_says`（board 的 `pet_triggers::of_action`）断言，帧和状态机是 scene 的 `PetMachine`（`scene/tests/pet_machine.rs`）。

### MN-68 [P1] 鸿蒙：站在键盘上面的宠物，点它做设的事，拖动后记住
- **前提**：鸿蒙模拟器，B0；`pet_actions` 的 **轻点** 设成「全选」（`@1` 下一行 `tap\tselect_all`）；脚本现做的 `uat-pet-above.theme`（`<pet place="above">`）。
- **操作**：导入、选用；看键盘上沿右头；框里打 hello，停一秒，点宠物，再打 x；停一秒，长按宠物拖到左边、往上一截松手；退出 App 重新进来弹出键盘。
- **预期**：宠物的脚踩在键盘上沿、右边和按键对齐；点它全选了框里的字（打 x 后框里只有 x）；拖完停在左边，重新弹出后还在那里（位置是 `pet_spots`，和选键盘一样记在键盘那份设置里，备份带上，同 Android）。键盘上方报给系统的可触摸区只多宠物的整个框（鸿蒙 `updateRegion` 最多 4 块，见 xplat.md §8）。
- **鸿蒙**：设备上跑 `MN-68`；摆法、拖动、吸附、变淡、手势和密码框里不跑读框的命令由 board 的 `tests/pet_host.rs` 断言。

### MN-69 [P2] 鸿蒙：候选栏右头的宠物，⌄ 不挪
- **前提**：鸿蒙模拟器，B0；脚本现做的 `uat-pet-bar.theme`（`<pet place="bar-end">`）。
- **操作**：先用内置主题弹出键盘，记下栏最右的按钮（⌄）在哪；导入、选用；看收起的工具栏；打 n i h a o。
- **预期**：宠物在栏的右头、⌄ 的左边（在栏头那一格里面）；⌄ 和不带宠物的主题一样在最右，工具栏和候选时都不挪；工具栏的别的按钮、候选都在宠物左边，不压在它下面（常驻按钮在各状态下不挪位置，同 iOS；Android 是整条栏缩进去、⌄ 跟着左移，见 xplat.md §8）。
- **鸿蒙**：设备上跑 `MN-69`。

### MN-70 [P1] 鸿蒙：站在键盘上面的宠物挡住光标时变淡，点下去落到框里
- **前提**：鸿蒙模拟器，B0；`pet_actions` 的 **轻点** 设成「全选」；脚本现做的 `uat-pet-above.theme`。
- **操作**：导入、选用；框是空的；把宠物沿键盘上沿拖到框的左头；光标不在宠物后面时按回车，让它一行一行往下走，直到宠物变淡（首页的框在高屏上离键盘有一段）；打 h，点宠物，退格。
- **预期**：宠物在右头时不淡；光标走到宠物后面时键盘的日志 `pet faded: true`、宠物变淡；点它没有全选（落到框里），退格只删掉那个 h，前面的换行都还在（全选的话会删光）；`pet gesture` 没有出现。
- **鸿蒙**：设备上跑 `MN-70`；挡没挡住光标由 board 的 `pet_host` 断言，光标位置来自 IME Kit 的 `cursorContextChange`。

### MN-71 [P2] 鸿蒙：横屏和竖屏的宠物位置分开记
- **前提**：鸿蒙模拟器，B0；脚本现做的 `uat-pet-above.theme`。
- **操作**：竖屏把宠物拖到左边三分之一处，在新的地方点它一下；转横屏弹出键盘；横屏下长按宠物，拖到左边三分之一处松手；转回竖屏弹出键盘；再转横屏弹出键盘。
- **预期**：拖完后点它有反应（日志 `pet gesture: tap`），原来站的地方点下去到应用；转横屏后宠物在主题的位置（右头），不跟竖屏拖到的地方（横屏读 `pet_spots` 的 `land-docked`）。横屏键盘上方放不下站着的宠物（不到 4 倍宠物高）时它在栏的右头，长按照样提起来，拖到左边松手就到栏的左头（同 iOS 在键盘上方没地方时；Android 栏头的宠物不能拖，见 xplat.md §8）。回到竖屏还在竖屏拖到的地方；再转横屏在横屏拖到的地方。
- **鸿蒙**：设备上跑 `MN-71`。

### MN-72 [P2] 鸿蒙：宠物沉进栏的右头时，收起的工具栏给它让位
- **前提**：鸿蒙模拟器，B0；脚本现做的 `uat-pet-above.theme`。
- **操作**：导入、选用；框是空的（栏上是工具栏）；把宠物往下拖、沉进栏的右头；再点一个空的邮箱框（栏上出 @qq.com… 后缀）。
- **预期**：栏最右的按钮（⌄）不挪位置；它左边的按钮都在宠物左边，不压在宠物下面（Android `IdleUi.petRoom`）。邮箱框里后缀行的各项和 ⌄ 都在宠物左边、不压在宠物下面，⌄ 和工具栏时同一位置（邮箱框这一步脚本没做，手工看）。
- **鸿蒙**：设备上跑 `MN-72`。

### MN-77 [P1] 鸿蒙：按下的缩放和下沉，松手淡出
- **前提**：鸿蒙模拟器，B0；脚本现做的 `uat-press.theme`：`uat-sounds-icons` 加 `qwerty/w:pressed` 填品红、`press-scale="85%"`、`press-sink="4dp"`，`qwerty/w` 的 `transition="600ms linear"`。
- **操作**：导入、选用；关掉 **按键时显示气泡**（气泡会盖住键）；按住 W 截图；点一下 W，马上截图。把 **键盘动效** 关掉（`keyboard_motion=false`），再按住 W 截图、点一下 W 马上截图。
- **预期**：按住时 W 的按下样子（品红）一下子出来，以键的中心缩到 85%（宽是动效关掉时的约 0.85）、往下沉 4 dp；松手后品红的按下样子盖在原样子上淡出，同时回到原大小原位置；连按得快（上一下的淡出时间内）时不慢慢变，直接到位。键盘动效关掉（或「关闭动画」、省电模式）时不缩不沉、松手不淡出。
- **鸿蒙**：设备上跑 `MN-77`；动作数值来自 scene 的 `Motion`（同 Android 的 KeyboardCanvasView），缩放、下沉、淡出、连按直接到位由 ArkTS 单测 `KeyPressMotion.test` 断言。

## iOS 的主题按键音、按键特效和宠物

### MN-62 [P1] iOS：主题带的按键音
- **前提**：iOS 模拟器，B0；`ios/tools/fx-theme.py` 由 `uat/fixtures/theme-sounds-icons/` 做的 `fx-corner`（五类按键音）。
- **操作**：导入 `fx-corner.theme`，看确认框；选用。按键音设成 **启用**（`sound_on_keypress=Enabled`，按键音音色默认 **跟随主题**），在框里按一个字母、空格、退格；再把按键音音色设成 **跟随系统**（`key_sound_source=System`）按一个字母；按键音设回 **跟随系统设置** 按一个字母。
- **预期**：确认框不再说「还不放主题自带的按键音」「还不显示宠物」「还不显示按键特效」。启用、跟随主题时第一次按键后主题的声音都载进来（键盘的日志 `youmo theme sounds: backspace,enter,function,letter,space`），每类键放它自己的声音，没给的类放字母键的；按键声音量（`button_sound_volume`）照设的大小放，默认放一半音量。跟随系统时放系统的键盘声。按键音 **跟随系统设置** 时 iOS 读不到系统「键盘按键声」开关，只交给系统放它自己的声音，不放主题的（§8）。
- **iOS**：选哪个声音、多大声由 `ffi-ios` 的 `fx_door::tests` 断言（board 的 `key_sound::choose`，同 Android）；模拟器听不到，载入看日志，手工或真机听。

### MN-78 [P1] iOS：内置主题自带的按键音
- **前提**：iOS 模拟器，B0，用 `ios/tools/build.sh` 打的包。
- **操作**：设置 → **外观**，选用内置主题 **奶油**；**声音与振动** 里按键音设成 **启用**、按键音音色 **跟随主题**；在框里按一个字母、空格、退格。
- **预期**：第一次按键后键盘的日志有 `youmo theme sounds: …`，里面有 `letter`（不是空的）；字母、空格、退格放主题自己的声音，不是系统的键盘声。别的带按键音的内置主题（多巴胺、机械键帽、液态玻璃、霓虹赛博、国风·天青）也一样。
- **iOS**：手工（打包时留下主题的声音文件，`ios/tools/build.sh`）。

### MN-63 [P1] iOS：按键特效（涟漪、粒子），受「键盘动效」管
- **前提**：iOS 模拟器，B0；测试主题 `fx-corner`：`key.space:pressed` 的 `ripple-image(fx.png, 200%, 600ms)`、`key.function:pressed` 的 `particles(fx.png, 8, 40dp, 600ms)`，`fx.png` 是品红的圆。
- **操作**：点一下空格，马上截图；点一下退格，马上截图；关掉 **键盘动效**（`keyboard_motion=false`）再点空格截图。
- **预期**：空格上从按下处长出品红的圆，裁在空格的键面里，慢慢淡出；退格四周飞出 8 个品红小圆并淡出；关掉键盘动效后没有特效（「关闭动画」、低电量模式、系统的「减弱动态效果」开着时也没有）。连按时每次都播，同时最多 8 个涟漪、48 个粒子。
- **iOS**：`ios/tools/sim-test.sh` 的 testThemeEffects（截图数品红点）；粒子飞法由 `fx_door::tests::particles_fly_as_the_scene_says` 对照 scene 的 `KeyEffect::ends`。

### MN-64 [P1] iOS：角上的宠物跟着按键换动作，「键盘动效」关时不动
- **前提**：iOS 模拟器，B0；测试主题 `fx-corner`（`<pet place="keyboard" align="top-end">`，每个动作一种颜色）。
- **操作**：在框里打一个字母，按一下退格；关掉 **键盘动效** 再打一个字母。
- **预期**：宠物在键区右上角；打字母时换成打字的动作，退格换成删除的动作，过一会回到待机；键盘动效关掉时停在待机第一帧不动。键盘内存（footprint）不超过 60 MB。
- **iOS**：testThemePet（读宠物的无障碍值；步骤 61-pet-corner 记内存）；帧和状态由 `pet_door::tests` 断言（board 的 `pet_frames`、scene 的 `PetMachine`）。

### MN-65 [P1] iOS：点宠物做 App 设置里定的事，刚按过键时不算
- **前提**：同 MN-64，宠物手势轻点设成「表情」（`pet_actions`）。
- **操作**：打一个字母后马上点宠物；停一秒再点宠物；手势都设回「不做什么」再点宠物所在的键。
- **预期**：刚按过键时点宠物不算（是打字碰到了它）；停一会再点打开表情面板；手势都没设时宠物不接触摸，点到的是下面的键。密码框里不跑读框的命令。
- **iOS**：testThemePet；刚按过键不算、没设时不接由 `pet_door::tests::a_corner_pet_sits_on_the_keys_and_takes_no_touch_till_a_gesture_is_set` 断言。

### MN-66 [P1] iOS：站在键盘上面的宠物在候选栏一头，长按拖到另一头，记住
- **前提**：iOS 模拟器，B0；测试主题 `fx-above`（`<pet place="above">`）。
- **操作**：看宠物在哪；长按宠物，拖到候选栏左头松手；再长按宠物等它变大，不拖，原地松手；再点它一下；重开键盘；在 App 里把 **长按延迟** 改成「长」（0.45 秒），回到一个新的框，按住宠物不动，原地松手；关掉 **宠物可以换边站**（`pet_above=false`）再看。
- **预期**：iOS 键盘画不到 App 上，键盘上面没有地方，宠物按共用规则（上面放不下）站在候选栏主题那一头、⌄ 里面，候选词给它让出位置，⌄ 不动；长按时宠物变大抬起、下面有影子，拖到左头松手后站到左头；原地松手后宠物缩回原大小、影子消失、站回原处，之后点它照常执行设置的动作；重开键盘还在左头（`pet_spots`）。长按延迟改成「长」后，按满约 0.45 秒宠物才变大抬起（不是改之前的 0.3 秒），原地松手后缩回、站在原位（换了长按延迟宠物重新做出来，照新的时长算）。开关关掉时宠物在候选栏右头、不能拖。光标走到宠物身后变淡的那条在 iOS 上没有（宠物不在 App 上，§8）。
- **iOS**：testThemePetAbove（步骤 62-pet-above-dragged）；摆法、拖放、记位置由 `pet_door::tests::standing_above_it_goes_to_a_bar_end_and_is_dragged_to_the_other`、`not_let_above_it_stays_at_the_bar_end_undragged` 断言；拖到一半被系统打断或收起键盘，之后打字宠物照常换动作，由 `a_drag_cut_short_leaves_it_playing_what_is_typed` 断言。

### MN-73 [P1] iOS：按下的缩放和下沉，松手淡出
- **前提**：iOS 模拟器，B0；测试主题 `fx-corner`：`qwerty/w:pressed` 填品红、`press-scale="85%"`、`press-sink="4dp"`，`qwerty/w` 的 `transition="600ms linear"`。
- **操作**：点一下 W，马上截图；关掉 **键盘动效** 再点 W 截图。
- **预期**：按下时 W 的按下样子（品红）一下子出来，以键的中心缩到 85%、往下沉 4 dp；松手后品红的按下样子盖在原样子上淡出，同时回到原大小原位置；连按得快（上一下的淡出时间内）时不慢慢变，直接到位。键盘动效关掉（或「关闭动画」、低电量模式、系统「减弱动态效果」开着）时不缩不沉、松手不淡出。
- **iOS**：testThemePressMotion（DEBUG 下 `testEffectsSlower=10` 放慢，截图量品红的范围：比键面窄、中心在键中心下面）；动作数值来自 scene 的 `Motion`（同 Android 的 KeyboardCanvasView）。

### MN-74 [P1] iOS：读屏下的宠物：手势、挪位置、念位置（手工）
- **前提**：iOS 真机或模拟器开 VoiceOver，B0；测试主题 `fx-above`，宠物手势双击设成「粘贴」。
- **操作**：用 VoiceOver 移到宠物上，听它念什么；上下划选动作，选「双击：粘贴」；选「宠物往左挪」；再选「宠物往左挪」；选「宠物回到主题定的位置」；手势都设回「不做什么」再找宠物。
- **预期**：念「宠物」和它在哪（「在右头，沉进候选栏」）；动作里有设了的手势（「双击：粘贴」）和五个挪位置的动作（往左、往右、往上、往下、回到主题定的位置）。选「双击：粘贴」就粘贴；往左挪：iPhone 键盘上面没地方，宠物只能在候选栏两头，所以一下挪到左头并念「在左头，沉进候选栏」，再往左挪念「已到边上：在左头，沉进候选栏」；回到主题定的位置回到右头。在 VoiceOver 下双击宠物等于轻点它。手势都没设时 VoiceOver 找不到宠物（它不接触摸）。角上的宠物没有挪位置的动作。
- **iOS**：要读屏，手工跑；动作、挪法和念法由 `pet_door::tests::a_screen_reader_moves_one_standing_above_from_end_to_end`、`a_screen_reader_runs_the_gestures_and_its_own_command_is_no_typing` 断言（board 的 `pet_host::Move`、`said`）。

### MN-75 [P1] iOS：宠物自己的命令打出的键不算「刚按过键」
- **前提**：同 MN-65，宠物手势轻点设成一个会打字或删字的命令（如「清除」）。
- **操作**：点宠物跑这个命令，马上再点宠物。
- **预期**：命令打出或删掉的字不算刚按过键（那是宠物自己的），马上再点宠物照样算数（同 Android 的 `owner.running`）。
- **iOS**：由 `pet_door::tests::a_screen_reader_runs_the_gestures_and_its_own_command_is_no_typing` 断言（`running` 时按键不记）；键盘里宠物跑命令时包在 `PetView.own` 里。

### MN-76 [P1] iOS：App 的按键字符和快捷键页的宠物卡片
- **前提**：iOS 模拟器，B0。
- **操作**：内置主题时打开 **按键 → 按键字符和快捷键**，点最后一个 **宠物** 标签；换成测试主题 `fx-above`（拖过位置：`pet_spots`），再进宠物标签，把 **轻点** 设成「表情」；点 **宠物位置恢复默认**。
- **预期**：主题没有宠物时三行（轻点、双击、划一下）是灰的，卡片上写「当前主题没有宠物：换成带宠物的主题后才用得上」。有宠物时三行能选，选项是「不做什么」和宠物能跑的命令（同 Android 的 `pet_stores::offered`）；轻点设成表情后标签写「宠物 · 设了 1 个」，键盘上点宠物打开表情面板；这一步不进撤销（同 Android）。宠物位置恢复默认后写「宠物回到主题定的位置了」，按钮变灰；没拖过时按钮本来就是灰的。全部恢复默认也清掉手势（新版本设的留着）。
- **iOS**：testPetCard（步骤 64-pet-card）；不进撤销、新版本的不改由 board 的 `swipe_editor_tests::the_pets_card_sets_a_gesture_with_no_step_and_never_over_a_newer_one` 断言，清位置由 `pet_door::tests::dragged_places_are_forgotten_but_a_newer_versions_kept`。

### MN-79 [P2] 鸿蒙：按着键时收起键盘，再弹出后点宠物照样做设的事
- **前提**：鸿蒙，B0；`pet_actions` 的 **轻点** 设成「全选」（同 MN-68）；选用 `uat-pet.theme`（同 MN-67，宠物在键区右上角，盖着键）。
- **操作**：框里打 hello；按住一个字母键不放，用返回手势收起键盘，再抬手；点框重新弹出键盘，点宠物，再打 x。
- **预期**：点宠物全选了框里的字（打 x 后框里只有 x），不是打出宠物盖着的那个键；收起时没收到的抬手不留到下一次。
- **鸿蒙**：手工照做（手工造不出收起时丢掉的抬手就记 Skip）；收起时清掉按着的键由 `ffi-ohos` 的 `pet` 测试 `a_finger_never_told_up_as_the_keyboard_went_down_holds_no_touch_after` 断言。

### MN-100 [P0] 鸿蒙：提示从键盘上沿出来，不盖候选栏，点一下收起，没人管自己走
- **前提**：鸿蒙，B0。
- **操作**：打 hello 按回车，工具栏 → 文本编辑 → 全选 → 复制，看提示，不碰它等 3 秒；打 shi，长按第二个候选选 **固定首位**，马上点一下提示（不点 **撤销**）；再固定一次第二个，点 **撤销** 左边那条细线。
- **预期**：「已复制」在键盘上方，不盖栏，3 秒后没了；点一下提示马上收起，固定的照样在第一个；点细线和点 **撤销** 一样，候选换回原来的先后。系统字号调到最大、没有语音包时点麦克风：提示折成两行，**去导入** 整个在屏里，点得到。

### MN-102 [P1] 鸿蒙：气泡、长按框、菜单的出现和消失
- **前提**：鸿蒙，B0；**按键时弹出显示字符** 开。
- **操作**：长按 q，看弹出的字怎么出来，松手；⌫ 上滑到编辑菜单看一眼。选用写了 `<style select="preview" appear="rise 100ms" transition="100ms ease-out"/>`、`<style select="popup" appear="scale 100ms" transition="100ms ease-out"/>` 的主题，慢慢点几个字母、再很快地打一串，长按 q。关掉 **键盘动效** 再长按；打开 **禁用动画** 再长按。
- **预期**：内置主题：长按框和菜单从键的中间由 90% 淡入放大，100 ms，松手直接消失；气泡直接出来、直接消失。那个主题：慢打时气泡从下面 12 vp 淡入升起、松手淡出，长按框从 60% 放大、淡出；快打时气泡不播，下一个键的气泡从不等上一个。键盘动效关掉后和内置主题一样；禁用动画（或系统移除动画）后都直接出来、直接消失。读屏开着时消失不淡出。
- **鸿蒙**：harness `KeysHarness/aBubbleRisesInAndFadesOutAndNeverWaitsForTheLast`、`aLongPressGrowsOutOfItsKeyAndStillnessTakesItAtOnce`；规则由 board 的 `popup_motion::tests` 断言。

### MN-103 [P1] iPhone：气泡、长按框、菜单的出现和消失
- **前提**：iOS，B0；其余同 MN-102。
- **操作**：同 MN-102；**禁用动画** 之外再试系统的「减弱动态效果」。
- **预期**：同 MN-102。
- **iOS**：MotionHarnessTests.testABubbleRisesInFadesOutAndNeverWaitsForTheLast、testALongPressGrowsOutOfItsKeyAndStillnessTakesItAtOnce。

### MN-104 [P1] iPhone：单手换边时键盘滑过去
- **前提**：iOS，B0。
- **操作**：⋯ → **单手模式**；点箭头换到另一边，再马上点回来；点斜箭头退出。单手时转横屏再转回来；打开 **禁用动画** 再换一次边。
- **预期**：按键、滑动列和候选栏里的内容一起滑到另一边（150 ms），中途换回来时从当时的位置接着走；退出时从那一边展开到整个宽度。转屏、换框时直接到位；禁用动画或「减弱动态效果」时也直接到位。
- **iOS**：MotionHarnessTests.testTheOneHandedKeysSlideOverAndWidenBack；时长和方式由 `ffi-ios` 的 `style_door::tests` 断言。

### MN-105 [P1] iPhone：开面板时宠物藏起来；打字扫到、两根手指、按键抢先
- **前提**：iOS，B0；测试主题 `fx-above`，宠物轻点设成「全选」以外能看出来的命令（如「表情」），双击设成「撤销」。
- **操作**：打开剪贴板、文本编辑、⋯、表情，各关一次。打字母后马上点宠物；点一下宠物马上按一个字母；两根手指按着宠物再松开；长按宠物拿起来，再拖到另一头。
- **预期**：面板开着时宠物不在，回到键盘后从待机第一帧开始。手指离开按键、候选栏 300 ms 内点宠物不算。点了宠物接着按键，先做轻点的命令再打字母，不做两次。两根手指按着什么都不做，拿起来的放回原处。拿起时重振一下，到一头吸住时轻振一下（开着振动和完全访问时）。
- **iOS**：MotionHarnessTests.testThePetIsAwayWhileAPanelIsOpen、testAKeyRunsThePetsWaitingTapFirst；不算的 300 ms 由 `pet_door::tests::typing_keeps_it_quiet_and_runs_the_tap_that_waits` 断言；两根手指和振动手工。

### MN-101 [P0] 鸿蒙：站在「发送」上的宠物，透明的地方点到的是 App
- **前提**：鸿蒙，B0；选用只画了右下四分之一的 `size="64dp"` 站上面的宠物主题；输入测试台「聊天」页。
- **操作**：点 `chat_clear`，打「好」；把宠物拖到透明的角盖着「发送」，点那个角；再拖到画出来的地方盖着「发送」，打「好」，点它。
- **预期**：点透明的角，测试台记一次 `send`，键盘不收；点画出来的地方不记 `send`。变淡时点到 App 见 MN-70。
