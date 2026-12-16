# 05 工具栏、文本编辑、剪贴板、状态面板、单手与悬浮键盘、计算结果

区域代号 `TB`。

### TB-01 [P0] 没打字时是工具栏，打字时是候选
- **前提**：B0。
- **操作**：看键盘上方的栏；点 n；再在 ⌫ 上点一下删掉。
- **预期**：开始是工具栏（左边 >，右边笑脸、⌄）；打 n 时变成候选；删掉后变回工具栏。
- **JVM**：`BarUatTest.toolbarWhenIdleCandidatesWhileTyping`（假候选事件；图）；设备上不跑，引擎到栏的整条链由 KB-01 看。

### TB-02 [P1] 展开工具栏
- **前提**：B0；工具栏是收起的（别的测试留下展开的，先点最左边的 **<** 收起）。
- **操作**：点工具栏最左边的 **>**；再点 **<** 收起；横屏再展开、收起一次。
- **预期**：依次出现撤销、重做、文本编辑（光标图标）、剪贴板、…。整条栏分成一样宽的格子（竖屏手机约十格）：最左的 **<** 占第一格，右边的表情、手写、语音、收起占最后几格，工具栏的按钮和 … 从 **<** 后面一格挨一格排；竖屏默认正好排满，没有空隙；横屏格子多，工具栏用不完的格子空在 … 后面：工具栏和 … 靠左、右边的按钮靠右，中间空着（有意的，两手分开按）。展开、收起时最左的菜单键和右边的按钮不挪、不变宽（竖屏、横屏都是）。
- **JVM**：`ToolbarUatTest.expandingTheToolbar`（展开工具栏出现各按钮，再点收回）、`ToolbarSpacingUatTest.theBarsButtonsAreInSlotsOfOneWidthOpenOrShut`（收起、展开时栏上的按钮都在一样宽的格子里，竖屏十格排满，菜单键和右边的位置、宽度收起展开都一样）、`theBarsEndsStayAsTheToolbarOpensLandscape`（横屏）、`ToolbarConfigTest.theBarIsSplitIntoEqualSlotsTheToolbarsOverflowInMore`（ime-core：格子数、格宽）；设备上不跑。

### TB-03 [P1] 撤销和重做
- **前提**：B0，打出「你好」。
- **操作**：展开工具栏，点撤销；再点重做。
- **预期**：撤销后「你好」消失（或回到上一步的样子）；重做后「你好」回来。
- **JVM**：`ToolbarUatTest.undoAndRedo`（撤销、重做按 Ctrl+Z / Ctrl+Y 改回输入框）；设备上不跑。

### TB-04 [P0] ⌄ 收起键盘
- **前提**：B0。
- **操作**：点工具栏右边的 **⌄**。
- **预期**：键盘收起；再点「普通文本」框键盘又出来。
- **JVM**：`ToolbarUatTest.theHideButtonPutsTheKeyboardAway`（点 ⌄ 请求收起一次，再点框键盘回来）；设备上不跑。

### TB-05 [P0] 候选栏展开成表格
- **前提**：B0，点 s h i。
- **操作**：点候选栏右边的 **⌄**；在表格里往上滑；点其中一个字。
- **预期**：所有候选以表格显示并能上下翻；点的那个字上屏，表格关掉。
- **JVM**：`BarUatTest.expandedCandidatesGridSelects`（网格、点一格是 select、引擎清空后表格走；图）；设备上不跑。

### TB-06 [P1] 文本编辑面板移动光标和选择
- **前提**：B0，点「长文本」框，光标在末尾。
- **操作**：展开工具栏，点光标图标；点 **|<**；点 **选择**，再点 → 三次；点 **复制**；点 **>|**；点 **粘贴**。
- **预期**：|< 把光标移到开头；选择打开后 → 扩大选区，选中开头 3 个字「今天天」；复制后选择自动关掉，>| 只移动光标到末尾（不扩大选区），粘贴插在光标处：「长文本」原文不变，末尾多了「今天天」。
- **JVM**：`ToolbarUatTest.editingPanelMovesAndSelects`（编辑面板方向、行首行尾移光标，选择后带选中）；设备上不跑。

### TB-07 [P1] 文本编辑面板的全选、剪切、退格、返回
- **前提**：B0，「普通文本」框里有「你好」，打开文本编辑面板。
- **操作**：点 **全选**，点 **剪切**；点左上角 **←**。
- **预期**：全选选中「你好」；剪切后框里为空；← 回到字母键盘。
- **JVM**：`ToolbarUatTest.editingPanelSelectAllCutBack`（全选、剪切后框空，返回回到键盘）；设备上不跑。

### TB-08 [P0] 剪贴板：复制过的内容可以点一下粘贴
- **前提**：B0，「长文本」框里长按选中「公园」并用系统菜单复制。
- **操作**：点「普通文本」框，展开工具栏，点剪贴板图标，点「公园」那一条。
- **预期**：剪贴板面板里最上面是「公园」；点了以后「普通文本」框里是「公园」，面板自动收起，回到键盘。
- **JVM**：`BarUatTest.clipboardEntryPastes`（系统剪贴板 → Room → 面板最上一条 → 上屏、回到键盘；图）；设备上留作冒烟（真应用里复制、粘贴到网页框）。

### TB-09 [P0] 剪贴板提示：刚复制的内容显示在栏上
- **前提**：B0，在「长文本」里复制「散步」。
- **操作**：30 秒内点「普通文本」框，看工具栏；点栏上的「散步」。
- **预期**：工具栏上直接显示「散步」；点了以后框里是「散步」。
- **JVM**：`ToolbarUatTest.justCopiedOnTheBar`（复制后候选栏出现刚复制的内容，点一下上屏）；设备上不跑。

### TB-40 [P2] 剪贴板提示 30 秒后消失
- **前提**：B0，在「长文本」里复制「散步」。
- **操作**：马上点「普通文本」框，看工具栏；等到复制后 30 秒以上再看。
- **预期**：先是工具栏上显示「散步」；复制超过 30 秒后提示消失。
- **JVM**：`ToolbarUatTest.justCopiedGoneAfterThirtySeconds`（刚复制的提示 30 秒后从候选栏消失）；设备上不跑。

### TB-09a [P1] 剪贴板提示：长按打开切词，返回和上屏都回到键盘
- **前提**：B0，设备是 Android 13 或更新（看打点的那一步）；在「长文本」里复制「发到 li@x.com 看看」。
- **操作**：30 秒内点「普通文本」框，长按栏上的「发到 li@x.com…」；点左上角的返回；再复制一次同样的字，回框里长按栏上的提示，点「li」再点栏上的 **上屏**。再按 PR-08 的前提把标为敏感的「mima1234」放上剪贴板，回框里长按栏上那串点，按住一会儿再松手。开读屏，再复制一次「发到 li@x.com 看看」，摸栏上的提示看它的操作。
- **预期**：长按打开这一条的切词（和面板里长按 → 切词一样），栏上提示收起；左上角返回读「返回键盘」，点了回到键盘（不是剪贴板列表），提示不再出来；上屏的是 `li`，回到键盘。打点的那条长按不打开切词（切开就能看到密码），按住再松手和点一下一样粘贴。读屏时提示的长按操作叫「切词」，打点的那条没有这个操作。
- **JVM**：`ClipboardSplitUatTest.theBarsSuggestionHeldIsSplitAndGoesBackToTheKeys`（长按开切词、提示收起、返回读「返回键盘」并回到键盘、上屏回到键盘、读屏动作名「切词」）、`ClipboardSplitUatTest.theBarsSuggestionOfDotsIsNotSplit`（打点的不能长按、没有「切词」操作）；设备上不跑。

### TB-10 [P1] 收藏的条目不被自动清掉
- **前提**：B0-设置，**剪贴板与表情 → 剪贴板历史记录上限** 设为 3（或最小值）；回到测试页打开 `fields.html#clips`（「短词1」到「短词5」五个预先填好的框：公园、今天、天气、我们、一起），在「短词1」里用文本编辑面板的 **全选**、**复制** 复制「公园」。
- **操作**：打开剪贴板面板，长按「公园」选 **收藏**；再依次在「短词2」到「短词5」里用文本编辑面板 **全选**、**复制**；打开剪贴板面板，看最近和收藏两页。
- **预期**：收藏页里「公园」还在；最近页只保留最近的几条（不超过上限，收藏不算），最近里那份「公园」按上限清掉。
- **JVM**：`ToolbarUatTest.aFavoriteOutlivesTheLimit`（收藏的超过条数上限也留着，最近里的照上限清）；设备上不跑。

### TB-11 [P1] 剪贴板条目编辑、删除
- **前提**：B0，复制「公园」。
- **操作**：打开剪贴板面板，长按「公园」选 **编辑**，改成「公园门口」保存；再长按它选 **删除**。
- **预期**：编辑后条目显示「公园门口」；删除后这一条消失。
- **JVM**：`ToolbarUatTest.editingAndDeletingAnEntry`（编辑条目打开编辑页带原文，删除后列表里没了）；设备上不跑。

### TB-33 [P1] 清空最近：确认、撤销，收藏不动
- **前提**：B0，复制「公园」并收藏，再复制「散步」。
- **操作**：打开剪贴板面板，点右上角垃圾桶；确认后点键盘上方提示里的 **撤销**；再点垃圾桶确认一次；点 **收藏** 标签。
- **预期**：问「要删除全部最近条目吗？收藏不受影响」，删后键盘上方提示「已删除 2 项」，点 **撤销** 两条回来；第二次删后最近页空了；收藏页「公园」还在，收藏页没有垃圾桶。
- **JVM**：`ToolbarUatTest.clearingRecentAskedUndoneFavoritesStay`（清空先问，撤销回来；再清空只清最近，收藏页还有、没有垃圾桶）；设备上不跑。

### TB-13 [P1] 复制的链接去掉跟踪参数
- **前提**：B0，点「链接」框（预先填好 `https://example.com/a?id=1&utm_source=x`），用文本编辑面板的 **全选**、**复制** 复制它。
- **操作**：打开剪贴板面板看这一条；在「普通文本」框里用系统的粘贴（长按框选"粘贴"）。
- **预期**：剪贴板面板里是 `https://example.com/a?id=1`（没有 utm_source）；系统粘贴出来的仍是原样带 utm_source 的。
- **JVM**：`ClipboardUatTest.aCopiedLinkLosesItsTrackingParameters`（历史里是去掉 utm_source 的，系统剪贴板仍是原样）；设备上不跑。
- **iOS**：复制后打开剪贴板面板，收进最近的是去掉 utm_source 的（`ffi-ios` 的 `clear_urls_door` 单测；没有 XCTest，手动照做）。

### TB-14 [P1] 关掉剪贴板历史后不再记录
- **前提**：B0-设置，**剪贴板与表情 → 记录剪贴板历史** 关掉。
- **操作**：回测试页，在「长文本」里复制「公园」；打开剪贴板面板。
- **预期**：面板里没有「公园」。
- **JVM**：`ClipboardUatTest.historyOffKeepsNothing`（关掉记录后复制的「公园」不在历史里）；设备上不跑。

### TB-15 [P0] 状态面板切换简繁
- **前提**：B0。
- **操作**：展开工具栏，点 **…**，点 **简 / 繁** 切到繁体；回到键盘打 g u o j i a 空格。
- **预期**：框里是「國家」。（测完再切回简体。）
- **JVM**：`BarUatTest.theStatusPanelTurnsTraditionalOn`（真宿主的状态面板：简繁那格切换；打 guojia 出「國家」在 :lib:ime-eval:uatTest `StatusPanelHostUatTest`）；设备上不跑。

### TB-16 [P1] 状态面板切换中英文标点
- **前提**：B0。
- **操作**：在状态面板把 **中文标点** 切成英文标点；回到键盘点底排的 **，**。
- **预期**：框里是半角「,」。
- **JVM**：`BarUatTest.theStatusPanelTurnsEnglishPunctuationOn`（标点那格切换；打「,」上屏半角在 `StatusPanelHostUatTest`）；设备上不跑。

### TB-17 [P1] 状态面板切换全角
- **前提**：B0。
- **操作**：在状态面板把 **半角** 切成全角；回键盘向上滑 q 打 1。
- **预期**：框里是全角「１」。切到英文再打 1，还是半角「1」。
- **JVM**：`BarUatTest.theStatusPanelTurnsFullWidthOn`（全角那格切换；「1」上屏「１」、英文里也全角在 `StatusPanelHostUatTest`）；设备上不跑。

### TB-18 [P1] 状态面板的设置入口
- **前提**：B0，打开状态面板。
- **操作**：分别点 **主题**、**输入法设置**、**按键**、右上角齿轮（每次点完返回测试页再打开状态面板）。
- **预期**：分别打开"外观"、拼音的设置页、"按键"、设置首页。
- **JVM**：`ToolbarUatTest.theStatusAreasWaysIntoTheSettings`（状态区各入口打开对应设置页）；设备上不跑。

### TB-19 [P1] 英文里状态面板没有简繁、标点、全角
- **前提**：B0，切到英文。
- **操作**：打开状态面板。
- **预期**：没有简 / 繁、中文标点、半角 / 全角这三项。
- **JVM**：`BarUatTest.englishsStatusPanelHasNoChineseToggles`（英文的状态面板没有简繁、标点、全角）；设备上不跑。

## 单手、悬浮键盘

### TB-20 [P1] 单手模式缩到一边，换边、退出单手模式
- **前提**：B0（竖屏）。
- **操作**：在工具栏 **⋯** 里点 **单手模式**；点旁边空白里的箭头；再点斜箭头。
- **预期**：键盘连同工具栏缩到屏幕宽度约八成，靠右；空出的左边有箭头和斜箭头两个按钮；点箭头后键盘换到左边，按钮到右边；斜箭头读「退出单手模式」，点了恢复全宽；再在 ⋯ 里点 **单手模式**，键盘回到左边。单手时点 n i h a o 空格，框里是「你好」。打着拼音时开、关单手，拼音和候选都还在，键盘只是滑过去。设置页 **竖屏键盘样式** 跟着变单手、普通，**横屏键盘样式** 不变。
- **JVM**：`ToolbarUatTest.oneHandedToASideAcrossAndBack`（单手模式靠一边、换边、退出）、`KeyboardStyleUatTest.normalAndOneHandedSlideTheSameView`（普通 ↔ 单手不重建、拼音不结束、只写竖屏那项）；设备上不跑。

### TB-21 [P1] 单手时符号、表情面板和剪贴板也是同样宽
- **前提**：B0，按 TB-20 开着单手模式（靠右）。
- **操作**：依次打开符号面板、表情面板、剪贴板。
- **预期**：每个面板都和键盘一样宽、一样靠右。
- **JVM**：`ToolbarUatTest.oneHandedPanelsAsNarrow`（单手时剪贴板等面板一样窄）；设备上不跑。

### TB-22 [P1] 悬浮键盘：浮在应用上，拖到哪停在哪
- **前提**：B0（竖屏）。
- **操作**：在工具栏 **⋯** 里点 **悬浮键盘**；按住键盘最下面的拖动条往屏幕上半部分拖，松手；点键盘外露出来的「句子」框；再按住 a 键不松手。
- **预期**：键盘变小（约屏幕宽度七成）、带阴影、四角跟按键一样圆（角上的按键不被切掉），字母和下面的数字不挨在一起（y 和 6 分得开），工具栏分成一样宽的格子（比停靠时窄一点，图标和平常一样大），右边的表情、手写、语音、收起都在；展开时工具栏的按钮排在中间的格子里，⋯ 跟在后面看得到，放不下的不左右滑，收进 ⋯ 的面板（见 TB-68），展开、收起时菜单键和右边的按钮不挪、不变宽，最下面是一条窄的拖动条（中间一根短横条，右边往下到底的箭头，左边调大小的斜双箭头），浮在页面上，页面不被顶起；拖到哪里就停在哪里；点键盘外的「句子」框照常把焦点移过去；按住 a 时放大的"a"出现在手指正上方（跟着拖动后的键盘，没有错位）。
- **JVM**：`FloatingUatTest.theToolbarsOverflowIsInMoresPanelFloatingAndResizedToTheLeast`（悬浮和调到最小 260 dp 时栏上的按钮都在格子里，展开时工具栏的按钮按顺序、⋯ 在最后，放不下的排在 ⋯ 面板最前面）、`BarUatTest.candidateTextSizeChangesBarNotKeys`（28sp 时格子里放一个工具栏按钮和 ⋯，其余从 ⋯ 面板打开）、`FloatingUatTest.theBarsEndsAreAllThereAndStayFloatingAndResizedToTheLeast`（悬浮和调到最小时菜单键和右边的按钮收起展开不动）；设备上照跑（看样子、拖动和长按气泡）。

### TB-23 [P1] 悬浮键盘下次打开还在原处；竖屏、横屏各停各的
- **前提**：B0，按 TB-22 开着悬浮键盘并拖到屏幕左上角附近。
- **操作**：点系统返回收起键盘，再点「普通文本」框；把设备转成横屏（横屏键盘样式没设过，横过来停在底部：在 ⋯ 里再点 **悬浮键盘**），把横屏的悬浮键盘拖到右上角；转回竖屏，再转成横屏。
- **预期**：重新弹出后还在左上角；横屏第一次悬浮时在升级前（0.6.0）最后停的地方，没有就在底部中间，不跟着竖屏的左上角；拖到右上角后，转回竖屏还是悬浮、在左上角，再转成横屏在右上角（竖屏、横屏的样式、位置和大小各记各的）。
- **JVM**：`FloatingUatTest.leftInACornerItIsThereNextTimeAndAfterARotation`（拖到左上角，再弹出还在原处；横屏没放过时在底部，拖到右上角后竖屏还在左上角、横屏在右上角）、`FloatingStoreTest`（没存过时竖横都读 0.6.0 的位置）；设备上留作冒烟：Robolectric 转屏不重排已显示的键盘，真转屏只在设备上看。

### TB-24 [P1] 悬浮键盘放回底部
- **前提**：B0，按 TB-22 开着悬浮键盘。
- **操作**：点横条右边往下到底的箭头。系统语言换成从右到左的（阿拉伯语、希伯来语）再开悬浮键盘，看横条两端。
- **预期**：键盘回到屏幕底部、全宽，页面又被顶起；工具栏 **⋯** 里 **悬浮键盘** 是关着的。从右到左的语言下，放回底部的按钮仍在横条右端，调大小按钮在左端，两个不叠在一起。
- **JVM**：`FloatingUatTest.theDockButtonPutsItBack`（点往下的箭头后悬浮键盘关掉，键盘回到底部全宽）、`FloatingHandleTest.rightToLeftTheDockButtonStaysAtTheRightEnd`（从右到左排：放回底部的按钮贴右端，调大小按钮贴左端）；设备上不跑。

### TB-65 [P1] 工具栏的单手、悬浮按钮按当时的方向亮灭
- **前提**：B0-横屏（横屏样式没设过、分体）；按 TB-42 把 **悬浮键盘**、**单手模式** 放到工具栏上。
- **操作**：展开工具栏看两个按钮；点 **单手模式**，再看；点回来，点 **悬浮键盘**，再看；转到竖屏看。
- **预期**：分体时有单手模式按钮（不亮），点了亮起；悬浮时悬浮按钮亮起、没有单手按钮；竖屏（普通）两个都不亮。
- **JVM**：`KeyboardStyleUatTest.theBarsOneHandedWhereSplitNotWhereFloating`（横屏分体时工具栏有单手，悬浮时有悬浮、没有单手）、`KeyboardStyleUatTest.fromTheBarTheFocusIsOnTheNewViewsOneHandedButton`（分体时点工具栏的单手：重建后按钮读已开，读屏焦点在新视图的单手按钮上；点回分体也是）；设备上不跑。

## 计算结果

### TB-25 [P1] 打算式和等号，栏上点结果
- **前提**：B0，点地球键切到英文。
- **操作**：点 **123**，依次点 1 2 * 3 . 5 =；点栏上的"= 42"。
- **预期**：打完 = 后栏上显示"= 42"；点它后框里是「12*3.5=42」。
- **JVM**：`ToolbarUatTest.aSumsResultOnTheBar`（打算式候选栏出结果，点了上屏）；设备上不跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testCalculation（框里预先有 12*3，符号面板点 =，栏上「= 36」，点了框里是 12*3=36）；`ffi-ios` 的 `offers_door` 单测。

### TB-26 [P1] 结果替换整个算式
- **前提**：B0-设置，打开 **通用输入 → 点算式结果时替换整个算式**，回测试页切到英文。
- **操作**：在数字键盘上打 1 + 2 * 2 =；点栏上的"= 5"。
- **预期**：框里是「5」。
- **JVM**：`KeyboardFieldsUatTest.theResultReplacesTheWholeSum`（结果换掉整个算式）；设备上不跑。

### TB-28 [P2] 文本编辑面板：没选中时复制，光标不动，「选择」不变
- **前提**：B0，点「长文本」框，光标在末尾。
- **操作**：展开工具栏，点光标图标；点 **|<**；点 **选择**（打开，但不移动，没有选区）；点 **复制**；点 →。
- **预期**：复制后提示「没有内容可以复制」，光标还在开头、没有选区，**选择** 仍是打开的；→ 选中第一个字。（裸 Home/End 键只在不接受文字编辑的原始按键输入框里用到，测试页做不出这种框，不测。）
- **JVM**：`ToolbarUatTest.copyingNothingLeavesTheCursor`（没选中时复制不动光标，「选择」保持打开）；设备上不跑。

### TB-29 [P1] 有候选时长按 ⌄ 收起键盘
- **前提**：B0，点「普通文本」框。
- **操作**：打 `ni`（候选栏出现，右边是展开候选的 ⌄）；长按这个 ⌄。再点框调出键盘，打 `ni` 选「你」上屏，联想出现时点一下 ⌄；收起表格后再长按 ⌄。
- **预期**：两次长按都让键盘收起，没有展开候选表格；联想时点一下 ⌄ 照常展开联想表格。（点一下 ⌄ 仍是展开候选，见 TB-05 一类用例；docs/keyboard.md 写的在 ⌄ 上往下滑也收起，由人顺手试一下。）
- **JVM**：`ToolbarUatTest.holdingTheCandidatesExpandButtonHides`（有候选时长按 ⌄ 请求收起、不开表格；联想时点 ⌄ 展开、收起后再长按又收起）；设备上不跑。

### TB-30 [P2] 复制、剪切后有提示
- **前提**：B0，点「长文本」框。
- **操作**：展开工具栏，点光标图标；点 **全选**，点 **复制**；再点 **全选**，点 **剪切**；框空了、没有选区时再点 **复制**。
- **预期**：复制后键盘上方短暂出现「已复制」，剪切后出现「已剪切」。（仅说明行为，手上做不出：点 全选 后编辑器还没报告选区时，面板上还是 全选、没有 剪切；这时点复制也提示「已复制」，选区按编辑器的留着。）最后没选中任何字时点复制提示「没有内容可以复制」，剪贴板不变（没有选区时面板上没有剪切）。（提示在键盘里，不是系统的 Toast：没开通知权限时系统不显示输入法的 Toast。隐藏字的密码框不在这里测，那里不提示由单元测试 copyIsSaid 管；显示字的密码框测试页做不出来。）
- **JVM**：`ToolbarUatTest.copyAndCutSaidNothingToCopySaid`（复制、剪切有提示，没东西可复制时说没有）、`EditingLagUatTest.copyWithTheSelectionReportLagging`（选区还没报告时复制照样提示、没有剪切）；设备上不跑。

### TB-31 [P1] 关掉"粘贴后回到键盘"：粘贴后留在剪贴板面板
- **前提**：B0-设置，**剪贴板与表情** 里关掉 **粘贴后回到键盘**；在「长文本」框里长按选中「公园」并用系统菜单复制。
- **操作**：点「普通文本」框，展开工具栏，点剪贴板图标，点「公园」那一条；再点一次「公园」。
- **预期**：第一次点后框里是「公园」，剪贴板面板仍在、没回到键盘；第二次点后框里是「公园公园」。（开着时的行为见 TB-08。）
- **JVM**：`ToolbarUatTest.pasteStaysInTheClipboardWhenSoSet`（设了粘贴后留在剪贴板，粘贴后面板还在）；设备上不跑。

### TB-32 [P2] 主题的按键圆角选"直角"：悬浮键盘四角也是直角
- **前提**：B0-设置；"下载"里有 `square.theme`，从仓库的测试主题做：解开 `web/theme-maker/test/testdata/from-app.theme`，把 `from-app.json` 里的 `name` 和所有文件名里的 `from-app` 都换成新名字（json 里对文件的引用一起换；两个主题有同名文件时后导入的被拒），json 也改成 `<新名字>.json`，按下面改字段，再把这些文件放在 zip 顶层打包成 `<新名字>.theme`（例如 `python3 -c` 里用 `zipfile` 读改写，和 `uat/scripts/14-settings.py` 的 `push_theme` 一样）；`keys.radiusDp` 改成 0。App 里 **主题 → 新增主题** 导入它并用上（App 里不做、不编辑主题）。
- **操作**：点「普通文本」框，在工具栏 **⋯** 里点 **悬浮键盘**。（平面键、横屏的四角是 TB-53，手工跑。）
- **预期**：悬浮键盘的四角是直角（左上角的像素就是横条的颜色）；按键圆角是默认的"圆角"时（TB-22）是圆角。
- **JVM**：`FloatingUatTest.squareKeysASquareFloatingKeyboard`（默认圆角时悬浮键盘裁成圆角，直角时圆角为 0：卡片外框和画出的键盘背景都查）；设备上不跑。

### TB-53 [P2] 平面键时悬浮键盘竖屏、横屏的四角
- **前提**：B0-设置，**外观 → 大小与样式 → 按键样式** 里 **按键边框** 选「无边框」（键平铺）。
- **操作**：点「普通文本」框，在工具栏 **⋯** 里点 **悬浮键盘**，看四角；转成横屏，在 ⋯ 里再点 **悬浮键盘**（横屏的样式另记），再看；看完 **按键边框** 改回「跟随主题」。
- **预期**：竖屏、横屏时键盘背景的四角都和外框一样圆（背景不露出外框的角）。
- 真机或模拟器上手工跑（看图；keyboard-scene `FloatingKeyboardCornerTest` 在 `:lib:keyboard-scene:check` 里查同一件事，`uat.py jvm` 不记录），不在自动跑里。

### TB-34 [P1] 悬浮键盘拖到底边：出现落点框，松手放回底部，再悬浮回到原处
- **前提**：B0，按 TB-22 开着悬浮键盘并拖到屏幕中间。
- **操作**：按住拖动条一路往下拖到屏幕底边（不松手），截图；往上拖回约 100dp 再松手。把键盘拖到屏幕左上方，记下位置（截图）；按住拖动条拖到底边，落点框出现时松手；在 **⋯** 里再点 **悬浮键盘**（截图）。
- **预期**：拖到最低处（键盘停在导航栏上方，不压住导航栏），键盘正下方出现一条整屏宽的半透明强调色框（截图）：手势导航时框在导航栏那一条里（盖着收起、切换输入法按钮）；三键导航栏在底部时框在导航栏上方另占一条，不压在返回、主页、最近任务按钮上（那里的半透明底会把框盖住）；没有导航栏、横屏手机的三键导航栏在侧边时，底下留出框那么高的一条；往回拖时框消失，松手后仍是悬浮键盘。在框出现时松手，键盘放回底部（全宽，不再悬浮）；再悬浮时键盘回到左上方原来的位置（和那张截图一样），不是拖到底边的位置。
- **JVM**：`FloatingUatTest.theDockingZoneShownAndDroppedIn`（拖到底边出现落点框，拖回松手仍悬浮；在框里松手放回底部，再悬浮回到左上原处）、`FloatingUatTest.aboveAButtonBarTheMarkKeepsABandOfItsOwn`（三键导航：框在导航栏上方、紧贴键盘）；设备上不跑。

### TB-371 [P1] 横屏悬浮键盘能拖到导航栏上方，落点框不另占一条
- **前提**：B0，系统用手势导航，横屏，按 TB-22 开着悬浮键盘。
- **操作**：按住拖动条一路往下拖到屏幕底边（不松手），截图；往上拖到屏幕中间再松手。再把系统换成三键导航（模拟器上 `adb shell cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.threebutton`，换回手势是 `…navbar.gestural`），同样拖到底边截图、拖回松手。
- **预期**：手势导航时键盘一直跟到导航栏那一条（底下收起、切换输入法按钮那么高）的上沿才停，不是停在离底边约五分之一屏高的地方（1080 高的屏上不是 858 px 就停）；落点框出现在键盘下方、导航栏那一条里（截图）；松手后仍是悬浮键盘。竖屏手势导航一样。三键导航时框在导航栏上方另占一条、紧贴键盘，不进导航栏（见 TB-34）；键盘底边是窗口高减去导航栏和框。鸿蒙同一条规则（`floating::room`，系统那一行按手势导航算）。
- **JVM**：`FloatingUatTest.turnedItGoesDownToTheGestureBarsFrameAndTheMarkGoesOverTheFrame`（横屏、手势导航：最低处键盘底边在导航栏那一条上沿，落点框紧贴在它下面、不出屏幕）；`FloatingUatTest.aboveAButtonBarTheMarkKeepsABandOfItsOwn`（三键）；规则见 board `floating_room` 测试。两条 JVM 测试自己设导航栏的 inset，证明不了真窗口这样报：设备上手工照做，手势、三键各一次（youmo 模拟器横屏）。

### TB-36 [P1] 悬浮键盘拖进底边时多按一根手指：不放回
- **前提**：B0，按 TB-22 开着悬浮键盘并拖到屏幕左上方，记下位置（截图）。要能多点触摸的设备（真机或模拟器）。
- **操作**：按住拖动条拖到底边，落点框出现时按下第二根手指，然后两指都松开（截图）。
- **预期**：不放回底部，仍悬浮，停在拖到的最低处（落点框上方），不跳回左上方。
- **JVM**：`FloatingUatTest.aSecondFingerInTheZoneKeepsItFloating`（在落点框里按下第二根手指再松开，不放回，停在最低处）；设备上不跑。

### TB-35 [P2] 悬浮键盘拖动条可以放在上面
- **前提**：B0，开着悬浮键盘。
- **操作**：设置 → 外观里把 **悬浮键盘拖动条** 改成"上面"；回测试页点「句子」框；按住顶上的拖动条往上拖一点（键盘停在底部，只能往上拖）。
- **预期**：拖动条在键盘最上面（工具栏上方）；拖得动，键盘跟着往上走。
- **JVM**：`FloatingUatTest.theHandleOnTop`（拖动条放上面时在键盘上方，往上拖键盘跟着走）；设备上不跑。

### TB-91 [P1] 悬浮条在上面时，栏上滑得偏上一点不拖动键盘；点一下悬浮条键盘不动
- **前提**：B0，开着悬浮键盘，设置 → 外观里 **悬浮键盘拖动条** 是"上面"。
- **操作**：点「句子」框；在顶上拖动条贴着工具栏的下沿（约 6 dp 宽的一窄条）按下往左划；在拖动条中间点一下；在拖动条中间按住，先只挪一丁点，再往左上拖一段。
- **预期**：贴着工具栏那一窄条按下去划，键盘不动（贴着工具栏这一窄条不从这里开始拖，两头的按钮照常：在两头按钮的下沿点，放回底部、调大小照样管用）；点一下键盘不动；拖动时挪一丁点（系统的防抖距离以内）键盘不动，再拖出去键盘跟着手指走（按下的地方一直在手指底下），往左、往上都拖得动。拖动条在下面时整条照旧都能拖。
- **JVM**：`FloatingHandleTest.onlyADragPastTheSlopMovesItAndOnTopTheBarsEdgeIsLeftAlone`（点一下、防抖距离以内不拖；过了以后从按下处跟着走；在上面时贴工具栏的一窄条按下不拖，两头按钮的下沿照样放回底部、调大小，其余照拖，横着也拖；在下面时下沿照拖；停靠在上面时贴工具栏的一窄条按住不放出键盘，拖动条其余地方照常）；设备上不跑。

### TB-92 [P1] 工具栏放上全角、中英文标点，图跟着开关变
- **前提**：B0；**设置 → 按键 → 工具栏按钮** 里有 **全角**、**中英文标点** 两行、默认不勾；勾上两个，并取消勾选 **撤销**、**重做**（窄屏上栏放不下时多出的按钮排进 **⋯** 面板）。
- **操作**：在「普通文本」框用拼音展开工具栏（截图）；点 **全角**（半角时的那个图），打 1 2 3；再点一次 **全角** 回到半角；点 **中英文标点**，打 `,`；再打开 **⋯** 面板看全角、中文标点两格（截图）；切到英文再展开工具栏。
- **预期**：拼音里两个按钮在展开的工具栏里，半角时是半角的图、读屏念「半角」，中文标点时是中文标点的图、念「中文标点」；点了全角后按钮换成全角的图、亮起、念「全角」，打出全角的１２３，再点回到半角的图；点了中英文标点后换成英文标点的图、念「英文标点」，打出的是半角逗号 `,`。⋯ 面板里两格和栏上的按钮一样的图、一样的状态，面板里不多出两格。英文里没有这两个按钮（英文没有这两个开关），栏上别的按钮照常。
- **JVM**：`ToolbarSituationsUatTest.fullWidthAndPunctuationOnTheBarFollowTheEngine`（没有开关时不在栏上；读法、亮不亮、点了发引擎的开关、开关变了按钮跟着变）、`ToolbarConfigTest.fullWidthAndPunctuationComeUntickedAndShowWhereTheEngineHasThem`（新装和升级的都不勾、在分隔线上面；只在有开关时显示）、`BarIconsTest.aButtonsStatesAreTheEnginesIconsOfThem`（栏上和面板里同一张图）；设备上手工跑（还没写成脚本）。

### TB-37 [P2] 悬浮键盘开着时，外观设置里的预览字母照常大小
- **前提**：B0-设置，按 TB-22 开着悬浮键盘。
- **操作**：打开 **设置 → 外观**，看页顶的键盘预览（截图）；关掉悬浮键盘，再看一次（截图）。
- **预期**：两次预览里按键上的字母一样大，悬浮开着时不缩小。
- **JVM**：`FloatingUatTest.thePreviewsLettersAsLargeWhileFloating`（悬浮开关两种状态下外观预览的字母一样大）；设备上不跑。

### TB-39 [P2] 悬浮键盘拖到屏幕最顶，撤销提示在键盘下方，仍点得到
<!-- learning: U-82 -->
- **前提**：B0，按 TB-22 开着悬浮键盘。
- **操作**：按住拖动条一直往上拖到屏幕顶边，松手；点 s h i，长按「是」选 **屏蔽**、确认（截图，记下提示的位置）；点提示里的 **撤销**；点 ⌫ 删掉拼音，再点 s h i。再横屏（在 ⋯ 里再开一次悬浮键盘，横屏的样式另记），悬浮键盘和屏幕一样高时点 s h i，长按「是」选 **屏蔽**（截图），点提示里的 **撤销**，点 ⌫ 删掉拼音再点 s h i。
- **预期**：键盘上方没地方放提示，它在悬浮键盘下方（提示顶边不高于键盘底边），不盖候选，整条都在屏幕里、不被导航栏挡住（整条在导航栏上方）；**撤销** 点得到，撤销后候选里又有「是」。横屏那次提示在键盘朝屏幕中间的一侧（贴左在右边、贴右在左边；两边都放不下时在键盘顶部，压在键盘上），整条都在屏幕里、不被导航栏挡住，**撤销** 点得到，撤销后候选里又有「是」。
- **备注**：「不被导航栏挡住」看截图判断（脚本只查屏幕边）。横屏那步手动做（模拟器或手机）；规则由 `UndoChipPlacementTest.floatingItGoesOnTheKeyboardsSideTowardTheMiddle` 的 "pinned left/right" 和 "with no room anywhere it goes over the keyboard's top" 两行覆盖；横屏贴左的位置 MN-03 在设备上查。
- **JVM**：`FloatingUatTest.atTheTopTheUndoIsBelowAndTappable`（拖到最顶时撤销提示在键盘下方且点得到；横屏见 landscapeAsTallAsTheScreenTheUndoStillShown）；设备上不跑。

### TB-41 [P1] 英文标点开着时，读屏听到的输入法名跟着地球键换
- **前提**：B0，打开 TalkBack（脚本读无障碍树，和 TalkBack 读的是同一份）。
- **操作**：展开工具栏，点 **…**，点 **中文标点** 切到英文标点；回到键盘，点地球键 20 次，每次点完不到一秒就听（读）空格键。
- **预期**：每次都是新输入法的名字（英文、拼音轮流），没有一次还是上一个的名字。
- **备注**：以前切回拼音后要一秒多才读到「拼音」，这期间读的还是「英文」；中文标点时没有这个问题。

### TB-42 [P1] 工具栏按钮：设置里排顺序、选显示哪些，键盘上照着变
- **前提**：B0-设置。
- **操作**：打开 **设置 → 按键 → 工具栏按钮**；去掉 **撤销** 的勾，勾上 **主题**，把 **主题** 拖到「以下一直显示在栏的右边」下面；回测试页点「句子」框（截图）；点菜单键展开工具栏（截图）。
- **预期**：列表里有全部按钮和那条分隔，没有菜单键和 …（固定）；**快速输入** 在列表里，默认不勾（不进默认工具栏，见 docs/keyboard.md 工具栏一节的「快速输入」）；没改过时就是原来的工具栏（撤销、重做、光标移动、剪贴板、⋯；右边表情、语音、收起）。改完后不展开就看到右边有主题、表情、收起；展开后是重做、光标移动、剪贴板、⋯，没有撤销。菜单键一直在最左边，… 一直在工具栏最后。右上角菜单 **恢复默认** 后回到原来的样子。
- **JVM**：`ToolbarUatTest.theToolbarButtonsPageSetsTheBar`（页面勾选、拖动后存下的配置，键盘上展开前后的按钮和顺序）、`theToolbarButtonsPageResetsAndKeepsTheVoice`（恢复默认；改页面不动语音按钮的位置）；设备上不跑。

### TB-43 [P1] ⋯ 面板里的项放到工具栏上，和面板里点一样
- **前提**：B0，按 TB-42 在工具栏按钮里勾上 **不用我的输入习惯**、**单手模式**、**简繁切换**。
- **操作**：在拼音下展开工具栏，点 **简体**（简繁）、**单手模式**、**不用我的输入习惯**（截图）；再把 **主题**、**输入法设置**、**清掉最近**、**悬浮键盘**、**键盘** 放上来各点一下（**键盘** 在拼音下点，再换到五笔看）；悬浮时把十来个按钮都放到右边。
- **预期**：简繁只在输入法有简繁切换时出现，点了和 ⋯ 里点一样切到繁体；单手模式打开；输入习惯关掉（按钮亮起，和面板里一样）。悬浮时没有单手模式按钮（分体时有）。主题、输入法设置打开对应设置页，清掉最近弹出时间段，悬浮键盘切成悬浮且按钮亮起。**键盘** 弹出和 ⋯ → 键盘 一样的列表（拼音的四种键盘，用着的打勾），选一个就换；五笔没有键盘可选，按钮不出现。没改过工具栏按钮的、0.5 以前存的工具栏，**键盘** 在工具栏这一半、不勾。右边的按钮一个不少，太多时一起变窄，不盖住菜单键，… 照样在。
- **JVM**：`ToolbarSituationsUatTest.thePanelsTogglesOnTheBar`（简繁出现条件和动作、亮起；单手、输入习惯的开关、亮起、读屏名）、`ToolbarUatTest.thePanelsOthersOnTheBar`、`ToolbarUatTest.floatingTheBarFitsAndHasNoOneHanded`、`KeyboardPickerUatTest.theKeyboardButtonOnTheBarIsThePanelsPicker`（工具栏上的键盘按钮弹出同一个选择器，选了就换；五笔下没有这个按钮）；旧配置不勾见 `ToolbarConfigTest`；设备上不跑。

### TB-44 [P1] 剪贴板条目切词，点一块选中，上屏只上这一块
- **前提**：B0，在「长文本」里复制「发到 li@x.com 看看」。
- **操作**：回「普通文本」框，打开剪贴板面板，长按这一条，选 **切词**（截图）；点左上角的返回；再切词一次，点「x.com」那一块，再点栏上的 **上屏**。
- **预期**：面板里是一块块可点的格子：「发到」（或「发」「到」）、「li」「@」「x.com」「看看」（或「看」「看」），什么都没选时 **上屏** 是灰的；返回回到剪贴板列表，不是键盘；点「x.com」只是选中（显示 1），框里不变；点 **上屏** 后框里只多了「x.com」，回到键盘。
- **JVM**：`ToolbarUatTest.aPieceOfAnEntryCommittedAlone`（返回回到列表；点一块只选中、上屏才输入 x.com 并回到键盘）；切分规则见 `ClipboardChunksTest`；模型 1 秒内没答则保持逐字见 `ClipboardChunksWindowTest.theModelsWordsOnlyWithinASecondAndForChinese`（虚拟时钟）；设备上不跑。

### TB-45 [P1] 剪贴板历史上限可设「无上限」，调低时先确认
- **前提**：B0-设置，**剪贴板与表情 → 剪贴板历史记录上限** 是 10。回测试页，依次复制「今天」「天气」「我们」「一起」「散步」，打开剪贴板面板把「今天」收藏。
- **操作**：回设置点 **剪贴板历史记录上限**，点对话框里的 **无上限**（截图）；再点它，输入 2，点确定，在确认框里点 **取消**；再输入 2、确定，确认框里点 **确定**；打开剪贴板面板。
- **预期**：对话框里有说明「条数设得太大可能会影响性能。」和 **无上限** 按钮，点后摘要显示「无上限」，五条都在；输入 2 后先问「将删除 3 条，收藏的不受影响」，取消后仍是无上限、五条都在；确定后最近只剩「一起」「散步」，收藏页「今天」还在。
- **JVM**：`ClipboardLimitUatTest.unlimitedIsTheLimitsButtonAndLoweringAsksFirst`（无上限按钮与摘要、调低先问删几条、取消不变、确定后收藏保留）；设备上不跑。

### TB-46 [P1] 切词面板点选多块，按点的顺序上屏，重选清空
- **前提**：B0，在「长文本」里复制「发到 li@x.com 看看」。
- **操作**：回「普通文本」框，打开剪贴板面板，长按这一条选 **切词**；点「x.com」「li」「@」（截图）；再点「li」两次；点栏上的 **上屏**。清空框，再切词一次，点「li」，点 **重选**；再点「x.com」「li」「@」，点 **上屏**。
- **预期**：选中的块上有 1、2、3 的序号，底色是强调色（和候选栏选中项同色），块上的字看得清；换成深色主题（Pixel 深色）再看一次也看得清；点已选的块取消，再点排到最后；**重选** 后序号全消失、**上屏** 变灰；上屏的是 `x.com@li`，第二次是 `x.com li@`（不相邻的块之间：两边都是英文字母或数字才加一个空格，否则直接相连；原文里相邻的块保留原文中间的内容），回到键盘。
- **JVM**：`ToolbarUatTest.piecesPickedByTapsCommittedInTapOrder`（点选、序号、重选、按点的顺序拼接上屏）；拼接规则见 `ClipboardChunksTest.picksJoinInTapOrderWithTheTextBetweenNeighbours`；回到键盘也在这个用例里；选中块的颜色另见 TB-46a；其余设备上不跑。

### TB-46a [P2] 切词面板选中的块在浅色和深色主题下都看得清
- **前提**：B0，在「长文本」里复制「发到 li@x.com 看看」。
- **操作**：回「普通文本」框，打开剪贴板面板，长按这一条选 **切词**，点「x.com」「li」（截图）；换成深色主题（Pixel 深色）再来一次（截图）。
- **预期**：选中的块底色是强调色（和候选栏选中项同色），块上的字和序号在两种主题下都看得清。
- **JVM**：没有（颜色 JVM 不查）；在真机或模拟器上手工看。

### TB-47 [P0] ⋯ 里的「键盘」：当前输入法的键盘就地换
- **前提**：B0，在 **输入法** 里添加"双拼"和"五笔"。
- **操作**：展开工具栏，点 **⋯**，点 **键盘**，看弹出的列表，点「九键」；再打开一次看哪个打着勾。点地球键切到英文，同样打开 **⋯ → 键盘**，点「九键」。切到双拼，在设置里把方案改成"微软"，回来打开 **⋯ → 键盘**，点「18 键」。切到五笔，打开 **⋯**。
- **预期**：拼音的列表是 全键盘 / 18 键 / 14 键 / 九键，「全键盘」打着勾；点了九键后键盘马上变成九键（有"重输"），再打开时勾在「九键」上，**输入法 → 拼音 → 键盘** 也是「九键」。英文的列表是 全键盘 / 九键，点九键只改英文的，拼音的仍是九键。双拼（微软）的列表是 全键盘 / 18 键 / 九键，没有 14 键。五笔的 **⋯** 里没有 **键盘**。
- **注音**：拼音的列表还有「注音九键」「注音全键盘」。拼音已是繁体时点「注音九键」不提示；简体时点「注音全键盘」提示一次「注音一般配繁体」，之后不再提示。
- **JVM**：`KeyboardPickerUatTest.eachInputMethodsKeyboardsPickedFromTheStatusArea`（拼音六个、英文两个、双拼微软三个，打勾的是在用的，点了写进设置、键盘重建；五笔没有这一项）；设备上不跑。

### TB-48 [P1] 很长的条目只切前 5000 字；打点的条目没有切词
- **前提**：B0，设备是 Android 13 或更新。按 PR-08 的前提把标为敏感的「mima1234」放上剪贴板（面板里显示成一串点）；再在测试页的「很长的文本」框（6000 字）里全选、复制。
- **操作**：打开剪贴板面板，长按那条长文本选 **切词**，滑到最后；返回，长按显示成点的那一条。
- **预期**：长文本切成一块块，最后一格是灰的「只切了前 5000 字」，点了没反应；打点的那条长按菜单里没有 **切词**（切开就能看到密码），收藏、编辑、删除照常。
- **JVM**：`ClipboardSplitUatTest.aLongEntrySplitsItsStartAndADottedOneNotAtAll`（6000 字只切前 5000 字，最后一格是提示；打点的条目菜单里没有切词）；设备上不跑。

### TB-49 [P1] 切词面板横着滑一下连选多块
- **前提**：B0，在「长文本」里复制「发到 li@x.com 看看」；测试页的「很长的文本」框（6000 字）留着后面用。
- **操作**：回「普通文本」框，打开剪贴板面板，长按这一条选 **切词**；点「li」；在「@」上按住往下拖；从「li」按住往右滑到「@」再松手；从「x.com」按住往左滑到「li」（截图），滑的途中往回退一格再滑过去；点栏上的 **上屏**。再在测试页的「很长的文本」框里全选、复制，打开剪贴板面板长按这一条选 **切词**：先把面板往下翻几行，沿最上面看得到的那一行横着滑过几块，停一下再松手；从一块横着滑开后往下拖到面板下边缘按住不动，再往下拖出面板外按住。
- **预期**：点「li」照常选中（1）；上下拖什么都不选；从已选的「li」滑过「@」，「li」取消、「@」不选；从「x.com」往左滑到「li」，三块一起选中，序号按原文顺序 1、2、3（li、@、x.com），往回退时退出范围的块恢复原样；上屏的是 `li@x.com`，回到键盘。沿最上一行横滑不滚动，只选中滑过的块；拖到下边缘按住，面板一直往下滚，选区跟着手指下面的块变长；拖出面板外按住，面板照样往下滚，选区接着变长。
- **JVM**：`ClipboardSplitUatTest.piecesPickedBySweepingAcross`（点仍是选中、竖拖不选、从已选的块滑开取消、往左滑按原文顺序选中并上屏）；范围、往回退恢复、已选块的位置、何时贴边滚动见 `SwipePickTest`；`ClipboardSwipeTest`（拖到下边缘或拖出面板外按住一直滚、选区跟着变长，第二根手指按下就结束，沿最上一行横滑不滚，滑到一半换了切分就结束，从「只切了前 5000 字」起滑什么都不选）；设备上不跑。

### TB-50 [P1] 剪贴板里点了的条目在面板关掉后移到最前，收藏的不动
- **前提**：B0，关掉「粘贴后回到键盘」；依次复制「钉」「甲」「乙」「丙」，把「钉」收藏。
- **操作**：打开剪贴板面板，依次点「甲」「乙」；看面板；点 **收藏** 标签点「钉」；回到键盘，再打开面板。
- **预期**：上屏 甲乙钉；面板开着时最近的顺序不变（丙、乙、甲、钉）；再打开时最近是 乙、甲、丙、钉；收藏里点了「钉」不挪。
- **JVM**：`ClipboardOrderUatTest.entriesPastedFromThePanelMoveFirstWhenItCloses`；`ClipboardDaoTest.aRecentEntryUsedComesFirstOfTheRecentAFavouriteStays`（收藏的不动，上限按最久没用过的清）；设备上不跑。

### TB-50a [P1] 关掉「点过的条目移到最前」后点了不挪，只按复制的先后排
- **前提**：B0，关掉「粘贴后回到键盘」，**剪贴板与表情** 里关掉"点过的条目移到最前"；依次复制「甲」「乙」「丙」。
- **操作**：打开剪贴板面板，点「甲」；回到键盘，再打开面板；长按「乙」选 **切词**，点「乙」再点 **上屏**；回到键盘，复制「丁」，点栏上的剪贴板提示；打开面板。再把开关打开，同样点「甲」、关掉面板再打开。
- **预期**：开关关着时，最近一直按复制的先后排（丙、乙、甲，复制丁后 丁、丙、乙、甲），点过的、切词上屏的、栏上提示粘贴的都不挪；打开后点过的「甲」在面板关掉后移到最前。
- **JVM**：`ClipboardOrderUatTest.withTheSwitchOffNothingPastedMoves`（面板、切词、栏上提示都不挪）、`ClipboardOrderUatTest.theBarsSuggestionAndTheSplitsCommitMoveFirstToo`（开着时栏上提示、切词上屏也算点过）；设备上不跑。

### TB-51 [P1] 展开候选右侧一列（设备）
- **前提**：B0（右侧一列由引擎画，060-render-p2 S6）。
- **操作**：打 nihao；点候选栏右边的展开；看右侧一列；点下页。
- **预期**：右侧从上到下是上页、下页、⌫、回车（26 键的 ⌫ 不在最上一行；九键时 ⌫ 在最上，见 KB-132）；在最上面时上页淡出；点下页后列表翻到后面的候选。
- **JVM**：`SmallBoardsSceneGesturesTest.expandedColumn`、`BarUatTest.expandedCandidatesGridSelects`、`ExpandedBackspaceUatTest.overTheOtherKeyboardsTheColumnIsAsBefore`。

### TB-52 [P1] 展开工具栏后复制的建议仍在，再次评估候选栏时工具栏保持展开
- **前提**：B0；复制一段文字，候选栏出现复制的建议。
- **操作**：手动展开工具栏；让输入重启（换到别的框再回来，或同框重新开始输入）。
- **预期**：工具栏仍展开，不被收回成复制的建议。
- **JVM**：`BarUatTest.theToolbarExpandedOverAClipStaysExpanded`；设备上不跑。

### TB-54 [P1] 很长的内容（30 万字）从候选栏的建议和剪贴板面板都整段粘上
- **前提**：B0。用测试宿主（见 README「测试宿主」）把一段 99 字的文字重复 3000 遍（29.7 万字）放上剪贴板：
  `--es clip '<那段>' --ei clipTimes 3000`；再打开输入测试台（`:testbed`）「types」页，点空的「多行」框（字数从测试台的状态读，
  屏幕上读到的文字最多 10 万字）。
- **操作**：点候选栏上复制的建议；等框里排好字。再把测试台重新打开（框又是空的）、点「多行」，打开剪贴板面板，点最上面这一条。
- **预期**：两次框里都是整段 29.7 万字，开头结尾都对（以前超过约 25 万字时一个字也粘不上）。粘贴时框所在的应用要排一两秒版，
  这期间应用和键盘都不动，排完恢复。

### TB-351 [P1] 剪贴板里的括号照原样粘上：一对的光标在后面，单个的不补另一半
- **前提**：B0（**按键 → 括号成对** 开着，默认）。用测试宿主（见 README「测试宿主」）把 `（）` 放上剪贴板（`--es clip '（）'`），再打开输入测试台「types」页，点空的「多行」框。
- **操作**：打开剪贴板面板，点 `（）` 这一条，看框和光标；再用测试宿主把 `（` 放上剪贴板，重新打开测试台、点「多行」，点候选栏上复制的提示 `（`，看框和光标。
- **预期**：第一次框里是 `（）`，光标在两个后面（不是中间）；第二次框里只有 `（`，没补上 `）`，光标在它后面。粘贴照原样上屏，和括号成对无关（docs/keyboard.md「括号成对」）。
- **JVM**：`TypedPairsUatTest.aPasteGoesInAsItIs`（剪贴板面板贴 `（）`、`（`：`（）|`、`（）（|`）；设备上留作冒烟（两条路都走一遍）。
- **iOS**：youmo-engine-ios 的 `editing::pairs::a_paste_goes_in_as_it_is`（`field_paste`：一对、单个左括号、右括号前的右括号都照原样）；剪贴板面板、「粘贴」命令、「恢复」经 `typeText(paste: true)`，手工照做。
- **鸿蒙**：手工照做：剪贴板面板（`ClipboardPanel.ets`）和候选栏的复制提示（`ClipWatch.ets`）经 `Typing.text(…, paired = false)`，不配对。

### TB-55 [P1] 新装时常驻区是表情、手写、语音、收起
- **前提**：B0（新装）。
- **操作**：看工具栏；点 › 展开，看 **工具栏按钮** 设置页。
- **预期**：常驻区依次是表情、手写、语音、收起（0.6.1 起手写钉在常驻区）；工具栏按钮页有「手写」一行；英文、密码框里手写按钮变灰，英文里留在原处（TB-67）。
- **JVM**：`ToolbarConfigTest.handwritingIsPinnedByDefaultAndGreyedWhereItDoesNotWrite`（ime-core：默认钉上，不写字的地方变灰留在原处，见 TB-67）、`HandwritingUatTest.theToolbarsButtonTurnsHandwritingOffAndOn`（工具栏上的手写按钮开关）；设备上 HW-41 一起看。

### TB-56 [P1] 主题的 `toolbar:selected` 颜色给开着的手写按钮
- **前提**：B0-设置，导入一个写了 `<style select="toolbar:selected" fill="…" icon-color="…"/>` 的主题。
- **操作**：回测试页打开手写，看工具栏的手写按钮。
- **预期**：开着时按钮是 `toolbar:selected` 的底色和图标颜色（和单手、悬浮开着时一样），关掉后回到平常的样子。
- **JVM**：`BarToolbarThemeTest.theToolbarAndTheCodeAreTheThemes`（开着的按钮用 toolbar:selected 的底色和图标色）；设备上不跑。

### TB-57 [P2] 格子放不下时一起变窄，右边一个不少
- **前提**：B0-设置，**外观** 里候选字号调到 28sp（360dp 宽按平常的按钮宽只放得下 7 格）。
- **操作**：回测试页看工具栏；点 › 展开；再收起。把候选字号调回来，开悬浮键盘，按住拖动条左端的按钮调到最小（260 dp），再看一次。
- **预期**：右边的表情、手写、语音、收起都在，格子跟着变窄（图标不变小，除非窄得放不下），一个也不挪进展开的工具栏；中间至少留两格（收起时放剪贴板提示、算式，展开时一个工具栏按钮和 ⋯）；展开、收起时它们不挪、不变宽；手写照样能点开、关。
- **JVM**：`ToolbarConfigTest.everyPinnedOneStaysAtTheRight`、`theBarIsSplitIntoEqualSlotsTheToolbarsOverflowInMore`（ime-core）、`FloatingUatTest.theBarsEndsAreAllThereAndStayFloatingAndResizedToTheLeast`（260 dp 时右边四个都在）、`ToolbarUatTest.floatingTheBarFitsAndHasNoOneHanded`（右边放九个也都在）；设备上不跑。

### TB-58 [P1] 悬浮键盘拖左下角的按钮调大小：键和字一起等比变，栏只变宽
- **前提**：B0（竖屏），悬浮键盘开着，拖动条在下面，先把键盘往上拖到屏幕中间。
- **操作**：看拖动条左端调大小按钮的斜双箭头；按住它往左下拖一段，松手；再往右上拖回去一段，松手。打字时候选栏出来再看。再把键盘拖回屏幕最底下，按住调大小按钮往左上拖一段；设置 → 外观里 **悬浮键盘拖动条** 改成"上面"，把键盘拖到屏幕最顶上，往左下拖一段。
- **预期**：往左下拖时整个键盘跟着手指变大，右上角不动；每个键变宽也变高，键上的字、角上的小字、键之间的缝、键盘的圆角一起按同样比例变大，键的形状不变；工具栏、候选栏、拖动条只变宽，高度和候选字号不变（栏变窄时右边的按钮一起变窄（TB-57），栏上放不下的工具栏按钮收进 ⋯ 的面板（TB-68））。往右上拖时一起变小。拖的时候键盘不闪、不跳，松手后不再变一下。停在最底下时往左上拖也能放大：右下角不动、键盘往上长，松手后仍贴着底边；拖动条在上面、停在最顶上时右上角不动、往下长。调大小按钮的斜双箭头指着当时变大的方向：停在屏幕中间是 ⤢（右上到左下），停在最底下是 ⤡（左上到右下）；拖动条在上面时反过来，停在最顶上是 ⤢，其余是 ⤡；拖动、调完大小后马上变。右边放回底部的按钮是往下到底的箭头，没有斜线。
- **JVM**：`FloatingUatTest.resizedAllOfItIsAsMuchBiggerOrSmallerTheBarsOnlyWider`（键区高、q 键宽高、圆角同一比例，栏高不变、栏宽跟着，右上角不动）、`atTheBottomWhereItFirstFloatsItGrowsUpItsBottomRightStaying`、`theStripOnTopAtTheTopItGrowsDownItsTopRightStaying`、ime-core `FloatingKeyboardTest.atTheRoomsEdgeOnTheStripsSideItGrowsTheOtherWay`、`resizedItsKeysAndTextGoWithItsWidth`、`theHandleMovedAlongTheDiagonalResizesIt`、`FloatingUatTest.theResizeArrowPointsTheWayItGrows`、`theResizeArrowWithTheStripOnTop`（贴底 ⤡、中间 ⤢，拖着往下时变回 ⤡；拖动条在上面时贴底 ⤡、贴顶 ⤢）；设备上留作冒烟（拖动跟手、右上角不动）。

### TB-59 [P1] 调大小有上下限，不出屏幕，到头振一下
- **前提**：B0（竖屏），悬浮键盘开着，在屏幕中间；**按键振动** 开着。
- **操作**：按住调大小按钮一直往右上拖到底；再一直往左下拖到底（拖过屏幕左边）。
- **预期**：最小到 260 dp 宽就不再变小（拖动条上的三样：调大小按钮、短横、放回底部的按钮仍放得下）；放大时到屏幕左边或底部、或停靠键盘那么宽就停住，键盘不被推着走，也不出屏幕；到最小、最大时各振一下（「按键振动」关着时不振）。最小时各面板（工具栏、候选、展开的候选、数字、九键、符号、表情、剪贴板、语音）都排得下、能用，键上手写也写得了。
- **JVM**：`FloatingUatTest.resizedNoSmallerThan260NorPastTheScreen`、ime-core `FloatingKeyboardTest.aResizeStopsAtItsBoundsAndTheScreensEdgesAndSaysSo`、`itIsResizedWithinItsBounds`（平板横屏按高度到头）；设备上不跑（最小时各面板 0.6.1 实现时在模拟器上截图看过）。

### TB-60 [P1] 竖屏、横屏的悬浮大小各记各的
- **前提**：竖屏、横屏键盘样式都是悬浮；按 TB-58 把竖屏的调小。
- **操作**：转成横屏看悬浮键盘大小；在横屏把它调大一些；转回竖屏，再转成横屏。
- **预期**：横屏第一次是默认大小（和 0.6.0 横屏一样），不跟竖屏变小；横屏调大后，竖屏还是调小的那个大小，横屏还是调大的那个。
- **JVM**：`FloatingUatTest.uprightAndTurnedEachTheirOwnSize`；设备上留作冒烟：Robolectric 转屏是新起的键盘，真转屏在设备上看。

### TB-61 [P2] 从 0.6.0 升级：位置竖屏、横屏都保留，大小和 0.6.0 一样；调过的大小记住
- **前提**：0.6.0 里悬浮键盘拖到过左上角，升级到 0.6.1。
- **操作**：竖屏、横屏各打开一次悬浮键盘看位置和大小；按 TB-58 把竖屏的调小一些；点系统返回收起键盘，再点输入框；点拖动条右边往下的箭头放回底部，再在 ⋯ 里点 **悬浮键盘**；在设置里 **停止输入法** 后再打开。
- **预期**：升级后竖屏、横屏都先停在 0.6.0 的左上角，大小和 0.6.0 一样，一个像素不差；调小后每次悬浮都是调过的大小，停在原来的地方；放回底部时是平常的停靠键盘（不受调大小影响）。
- **JVM**：`FloatingUatTest.itsSizeIsKeptShownAgainAndDockedAndFloatingAgain`、`FloatingStoreTest.neverKeptEitherWayItIsWhere060LeftIt`、`FloatingStoreTest.eachWayKeepsItsOwnAndTheOldKeysAreLeft`、ime-core `FloatingKeyboardTest.neverResizedItIsAsItWas`；设备上不跑。

### TB-62 [P2] 打字打到一半调大小，打的字不丢
- **前提**：悬浮键盘开着，在屏幕中间。
- **操作**：打 `nihao` 不选候选；拖调大小按钮调小再调大；接着打 `ma` 选第一个候选。另开手写（工具栏 **手写**）写一个字不上屏，再调一次大小。再把 **停笔多久算写完一个字** 设成最长（很长），在键上写一笔、笔迹还在时马上调大小，然后再写一个字。
- **预期**：调大小前后编码行的拼音和候选栏里的候选都还在，接着打能选上；手写写的字还在编码行里。键盘不重新生成（不闪）。写到一半调大小时，键上的笔迹消失，已写的笔画像停了笔一样识别，认出的字留在编码行里；接着写的字从头另认，不和调大小前的笔画连在一起。
- **JVM**：`FloatingUatTest.resizedWhileTypingWhatIsTypedStays`（同一个输入视图，候选还在）、`KeyHandwritingUatTest.resizedWhileWritingThePieceIsDoneItsReadingStays`（写一笔后调大小：笔迹清掉、这一段按停笔识别交出去，下一笔另起一段）；设备上不跑。

### TB-63 [P2] 调大小按钮看得清，跟着主题；读屏能放大、缩小，到头时说出来
- **前提**：悬浮键盘开着，在屏幕中间；浅色、深色主题各一个；拖动条在下面、上面各看一次（设置 **悬浮键盘拖动条**）。
- **操作**：看拖动条两端的按钮；开 TalkBack，把焦点移到拖动条左端的按钮，听它念什么；打开操作菜单（三指点按或上下滑），选 **放大**、**缩小**，一直选 **缩小** 到不能再小。再放回底部重新悬浮（停在底部默认位置），选 **放大**。
- **预期**：调大小按钮和右边放回底部的按钮一个颜色，浅色、深色主题和拖动条在上、在下都看得清；主题包写了 `floating-resize` 的 `<icon>` 时画主题的图（往左上长时左右翻过来画，和自带的斜双箭头一样）。读屏念「调整悬浮键盘大小」；每选一次放大或缩小，键盘大一成或小一成并记住；到最小时振一下并念「已是最小」，到最大时念「已是最大」。停在底部默认位置时放大，底边不动、往上长（右下角不动），和拖着调大小一样。
- **JVM**：`BarIconsThemeTest.thePanelsButtonsDoingACommandsJobAreTheThemes`（主题的 `floating-resize`）、`FloatingUatTest.talkBacksBiggerAndSmallerATenthEachAndSaidAtTheLimit`（从底部默认位置放大、缩小，到头时说出来）、ime-core `FloatingKeyboardTest.talkBacksStepIsATenth`；设备上不跑。

### TB-64 [P2] 主题图标的按钮开着时用「开着」的图标颜色；简繁两态各自的图；冷启动不先闪自带的图
- **前提**：B0-设置，跟随系统深色模式关；一个主题包带 `one-handed`、`trad-simp-off`、`undo` 的 `<icon>`，和 `<style select="toolbar:selected" icon-color="…"/>`；工具栏里放上简繁。
- **操作**：点这个主题，点开工具栏点单手，看单手按钮；点简繁换成繁体再换回；收起键盘，在设置里 **停止输入法** 后重新打开测试页的输入框，看工具栏打开那一刻。
- **预期**：单手开着时主题的图用 `toolbar:selected` 的图标颜色，关掉回到平常的颜色；简体时是主题的 `trad-simp-off`，繁体时是自带的（`trad-simp` 没写）。重开键盘时主题写了的图标不会先画一下自带的再换成主题的（读完前空着），没写的马上画自带的。
- **JVM**：`BarIconsThemeTest.aToggleOnDrawsItsIconInTheSelectedColour`（像素）、`BarIconsThemeTest.tradSimpsTwoStatesAreTwoNames`、`BarIconsThemeTest.aThemesIconNotReadYetIsNothingTillItIsNeverTheAppsFirst`（读完前空着、预读）；设备上不跑。

### TB-66 [P1] 从 0.6.0 升级、改过工具栏按钮的，手写也在右边
- **前提**：0.6.0 里在 **工具栏按钮** 改过（比如去掉剪贴板），常驻区是表情、语音、收起；装 0.6.1 升级（不清数据）。
- **操作**：打开测试页的输入框看工具栏；去 **工具栏按钮** 把手写去勾，重启输入法（设置里 **停止输入法** 后再打开）再看。
- **预期**：升级后右边是表情、手写、语音、收起，手写能点开、关；去勾以后重启不会再加回来。没改过工具栏的升级后本来就是这四个。
- **JVM**：`ToolbarConfigTest.aBarArrangedBeforeHandwritingGetsItAfterTheEmoji`（ime-core）、`AppPrefsTest.aBarArrangedBeforeHandwritingGetsIt`（每次启动看一次，自己去掉的不加回，0.6.0 的备份恢复后也加）；设备上不跑。

### TB-67 [P1] 英文里手写按钮留在原处、变灰，中英切换栏上不动
- **前提**：B0（默认工具栏，右边是表情、手写、语音、收起）。
- **操作**：在拼音下看工具栏（收起、展开各截一张）；切到英文再看；点一下灰的手写；开读屏摸一下它；切回拼音。
- **预期**：英文里手写按钮还在原来的格子里，变灰；栏上别的按钮位置、宽度都不变（收起、展开都是）。点灰的手写不打开手写，键盘上方提示「这里不能手写：英文和密码框里没有手写」；读屏读「手写，这里用不了」。切回拼音后手写恢复原样，能点开、关。密码框里也一样是灰的（密码框里没有语音，右边的按钮会挪）。深色、浅色和带图标的主题里灰的都看得出。手写在工具栏那段、栏上放不下排进 ⋯ 面板时也一样：英文里灰着、读「手写，这里用不了」，拼音里开着时亮起。
- **JVM**：`ToolbarConfigTest.handwritingIsPinnedByDefaultAndGreyedWhereItDoesNotWrite`（ime-core：英文里格子和按钮都一样，只标成用不了）、`ToolbarSpacingUatTest.englishGreysHandwritingInItsPlaceAndNothingMoves`（位置不变、变灰、点了提示、读屏名）、`ToolbarMoreUatTest.handwritingInMoresPanelIsGreyedAndLitAsOnTheBar`（面板里灰着、亮起）；设备上不跑（灰的样子看截图）。

### TB-68 [P1] 栏上放不下的工具栏按钮收进 ⋯ 面板，点了一样用
- **前提**：B0，开悬浮键盘，按住拖动条左端的按钮调到最小（260 dp）。
- **操作**：点 › 展开工具栏；点 ⋯；点面板最前面的 **文本编辑**；回来再点 ⋯ → **剪贴板**。
- **预期**：展开的工具栏不左右滑：中间的格子按顺序放得下几个放几个（最小时只有撤销），⋯ 跟在后面；放不下的（重做、文本编辑、剪贴板）按原来的顺序排在 ⋯ 面板最前面，图标、名字和工具栏上一样；点了和在工具栏上点一样（文本编辑、剪贴板面板打开）。悬浮键盘调大后格子多了，它们回到工具栏上、面板里不再出现。
- **JVM**：`FloatingUatTest.theToolbarsOverflowIsInMoresPanelFloatingAndResizedToTheLeast`（300 dp、260 dp 时放不下的按顺序在面板最前面，从面板打开文本编辑）、`ToolbarUatTest.theToolbarButtonsPageSetsTheBar`（停靠时勾上快速输入、放不下，在面板最前面）、`ToolbarConfigTest.theBarIsSplitIntoEqualSlotsTheToolbarsOverflowInMore`（ime-core）、`ToolbarMoreUatTest.theSmallestBarsMiddleHoldsAClipAndASum`（最小时中间的剪贴板提示、算式不盖住按钮）；设备上不跑。

### TB-69 [P1] 工具栏那段一个都显示不了时，菜单键就是 ⋯
- **前提**：B0-设置，**工具栏按钮** 页把「以下一直显示在栏的右边」上面的都去掉勾。
- **操作**：回测试页看工具栏；点最左边的按钮；开读屏摸它；复制一段字让剪贴板提示出来，再点它；开悬浮键盘再看一次。再把 **手写** 拖到分隔线上面勾上，切到英文看。
- **预期**：最左是 ⋯（不是 ›），点了直接打开状态面板，没有展开的工具栏；读屏念「更多」；剪贴板提示亮着时点它也是开面板；悬浮时一样；右边的按钮照旧。手写在工具栏那段时，英文里它灰着也算显示得了：菜单键还是 ›，展开有灰的手写和 ⋯。
- **JVM**：`ToolbarConfigTest.aToolbarWithNothingToShowIsMoreAlone`（ime-core：没勾、勾的用不上、灰的手写、右边很多）、`ToolbarMoreUatTest.aToolbarWithNothingToShowHasMoreForTheMenuKey`（菜单键是 ⋯、读「更多」、点了开面板、剪贴板提示时也是、不展开）；设备上不跑。

### TB-70 [P0] 收藏一条，从收藏页粘贴
<!-- dev/design/063-clipboard-favorites -->
- **前提**：B0，复制「公园」。
- **操作**：打开剪贴板面板，长按「公园」选 **收藏**；点栏上的 **收藏** 标签（截图）；点「公园」。浅色、深色主题各看一次。
- **预期**：键盘上方提示「已收藏」，最近里「公园」还在；收藏页列出「公园」，标签「收藏」是选中的颜色；点它粘贴「公园」并回到键盘。
- **JVM**：`ClipboardFavoritesUatTest.aFavouriteIsMadeFrom最近AndPastedFrom收藏`（提示、最近还在、收藏页有、点了粘贴；图）；设备上冒烟。

### TB-71 [P1] 最近和收藏互不干扰
- **前提**：B0，复制「公园」「散步」，收藏「公园」。
- **操作**：在最近里长按「公园」选 **删除**；点垃圾桶清空最近；点 **收藏** 标签；回到键盘再复制「公园」，打开面板看两页。
- **预期**：删除、清空最近后收藏页「公园」还在；再复制「公园」，最近多一条，收藏仍只有一条。
- **JVM**：`ClipboardFavoritesUatTest.deletingAndClearing最近LeaveTheFavourites`、`ClipboardFavoritesTest.movedFirstPastedTrimmedOrClearedTheFavouritesStay`；设备上不跑。

### TB-72 [P1] 取消收藏：可撤销；最近里没有同样的就放回最近
- **前提**：B0，复制「公园」「北京」，两条都收藏，再在最近里删掉「北京」。
- **操作**：点 **收藏** 标签，试着左右滑一条；长按「公园」选 **取消收藏**，点提示里的 **撤销**；长按「北京」选 **取消收藏**，看最近，再撤销。
- **预期**：收藏页不能左右滑删除，没有垃圾桶；取消「公园」后它从收藏消失（最近里那份还在），提示「已取消收藏」，撤销回到原位；取消「北京」后它出现在最近第一条，提示「已取消收藏，放回「最近」」，撤销后回到收藏原位、最近里不再有它；中间又复制或粘贴过它时，撤销后最近里最新的那条留着，收藏也回到原位（只在 JVM 上断言）。
- **JVM**：`ClipboardFavoritesUatTest.unfavouritingTakesTheCopyOrMovesTheOnlyOneTo最近AndIsUndone`、`ClipboardFavoritesTest.anUndoAfterTheMovedOneWasCopiedAgainLeavesTheCopyIn最近`、`ClipboardFavoritesTest.unfavouritingWithTheTextIn最近TakesTheCopyAndItsUndoBringsItBack`、`ClipboardFavoritesTest.unfavouritingOneWithNoCopyIn最近MovesItThereFirstAndItsUndoBackInPlace`、`ClipboardFavoritesTest.anUndoAfterTheSameTextWasFavouritedAgainMakesNoSecond`；设备上不跑。

### TB-73 [P1] 移到最前；重复收藏；收藏敏感的
- **前提**：B0，复制「甲」「乙」并依次收藏；按 PR-08 的前提把标为敏感的「mima1234」放上剪贴板。
- **操作**：在最近里再收藏一次「甲」；收藏显示成圆点的那条；点 **收藏** 标签，长按第一条和「甲」看菜单，选 **移到最前**。
- **预期**：再收藏「甲」提示「已在收藏里」；收藏敏感的提示「已收藏（敏感内容不进备份）」，收藏页里它也是圆点；第一条的菜单没有 **移到最前**，圆点那条没有 **切词**、**存为快速输入**，收藏页的菜单没有 **删除**；「甲」移到最前。菜单（或读屏的操作）还开着时这条已被取消收藏，再选 **移到最前** 不会把它又收藏回来（只在 JVM 上断言）。
- **JVM**：`ClipboardFavoritesUatTest.movedFirstAlreadyThereAndASensitiveOneSaid`、`ClipboardFavoritesTest.movingFirstOneUnfavouritedSinceMakesItNoFavouriteAgain`、`ClipboardFavoritesTest.aFavouriteIsACopyWithTheEntrysKindAndSensitivity`、`ClipboardPagesTest.theMenuGoesByPageAndWhatTheEntryIs`（ime-core）；设备上不跑。

### TB-74 [P1] 打开面板时在哪一页
- **前提**：B0，关掉「粘贴后回到键盘」；复制「公园」并收藏。
- **操作**：点 **收藏** 标签，回到键盘再打开面板；回到键盘复制「散步」，打开面板；点「散步」，回到键盘再打开；点 **收藏** 标签，长按「公园」选 **切词**，点返回。
- **预期**：停在收藏页关掉再开仍是收藏；复制「散步」后再开是最近，「散步」在第一个；粘贴不算复制，再开仍是最近；从切词返回仍在收藏页。
- **JVM**：`ClipboardFavoritesUatTest.thePanelOpensWhereItWasLeftUnlessSomethingWasCopied`、`ClipboardPagesTest.thePanelOpensOnTheRememberedPageUnlessSomethingWasCopiedSince`（ime-core）；设备上不跑。

### TB-75 [P1] 关掉记录剪贴板历史：收藏照常
- **前提**：B0，复制「公园」并收藏；**剪贴板与表情** 里关掉「记录剪贴板历史」。
- **操作**：看「粘贴后回到键盘」「隐藏敏感信息」「点过的条目移到最前」能不能改；回测试页打开剪贴板面板，看最近页，点 **收藏** 标签，点「公园」。再清空剪贴板数据库（ST-196）看收藏页；打开记录，面板开着时在设置里把上限设为 0，回来看收藏页。上限改回 10，复制「北京」并收藏，在最近里删掉「北京」；关掉记录，在收藏页取消收藏「北京」，点 **撤销**。
- **预期**：前两个设置都能改，「点过的条目移到最前」灰着（它只管最近）；最近页是开启记录的提示；收藏页照常列出，点了粘贴；收藏空着、记录关着时写「还没有收藏」和打开记录那句；上限是 0 时写上限是 0 那句；记录关着时取消收藏「北京」提示「已取消收藏并删除：「最近」不保留」，它不进最近，撤销后回到收藏。
- **JVM**：`ClipboardFavoritesUatTest.withTheHistoryOffTheFavouritesStillPaste`、`ClipboardFavoritesUatTest.withTheHistoryOffUnfavouritingTheOnlyCopyDeletesItSaidAndUndone`、`ClipboardFavoritesTest.unfavouritingTheOnlyCopyWithTheHistoryOffOrALimitOf0DeletesItAndItsUndoBringsItBack`、`ClipboardFavoritesUatTest.theEmptyFavouritesSayHowToGetOneWithTheHistoryOffOrALimitOf0`（图）、`ClipboardFavoritesUatTest.theEmptyFavouritesHintFollowsALimitChangedWhileOpen`、`AppPrefsTest.withTheHistoryOffWhatAlsoRulesTheFavouritesStaysSettable`、`ClipboardPagesTest.eachPageShowsItsListItsEmptyHintOrTheHistoryPrompt`、`ClipboardPagesTest.theEmptyFavouritesSayHowToGetOne`（ime-core）；设备上不跑。

### TB-76 [P1] 从 0.6.2 升级：置顶的在收藏里
- **前提**：装 0.6.2，复制两条并置顶（一条用 PR-08 的前提放上标为敏感的）。
- **操作**：覆盖安装这一版，打开剪贴板面板；关掉再开；点 **收藏** 标签，取消收藏那条不敏感的。
- **预期**：键盘上方提示一次「置顶的条目移到了「收藏」」，再开不说；收藏页里是那两条，敏感的显示成圆点；取消收藏那条后它出现在最近第一条（0.6.2 的置顶最近里没有副本）。
- **JVM**：`ClipboardFavoritesUatTest.anUpgradesPinsAreSaidMovedOnce`（有收藏时提示一次，再开不说）、`ClipboardFavoritesUatTest.anInstallWithNoPinsIsNeverToldTheyMoved`（没有收藏不提示，之后收藏了也不提示）、`ClipboardFavoritesUatTest.anUpgradesPinsAreSaidMovedOnceCountedNotBefore`（收藏数从库文件数出来之前打开面板：不提示也不记下；数出来后的下一次打开提示）、`ClipboardDatabaseMigrationTest`（库的版本不变，置顶的就是收藏）；要两个版本的包，设备上手动，发版时跑。

### TB-77 [P0] 剪贴板加锁：锁上后连着贴几条，解锁照旧回到键盘
<!-- dev/design/070-pending-decisions-ui.md D60–D61 -->
- **前提**：B0，从「长文本」框复制「公园」，再复制「散步」。
- **操作**：在「普通文本」框打开剪贴板面板，看栏最右边（截图）；点锁（截图）；点「散步」、再点「公园」；点锁解开，点「公园」；再点锁锁上，长按「公园」→ 切词，点一块，点 **上屏**。
- **预期**：栏最右边是开着的锁，锁上后图标变成锁上的；锁着时点两条都粘贴（框里「散步公园」），面板一直开着；解锁后点「公园」粘贴（框里「散步公园公园」）并回到键盘。锁和栏上别的按钮一样随主题（主题换了 `lock`、`lock-open` 时画主题的图）；锁着时切词的 上屏 输入后留在切词面板（所选清空；切词这一步只在 JVM 上断言，设备冒烟只跑到解锁后粘贴）。
- **JVM**：`ClipboardSearchUatTest.lockedSeveralPasteInARowUnlockedATapGoesBack`（图 `unlocked`、`locked`）、`ClipboardPagesTest.aLockedPanelStaysAfterAPasteUnlockedTheSettingSays`（ime-core）、`BarIconsThemeTest.theClipboardBarsLockAndMagnifierAreTheThemes`（主题写了 `lock` 就画主题的锁）、`ClipboardSplitUatTest.lockedTheSplitsCommitStaysOnItsPieces`；设备上冒烟。

### TB-352 [P1] 剪贴板锁着时有 ⏎：连着贴的几条各占一行，点它和长按回车的「换行」一样
<!-- dev/design/073-pending-decisions.md CB1；12-13 用户定：剪贴板 ⏎ 锁了一直有 -->
- **前提**：B0，从「长文本」框复制「公园」，再复制「散步」。
- **操作**：在「聊天」框（回车是发送）打开剪贴板面板，看栏（截图）；点锁，看栏（截图）；点「散步」，点栏上的 ⏎，点「公园」；点锁解开，看栏。再到「搜索」框（只有一行，回车是搜索）打开面板点锁，看栏，点「公园」，点 ⏎，看页面。再到测试台 `ime` 页的「回车是 send」框 `ime_send`（只报一行、回车是发送，和开着「回车发送」的 QQ 聊天框一样）打开面板点锁，点「公园」，点 ⏎，再点「散步」，看框和事件记录（这一步脚本不跑，手工照做）。最后到设置的 **剪贴板与表情** 里关掉 **粘贴后回到键盘**，回「聊天」框打开剪贴板面板，看栏。
- **预期**：没锁时栏上没有 ⏎；锁上后放大镜左边出现 ⏎（读「换行」），放大镜、垃圾桶、锁和两个标签都不挪位置；聊天框里是「散步」换行「公园」两行，没有发出去（聊天记录里没有）；解锁后 ⏎ 不见。「搜索」框锁着也有 ⏎，点了和点回车一样执行搜索（页面上出现「搜索：公园」）。`ime_send` 框锁着也有 ⏎，点了是换行（「公园」换行「散步」），事件记录里没有 send，和长按回车一样（KB-370）。"粘贴后回到键盘"关掉时栏上没有锁（贴完本来就留着），也有 ⏎。
- **JVM**：`ClipboardSearchUatTest.lockedTheEnterKeyPutsPastesOnLinesOfTheirOwn`（图 `enter`；框的回车是发送，⏎ 照样换行）、Rust `board/src/field.rs` 里 `newline_commits` 的测试（只报一行、回车是发送的普通文字框也算聊天框，⏎ 和长按回车同一条规则）、`ClipboardSearchUatTest.aFieldOfOneLinesEnterKeyIsReturn`（搜索框锁着有 ⏎，点了是搜索）、`ClipboardUiTest.theEnterKeyMovesNoOtherButton`（出现时别的按钮不挪）、`RustPanelsTest.theEnterKeyAndTheQuickListAreRusts`。
- **iOS**：`PanelsUITests.testClipboard` 末尾（锁上后有「换行」`clip-enter`，点了换行；解锁后没有；回车是「搜索」的框里锁着也有）。iOS 系统只有一种回车：点它送一个换行符，回车会发送或搜索的框里会发送或搜索（和长按回车的「换行」一样）。
- **鸿蒙**：手工照做，在 UAT 包 `aa start … --ps uat fields` 打开的页（聊天框 `uat-chat`、搜索框 `uat-search`、多行框 `uat-lines`、邮箱框 `uat-email`；`clip-enter` 在剪贴板面板自己那一排「收藏」和「搜索」之间，写着「换行」）：打开面板没有「换行」；点「停留」后出现，哪种框里都有；点了和长按回车的「换行」一样：回车是换行的框发回车键（ArkWeb 会丢掉插入的换行符），回车是「发送」的框插入换行、不发送，回车是搜索、完成这类的框和点回车一样；再点「停留」后不见。浏览器里的网页 textarea 和网页聊天框（`enterkeyhint=send`）也要各试一次。
- **真机（手工，和 KB-370 一起跑）**：安卓发的是 Shift+回车。在微信、QQ、Telegram 的聊天框，以及 Chrome 里的 Colab（Shift+回车是「运行这一格」）锁上剪贴板，贴一条、点 ⏎、再贴一条：预期两条各占一行、没有发出去或运行。哪个 App 把 Shift+回车当发送或别的动作，记下来，和 KB-370（E1 长按回车换行）一起决定怎么退回。iOS 在微信、QQ 聊天框里锁上剪贴板：有「换行」，点了会发送（iOS 只有一种回车，和长按回车的「换行」一样）。
- **2026-12-13 鸿蒙模拟器（Pura 90，dev/0.7.3 @ 2497432ec 的 UAT 调试 HAP；截图 dev/uat-out/20261213-hm-emu/，不入库）**：剪贴板面板点 **停留** 后，多行框（回车换行）的栏上出现「换行」（文字，不是 ⏎ 图标），点了框里多一个 `\n`，搜索、清空、停留基本没挪；邮箱框（单行）和 ArkUI 的发送框（多行、回车是发送）锁着都没有「换行」。鸿蒙只认回车是换行的框，所以发送框没有，和安卓这条（聊天框也有 ⏎）不一样。
- **2026-12-13 鸿蒙模拟器（Pura 90，feat/073-hm-fix 的 UAT 调试 HAP，首页的「聊天：回车发送」框 `uat-chat`、「一行：回车发送」框 `uat-send-line` 和「UAT 清空」按钮只在 UAT 调试 HAP 里有；截图 dev/uat-out/20261213-hm-fix/，不入库）**：锁着时哪种框里都有「换行」（12-13 用户定），没锁时没有：发送框里点 **停留** 后点两下「换行」框里是 `\n\n`、没有发送；「搜索：回车搜索」框 `uat-search` 里点了和点回车一样执行搜索（`uat search SEARCHED`）；邮箱框（回车是完成）里点了照回车收起，框里没有换行；多行框里点了是 `\n`。

### TB-355 [P1] 工具栏的 ← →：点一下光标移一个字，按住一直移，默认不在栏上
<!-- dev/design/073-pending-decisions.md TB1 -->
- **前提**：B0，从「长文本」框复制「公园」；**按键 → 工具栏按钮** 里勾上 **向左移动光标**、**向右移动光标**，拖到最前面。
- **操作**：在「普通文本」框从剪贴板贴「公园」，展开工具栏看栏（截图）；点 ← 一下，再贴一次「公园」；展开工具栏，按住 → 不放约 1.5 秒，再贴一次「公园」。
- **预期**：新装时（没改过工具栏按钮）栏上没有这两个按钮，按钮页里它们不勾、排在最后；勾上后工具栏上有这两个按钮（箭头加光标竖线，和菜单键的 ‹ 分得清；读「向左移动光标」「向右移动光标」）；点 ← 一下光标往左移一个字，框里是「公公园园」；按住 → 一直往右移到末尾，框里是「公公园园公园」。排进 ⋯ 面板时点一下也移一个字。
- **JVM**：`ToolbarCursorUatTest.theArrowsMoveTheCursorACharacterAndGoOnHeld`、`ToolbarConfigTest.theCursorArrowsAreNotOnTheBarTillTicked` 和 `toolbar` 的 `the_cursor_arrows_are_not_on_the_bar_till_ticked`（Rust）；设备上冒烟。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 ToolbarExtrasHarnessTests.testCursorArrows（照「工具栏按钮」页写的设置勾上，点 ← 后 ⌫ 删前一个字，按住 → 到末尾；页本身是 testToolbarPage）。
- **鸿蒙**：手工照做（`bar-cursor_left`、`bar-cursor_right`；在 App 的「工具栏按钮」里勾上）。

### TB-78 [P1] 锁到收起键盘为止
- **前提**：B0，从「长文本」框复制「公园」。
- **操作**：在「普通文本」框打开剪贴板面板点锁，点 **←** 回到键盘，再打开面板；转到横屏，打开面板（转屏时面板关掉、回到键盘），再转回竖屏；按 ⌄ 收起键盘，点同一个输入框让键盘弹出（不重新打开页面），打开面板；再锁上，回到键盘，点测试页的另一个输入框，打开面板。
- **预期**：回到键盘再打开、转屏后再打开仍是锁着的；收起键盘后再打开、换了输入框后打开，都是开着的锁。接上实体键盘（触屏键盘让开）也算收起，之后是开着的锁。
- **JVM**：`ClipboardSearchUatTest.theLockLastsWhileTheKeysAreUpAndOpensAgainUnlockedOnceHidden`（含接实体键盘）；设备上跑到收起键盘为止（含转屏）。

### TB-79 [P2] "粘贴后回到键盘"关掉时没有锁
- **前提**：B0-设置，**剪贴板与表情** 里关掉"粘贴后回到键盘"；复制「甲」。
- **操作**：打开剪贴板面板，看栏；点「甲」。
- **预期**：栏上没有锁（放大镜、垃圾桶照旧）；点了粘贴后留在面板（和 TB-31 一样）。
- **JVM**：`ClipboardSearchUatTest.noLockWith粘贴后回到键盘Off`；设备上不跑。
- **鸿蒙**：手工照做（`clip-lock` 不在栏上，在剪贴板面板自己那一排）：**设置 → 剪贴板** 关掉 **粘贴后回到键盘**，回到框里重新打开键盘、开剪贴板面板：那一排没有「停留」（`clip-lock`），点「甲」后留在面板；打开开关后再开面板，「停留」回来（面板每次画都读这个设置）。

### TB-80 [P0] 剪贴板搜索：拼音、首字母、英文，最近和收藏都搜
<!-- dev/design/070-pending-decisions-ui.md D62–D64 -->
- **前提**：B0，依次复制「去公园散步」「北京」「my Gmail」，收藏「北京」，再复制「散会」。
- **操作**：打开剪贴板面板，点栏上的放大镜；点 g y（截图）；退格两次，点 b j；退格两次，点 g m a i l；点找到的「my Gmail」。
- **预期**：面板换成搜索：上面一行左边是打的字母，右边是找到的条目，下面是三排字母键，栏上没有垃圾桶。`gy` 找到「去公园散步」（「公园」加粗、带下划线）；`bj` 找到「北京」，前面有星（收藏的）；`gmail` 找到「my Gmail」；点它粘贴「my Gmail」并回到键盘。
- **JVM**：`ClipboardSearchUatTest.aSearchByPinyinFindsInBothPagesAndATapPastesAndGoesBack`（图 `search_gy`）、`ClipboardSearchTest`（ime-core：全拼、首字母、混打、多音字、ü 打 v 或 u、英文、空格数字断开、长文本、1 万条不中的历史）、`SimplifierTest.aTraditionalCharacterIsReadAsItsSimplifiedOneToo`（ime-core：繁体字按简体读，有自己读音的也加上简体的：「乾淨」gj 和 qj 都找得到）、`ClipboardSearchUatTest.readingsThatCannotBeSpelledLeaveTheLatinLettersToFind`；设备上冒烟：从「长文本」框复制「公园」「散步」，在「普通文本」框打开面板点放大镜，g y 找到「公园」、读「搜索 gy：找到 1 条」（截图），退格两次，s b 找到「散步」，点它粘贴并回到键盘。

### TB-81 [P1] 搜索没找到、退格删到框里、返回列表
- **前提**：B0，「普通文本」框里是「你好」；复制「公园」。
- **操作**：打开剪贴板面板，点放大镜；点 z z（截图）；点三次退格；点左下 **返回**。
- **预期**：`zz` 时字母变淡，右边写「没有找到」；前两次退格删掉字母，第三次删掉框里的「好」（框里「你」）；返回后是原来的列表。
- **JVM**：`ClipboardSearchUatTest.nothingFoundSaidBackspaceOnAnEmptyQueryDeletesInTheField返回Closes`（图 `search_none`；输入框那步查的是退格送了出去）；设备上不跑。

### TB-82 [P1] 锁着时搜索结果连着点
- **前提**：B0，从「长文本」框复制「今天」，再复制「天气」。
- **操作**：在「普通文本」框打开剪贴板面板，点锁，点放大镜，点 t；点「今天」，再点「天气」。
- **预期**：两条都粘贴（框里「今天天气」）；搜索一直开着，字母 `t` 和两个结果都还在。
- **JVM**：`ClipboardSearchUatTest.lockedTheSearchStaysOpenForTheNextResult`（「公园」「公司」，打 g）；设备上跑。

### TB-83 [P1] 圆点的敏感条目不参与搜索；关掉记录时只搜收藏
- **前提**：B0，复制「公园」并收藏；复制「公司」；按 PR-08 的前提把标为敏感的「gongsimima」放上剪贴板。
- **操作**：打开剪贴板面板，点放大镜，点 g；点 **返回**；在 **剪贴板与表情** 里关掉"记录剪贴板历史"，回来打开面板点放大镜，点 g。
- **预期**：第一次找到「公司」「公园」（「公园」两页都有，只列一次），没有圆点那条；关掉记录后只找到收藏的「公园」。
- **JVM**：`ClipboardSearchUatTest.hiddenSensitiveOnesAndWithTheHistoryOff最近AreNotSearched`、`ClipboardPagesTest.aSearchLooksThroughThePageItWasOpenedOnFirst`（ime-core）；设备上不跑。

### TB-84 [P1] 单手、悬浮、横屏时的锁和搜索
- **前提**：B0，复制「公园」「散步」（「公园散步」复制成两行也行）。
- **操作**：分别在单手（靠右）、悬浮、横屏下打开剪贴板面板看栏（截图）；点放大镜，点 g y（截图），点结果。英文界面单手再看一次栏。
- **预期**：栏上 **←**、最近、收藏、放大镜、垃圾桶、锁都在，标签不截断；搜索的字母键和面板一样宽；结果条目最多两行，栏矮到放不下两行时（矮的横屏键盘）一行，不被栏截掉，两行的条目换行显示成空格；点结果粘贴。
- **JVM**：`ClipboardSearchUatTest.oneHandedInEnglishTheBarHoldsTheTabsSearchTrashAndLock`（英文单手：标签不截断、锁在栏里没被截；图 `one_handed_search`，栏的图是 `ClipboardFavoritesUatTest` 的 `one_handed`）、`ClipboardSearchUatTest.inLandscapeAResultFitsTheRow`（图 `landscape_search`）；悬浮在设备上看。

### TB-85 [P1] 读屏：锁、放大镜和搜索结果
- **前提**：B0，开 TalkBack；复制「公园」并收藏，再复制「公司」。
- **操作**：打开剪贴板面板，摸栏上的放大镜和锁；双击锁再摸一次；双击放大镜，双击 g、y，听读的话；摸结果。
- **预期**：放大镜读「搜索剪贴板」；锁开着读「粘贴后停留」，锁上后读「粘贴后回到键盘」；打字母时读「搜索 gy：找到 1 条」这样的数目；收藏的结果读「公园，收藏」，双击粘贴。
- **JVM**：`ClipboardSearchUatTest.aSearchByPinyinFindsInBothPagesAndATapPastesAndGoesBack`（收藏结果的读法）、`ClipboardSearchUatTest.nothingFoundSaidBackspaceOnAnEmptyQueryDeletesInTheField返回Closes`（数目的读法）、`ClipboardSearchUatTest.lockedSeveralPasteInARowUnlockedATapGoesBack`（锁的读法）；设备上手动。

### TB-86 [P1] ⌄ 在打字和联想时都在最右边，不挪位置
- **前提**：B0。
- **操作**：在「普通文本」框打 n i h a o，看候选栏（截图）；点「你好」上屏，看联想（截图）。
- **预期**：打字时最右边是 ⌄，没有 ×；联想时 ⌄ 还在最右边、和打字时同一个位置（左右边界一样），× 在 ⌄ 左边，候选区跟着窄一格。开着手写时（JVM 断言）手写按钮在 ⌄ 左边，联想时也不挪，× 在手写左边。
- **JVM**：`BarUatTest.theExpandButtonStaysAtTheFarRight`（打字、联想、再打字三次 ⌄ 的位置一样、右边贴着栏的右边，× 在它左边）、`HandwritingUatTest.withHandwritingOnNoBarButtonMovesAsPredictionsCome`（手写开着：⌄、手写联想时都不挪，× 紧挨在手写左边）；设备上照跑，比较两张截图里 ⌄ 的位置。

### TB-87 [P1] 工具栏的单词提示：点一下在单词和逐个字母之间切换
- **前提**：B0-英文；**设置 → 按键 → 工具栏按钮** 里勾上 **单词提示**（它下面写着「英文：切换单词提示和逐个字母上屏」）。
- **操作**：在「普通文本」框展开工具栏，看 **单词提示** 按钮（截图）；点它，看提示条；打 h e l l o；再点一下，清空后再打 h e l l o（截图）；打开 **输入法 → 英文** 看 **单词提示** 开关。
- **预期**：开着时按钮亮起，读屏念「单词提示：开」；点了提示「单词提示：关（逐个字母上屏）」，按钮不亮、念「单词提示：关」，打的字母一个一个直接上屏，没有候选；再点提示「单词提示：开」，打 hello 又有单词候选。设置页的 **单词提示** 开关和按钮是同一个（关了按钮那边也关），重启后还是这样。
- **JVM**：`WordHintUatTest.aTapTypesLetterByLetterAnotherWordsAgain`（亮不亮、读法、提示条、逐个上屏、存进英文的设置）、`WordHintUatTest.setOnTheSettingsPageTheButtonFollowsWithTheKeyboardUp`（键盘开着时设置页改了，按钮跟着变）、`WordHintUatTest.inThePanelItsStateIsItsPicture`（⋯ 面板里亮不亮、换图）、`WordHintTest.aTapFlipsTheEnglishPagesSwitch`、`WordHintTest.itComesInHiddenBeforeTheDividerOnABarArrangedBefore`；设备上照跑。

### TB-88 [P1] 打到一半切换单词提示，已打的照原样上屏
- **前提**：B0-英文；工具栏放上 **单词提示**（栏窄放不下时在 **⋯** 面板里）。
- **操作**：打 h e l，候选栏出来时打开 **⋯** 面板点 **单词提示**；再打 l o。
- **预期**：hel 照打的原样上屏，不换成候选；之后的 l、o 直接上屏，输入框里是 hello。
- **JVM**：`WordHintUatTest.midWordWhatIsTypedStaysAsTyped`；设备上手工跑（还没写成脚本）。

### TB-89 [P1] 单词提示只在英文里、不在网址邮箱密码框里
- **前提**：B0；工具栏放上 **单词提示**。
- **操作**：在拼音里展开工具栏；切到英文再看；在网址、邮箱、密码框里用英文看。
- **预期**：拼音里没有这个按钮；英文里有；网址、邮箱、密码框（以及应用要求不提示的输入框）里没有（那里本来就不提示）。按钮页里没勾过它的人，升级后它在「以下一直显示在栏的右边」上面、不勾。
- **JVM**：`WordHintUatTest.englishsAloneAndNotWhereItNeverSuggests`、`WordHintUatTest.theToolbarButtonsPageSaysWhatItDoes`、`WordHintTest.offeredInEnglishAloneAndNotWhereItNeverSuggests`、`WordHintTest.hiddenWhereNotOfferedLikeAnySituationalButton`；设备上手工跑（还没写成脚本）。

### TB-90 [P1] 密码管理器的建议很多时，栏上左右滑，内容跟着手指走，下面没有滚动条
- **前提**：B0，Android 11 或更新；装上假的密码管理器 autofill-dummy（`~/workspace/android-test-tools/autofill-dummy`，见它的 README）并设成自动填充服务，给它 15 个账号和一个钉住的锁：`adb shell am broadcast -n dev.sraw.autofilldummy/.ConfigReceiver --ei count 15 --ez pinned true`。
- **操作**：测试台打开登录页（`--es page login`），点「用户名」框；栏上出现账号建议后，在建议上按住往左划一段（截图）；松手后贴着栏的下沿（建议下面的空隙）按住往左划；再往右划回去；点第二个账号。
- **预期**：建议出来时右边的表情、手写、语音让开，建议从左边的 › 一直排到最右边的 ⌄ 前面，⌄ 和没建议时在同一个位置（截图对比）；建议一个挨一个排在栏上，锁钉在 ⌄ 左边不动；往左划时建议跟着手指往左走、露出后面的账号，往右划跟着往右走，在建议上、建议之间、贴着下沿划都一样，没有反过来走的时候；栏下沿没有一条会动的细条（滚动条），划的时候、划完都没有。点第二个账号，用户名框填上 dsapp-test2、密码框填上密码，建议消失，表情、手写、语音回到原处。
- **JVM**：`InlineSuggestionsUiTest.theChipsStripHasNoScrollbar`（建议条里没有画滚动条的 View）、`BarUatTest.loginsTakeTheRightsButtonsRoomAndTheEndOneStays`（有建议时右边只剩 ⌄、位置不变，建议条往右伸过原来按钮的地方；建议没了按钮回原处）；真的建议是密码管理器那边画的，要在模拟器或真机上手工跑。


### TB-93 [P0] 鸿蒙：剪贴板面板里点「粘贴」上屏并记下，能收藏、搜索、切词、删除
- **前提**：B0，鸿蒙；没允许读取剪贴板（没声明 `READ_PASTEBOARD` 的包，或刚装好还没允许）。
- **操作**：在「多行」框里有 `hello world`，全选复制，清空；点栏上的 **› → 剪贴板**，点系统的 **粘贴**；再打开剪贴板，长按那一条点 **收藏**；点 **搜索** 打 w o；关掉搜索，长按那一条点 **切词**，点 world，点 **上屏**；再打开剪贴板，长按那一条点 **删除**，点 **撤销**；再点 **清空 → 确定**；看 **收藏**。
- **预期**：刚打开时「最近」是空的（系统不让键盘自己读剪贴板），说复制后点「粘贴」；点了上屏 `hello world`，面板回到键盘；再打开时「最近」里有它；收藏后说「已收藏」；搜索 wo 找到它，带 ★；切词上屏只上 `world`；删除后说「已删除 1 项」，撤销后回来；清空后「最近」空了，「收藏」里还有它。

### TB-347 [P1] 鸿蒙：剪贴板搜索快打、删字，结果跟着最后打的
- **前提**：B0，鸿蒙；「最近」里有「今天 hello」「明天 world」和二三十条别的。
- **操作**：打开剪贴板，点 **搜索**；很快地打 j t，看结果；按 ⌫ 删到只剩 j，再快速打 m t（成 jmt，什么都找不到），再删两下回到 j，再打 t；最后关掉搜索。
- **预期**：打字时键盘不卡、每个字母都进了搜索框；结果总是搜索框里现在那串的：jt 时是「今天 hello」，jmt 时写「jmt：没有找到」，回到 jt 又是「今天 hello」，不会停在前面某一串的结果上；关掉搜索后结果清空，再打开搜索框是空的。
- **设备**：手工照做（快打的先后要真机或模拟器上的手指）。

### TB-348 [P1] 鸿蒙：栏上的「清掉最近」按钮
- **前提**：B0，鸿蒙；设置 → **工具栏按钮** 把「清掉最近」放到栏上。
- **操作**：在「普通文本」框点栏上的「清掉最近」；点 **取消**；再点它，选「最近 1 小时」，点 **清掉**。
- **预期**：点后 ⋯ 面板打开，直接列出三段时间和「取消」；取消后回到键盘，不停在 ⋯ 面板；第二次问「清掉最近 1 小时学到的？」，清掉后提示「已清掉」，回到键盘。
- **设备**：手工照做。

### TB-349 [P1] 鸿蒙：换成英文标点后，键面、气泡和长按也是英文标点
- **前提**：B0，鸿蒙；「普通文本」框，拼音。
- **操作**：看逗号键的键面，按住它看气泡和长按弹出的字符，点一下；点 **⋯**，点 **中文标点** 换成英文标点，不收键盘，回到键盘再看一遍、点一下；再换回中文标点看一遍。
- **预期**：中文标点时键面、气泡、长按都是 `，`，打出 `，`；换成英文标点后马上都变成 `,`，打出 `,`；换回后又都是 `，`。同 iOS 的 TB-346。
- **设备**：手工照做。

### TB-94 [P1] 鸿蒙：关掉「记录剪贴板历史」，粘贴照常、不记
- **前提**：B0，鸿蒙；系统剪贴板里有文字；没允许读取剪贴板（没声明 `READ_PASTEBOARD` 的包，或刚装好还没允许）。
- **操作**：App 的 **设置 → 剪贴板** 关掉 **记录剪贴板历史**；回到「多行」框，打开剪贴板，点系统的 **粘贴**；再打开剪贴板。到设置里打开它，再看剪贴板。
- **预期**：关着时面板说要在设置中开启，「粘贴」照样上屏；打开后「最近」是空的，没有刚才粘贴的。

### TB-96 [P1] 鸿蒙：键盘刚起来就在网址框里，剪贴板的搜索和切词照样能用
- **前提**：B0，鸿蒙；「最近」里有一条「今天 hello」。
- **操作**：杀掉 App 和键盘，重开 App，直接点「网址」框；打开剪贴板，点 **搜索**，打 j t；关掉搜索，长按那一条点 **切词**。
- **预期**：搜索按拼音找到它；切词切成「今天」和 hello 两块。

### TB-95 [P1] 鸿蒙：工具栏的按钮和 ⋯
- **前提**：B0，鸿蒙。
- **操作**：看没打字时的工具栏；点 **›**；点 **⋯**，再点一次；点 **收起键盘**。
- **预期**：左边是 ›，右边有表情和收起键盘；点 › 后多出剪贴板和 ⋯；⋯ 打开的面板里有快速输入、主题、输入法设置、设置，再点 ⋯ 回到键盘；点收起键盘后键盘收起。

### TB-110 [P1] iOS：没打字时的工具栏，按钮不挪位置
- **前提**：B0，iOS。
- **操作**：点栏左边的 ›；打 nihao，点空格，点联想右边的 ×；点 ⋯、**键盘**、**九键**，再点 ⋯、**键盘**、**全键盘**；点 **隐藏键盘**。
- **预期**：打字和出联想时按钮让给候选，点 × 后回来，都在原来的位置，⌄ 和 **隐藏键盘** 在同一处；点 › 后多出 **剪贴板** 和 ⋯，**快速输入** 在 ⋯ 里；⋯ 里有 **关闭**；⋯ 里的 **键盘** 能换拼音的键盘，英文里是单词提示；没有语音、手写、撤销、重做和打开 App 的按钮。能用的按钮多到放不下时，⋯ 的位置是展开、隐藏工具栏的菜单键。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testToolbar。

### TB-120 [P1] 鸿蒙：候选栏、⌄ 展开页和联想的 ×
- **前提**：B0，鸿蒙。
- **操作**：打 `shi`；点 ⌄；在展开页里点一个字；点联想右边的 ×。
- **预期**：点完字回到字母键盘；键不动，拼音在键盘上方左边的小条里；栏上只有放得下的候选，没有 ‹ ›；⌄ 在最右、收起展开都在原处；展开页接着栏上的往下排、没有漏的和重的；点哪个字框里就是哪个；× 收掉联想，回到工具栏。

### TB-121 [P2] 鸿蒙：符号面板的标题行
- **前提**：B0，鸿蒙。
- **操作**：点「符」；点栏上的 ←；打 `ni`。
- **预期**：栏上是「← 符号」；点 ← 回到字母键盘，能接着打字。

### TB-122 [P1] 鸿蒙：横屏的候选一个不少
- **前提**：B0，鸿蒙。
- **操作**：竖屏打 `shi`，点 ⌄；转成横屏，再打 `shi`，点 ⌄；展开着转回竖屏。
- **预期**：键盘在横屏照样出来；栏上放得下的比竖屏多，后面的都在 ⌄ 里，两次的候选顺序一样；转屏后展开页接着栏上的重排。

### TB-123 [P2] 鸿蒙：英文点掉联想后打逗号
- **前提**：B0，鸿蒙，换到英文。
- **操作**：打 `hello`，点候选 hello；点联想的 ×；打 `,`。
- **预期**：框里是 `hello, `，和没点 × 时一样。

### TB-124 [P1] 鸿蒙：⋯ 里的简体、繁体，键盘重开后照旧
- **前提**：B0，鸿蒙。
- **操作**：点 **⋯**，看「简体」那一格；点它；回到键盘打 `zhongguo`；杀掉 App 和键盘，重开，回到「普通文本」框打 `zhongguo`；点 **⋯**，再点那一格，打 `zhongguo`。
- **预期**：那一格是「简体」，点后成了「繁体」（面板不关）；候选的第一个是「中國」；重开后那一格还是「繁体」，候选还是「中國」；点回「简体」后候选是「中国」。

### TB-125 [P1] 鸿蒙：英文里没有简繁，滑动的「切简繁」什么也不做
- **前提**：B0，鸿蒙；按键滑动里 g 键上滑设成 **切简繁**。
- **操作**：拼音里 g 键上滑，打 `zhongguo`；换到英文，看 **⋯**，g 键上滑；换回拼音，打 `zhongguo`。
- **预期**：上滑后候选第一个是「中國」；英文的 ⋯ 里没有简体、繁体那一格，上滑什么也不上屏；回到拼音还是繁体（「中國」）。

### TB-126 [P1] 鸿蒙：⋯ 里的「键盘」选 18 键，App 设置页跟着变
- **前提**：B0，鸿蒙。
- **操作**：点 **⋯ → 键盘**，看列出的键盘，点 **18 键**；用 18 键打「你好」；到 App 的 **设置** 看拼音的键盘；在设置页把它改回 **全键盘**，回到框里打 `nihao`。
- **预期**：列表里有全键盘、18 键、14 键、九键，全键盘标为已选；选后键盘换成 18 键，打得出「你好」；设置页显示「18 键」；改回后键盘是全键盘，打 `nihao` 出「你好」。

### TB-127 [P2] 鸿蒙：滑动的「粘贴」没贴上时，提示条给「打开」剪贴板
- **前提**：B0，鸿蒙；按键滑动里 h 键上滑设成 **粘贴**；系统剪贴板里有 `pasted`。
- **操作**：在「普通文本」框 h 键上滑；等 1 秒。
- **预期**：框里贴上了 `pasted`，不出提示；框没贴上的话，提示条说「没贴上？用剪贴板面板里的「粘贴」按钮」，点 **打开** 后剪贴板面板打开。

### TB-301 [P1] 鸿蒙：⋯ 里的中英文标点、全角，标点的选择键盘重开后照旧
- **前提**：B0，鸿蒙。
- **操作**：点 **⋯**，看「中文标点」「半角」两格；点「中文标点」，回到键盘点 **，**；杀掉 App 和键盘，重开，回到「普通文本」框点 **，**，看 **⋯** 里那一格；点「半角」，回到键盘点 **。**；再把两格点回「中文标点」「半角」。
- **预期**：两格是「中文标点」「半角」；点后成了「英文标点」（面板不关），打出的是 `,`；重开后还是 `,`、那一格还是「英文标点」；点「半角」后成「全角」，句号键打出全角的「．」。

### TB-302 [P1] 鸿蒙：打算式和 = 后栏上出结果，点了填在等号后面
- **前提**：B0，鸿蒙。
- **操作**：在「多行」框点 **123**，打 12-3=（- 在左列）；看栏上；点栏上的结果。
- **预期**：栏上显示「= 9」；点后框里是「12-3=9」，栏上的结果没了。

### TB-311 [P1] 鸿蒙：单词提示按钮
- **前提**：B0，鸿蒙。
- **操作**：切到英文，在工具栏或 **⋯** 里找「单词提示」；点它，打 `th`；再点它，打 `th`。
- **预期**：中文时没有这个按钮；第一次点后提示「单词提示：关（逐个字母上屏）」，`th` 直接进框、栏上没有单词；再点后提示「单词提示：开」，打 `th` 栏上有以 th 开头的词。

### TB-312 [P1] 鸿蒙：文本编辑面板
- **前提**：B0，鸿蒙。
- **操作**：打 `nihao` 选「你好」；在工具栏或 **⋯** 里点「文本编辑」；点 ←、⌫；点「全选」「剪切」；点「粘贴」；点栏上的返回。
- **预期**：栏上是「文本编辑」和返回；← 后 ⌫ 删掉「你」，框里剩「好」；全选、剪切后框空、提示「已剪切」；有「粘贴」（测试页没有读剪贴板的权限，系统不给它贴，见 xplat.md §8）；返回后又是键盘。没选文字时点「复制」提示「没有内容可以复制」。

### TB-313 [P1] 鸿蒙：⋯ 里的「不用我的输入习惯」「清掉最近」
- **前提**：B0，鸿蒙。
- **操作**：点 **⋯**，点「不用我的输入习惯」；再点 **⋯** 看那一格，点回来；点「清掉最近」，选「最近 1 小时」，再点「清掉」。再到「密码」框，点 **⋯** → **清掉最近** → **最近 1 小时** → **清掉**。
- **预期**：第一次点后提示「已不用我的输入习惯，在 ⋯ 里恢复」，那一格变成「恢复我的输入习惯」（亮着）；点回后提示「已恢复用我的输入习惯」；清掉最近先列三段时间，再问「清掉最近 1 小时学到的？」，清掉后提示「已清掉」。密码框里也清掉，提示「已清掉」，不说「先解锁手机」（密码框这一步脚本没做，手工看）。

### TB-314 [P1] 鸿蒙：网址/邮箱后缀
- **前提**：B0，鸿蒙。
- **操作**：打开网址框看栏上；换到邮箱框打 a，点栏上第一个；换到文字框，再回邮箱框，删光后打 a。
- **预期**：空网址框栏上先是「https://」；邮箱框打 a 后栏上先是「@qq.com」，点了框里是「a@qq.com」；回来再打 a，栏上先是记住的「a@qq.com」。


### TB-315 [P1] 鸿蒙：剪贴板去链接跟踪、滑选切词、分享、左滑删除
- **前提**：B0，鸿蒙，普通文本框，剪贴板历史开着、「去除链接跟踪」开着（默认）；没允许读取剪贴板（没声明 `READ_PASTEBOARD` 的包，或刚装好还没允许）。
- **操作**：复制 `https://www.google.com/search?q=youmo&utm_source=x`，开剪贴板点 **粘贴**；再开剪贴板看「最近」第一条；长按它点 **切词**，从第一块横着滑到第三块，点上屏；再开剪贴板长按第一条点 **分享**，看系统分享面板，返回；回到输入框开剪贴板，把第一条往左滑走。
- **预期**：粘贴上屏的是复制的原样（带 utm_source）；「最近」里记的是去掉跟踪参数的 `https://www.google.com/search?q=youmo`；滑过的三块按顺序选中，上屏的是这三块连起来的原文；菜单里有「分享」，点了弹出系统的分享面板（经由幽默 App 打开，键盘自己打不开）；左滑后这一条删掉，上方提示「已删除 1 项」带撤销。分享时这一条已经被删（手工难做：在键盘上点分享、App 正起来时在另一处删掉同一条），App 提示「这一条已经删除」，不弹分享面板；做不出时按设备上不可达记。同安卓 ClipboardWindow 和 ClipboardChunksWindow。
- **设备**：分享这一步在模拟器和真机上各手工跑一次（键盘经 App 打开分享，App 只认自己的 uid）。

### TB-340 [P1] 鸿蒙：允许读取剪贴板后，复制的内容自动记下，候选栏提示一键上屏
- **前提**：B0，鸿蒙，声明了 `READ_PASTEBOARD` 的包（发布包，或 `PASTEBOARD=1` 编、用带这项权限的 AGC 调试 profile 签名的包），剪贴板历史开着（默认）。
- **操作**：进 App 的 **设置 → 剪贴板**，系统问要不要允许读取剪贴板时点 **允许**（没弹就点黄色那行「还没允许读取剪贴板…点这里允许」）；回到普通文本框，框里放 `copied by youmo`，键盘开着时全选、复制（Ctrl+A、Ctrl+C），再删掉；看候选栏，点那条提示；开剪贴板看「最近」。
- **预期**：允许后黄色那行不见了；复制后候选栏马上是剪贴板图标加 `copied by youmo`（键盘开着时听剪贴板的变化，照安卓 ClipboardSuggestionUi）；点它，框里是 `copied by youmo`，提示消失；「最近」第一条就是它（没点过「粘贴」也记下了）。键盘收起时复制的，下次弹出时补记，30 秒内复制的才提示；打开「记录剪贴板历史」、允许读取剪贴板之前复制的不补记（用恢复备份或在系统设置里打开的，到下次键盘弹出前复制的也不补记）（ArkTS 单测 ClipRead；模拟器上复制要先点框，键盘就弹出来了，做不出收起时复制）。

### TB-341 [P1] 鸿蒙：长按剪贴板提示切词，30 秒后提示自己消失
- **前提**：同 TB-340，已允许读取剪贴板。
- **操作**：框里放 `while shown` 并复制、删掉；长按候选栏的提示；返回键盘，再复制一次，等 31 秒。
- **预期**：长按打开剪贴板的切词，切出的块是这段文字的；再复制后提示又出来，31 秒后自己消失，候选栏回到工具栏（照安卓 IdleBar 的 30 秒）。

### TB-342 [P1] 鸿蒙：关掉「记录剪贴板历史」就不读剪贴板
- **前提**：同 TB-340，已允许读取剪贴板。
- **操作**：**设置 → 剪贴板** 关掉 **记录剪贴板历史**；在别的输入法里复制 `not read`，切回幽默输入法、点普通文本框，看候选栏，开剪贴板；再回设置打开 **记录剪贴板历史**，回到文本框开剪贴板；再关掉，在别的输入法里复制 `not read 2`，用恢复备份（备份里「记录剪贴板历史」是开的）打开，回到文本框开剪贴板。
- **预期**：关着时候选栏没有剪贴板提示，键盘一次也没读剪贴板（日志里没有读到的记录），面板说要在设置里开启；再打开后「最近」也没有 `not read`（关着时复制的，照安卓不补记）；恢复打开后「最近」也没有 `not read 2`（ArkTS 单测 ClipRead `turnedOnElsewhereACopyMadeWhileTheKeyboardWasDownIsNotTakenIn`）。

### TB-343 [P1] 鸿蒙：工具栏按钮页能滑到分隔线下面，栏右边的按钮也能设
- **前提**：B0，鸿蒙。
- **操作**：**设置 → 工具栏按钮**，往上滑到底；点 **键盘** 的 ↓ 两下，打开它的开关；回到试打字框，看键盘上方的栏；再回这一页点 **恢复默认**。
- **预期**：页面能滑动，分隔线「以下一直显示在栏的右边」、表情、手写、收起键盘和 **恢复默认** 都滑得到（同安卓 ToolbarButtonsFragment 的列表）；键盘挪到分隔线下面并打开后，栏右边表情、手写之外多一个键盘按钮；开关点了就保存，离开再回来照旧；恢复默认后文本编辑、剪贴板开着，右边是表情、手写和收起键盘。

### TB-344 [P1] 鸿蒙：关着「记录剪贴板历史」时复制、其间键盘没弹出，打开后也不补记
- **前提**：同 TB-340，已允许读取剪贴板；装着另一个输入法（模拟器上是系统自带的）。
- **操作**：**设置 → 剪贴板** 关掉 **记录剪贴板历史**；把当前输入法换成另一个输入法，在别的 App 的输入框里复制 `while off`（弹出的是那个输入法，幽默输入法一直没弹出）；回 **设置 → 剪贴板** 打开 **记录剪贴板历史**；换回幽默输入法，点普通文本框，看候选栏，开剪贴板；再复制 `after on`，看候选栏和「最近」。
- **预期**：打开后点框时候选栏没有 `while off` 的提示，「最近」里也没有它（打开开关之前复制的不补记，键盘其间没弹出过也一样）；`after on` 照常提示并记进「最近」。
- **鸿蒙**：单测 `harmony/entry/src/test/ClipRead.test.ets` 的 `aCopyMadeBeforeTheAppTurnedItOnIsNotTakenIn`；设备上照上面的步骤手工跑（模拟器上复制要先点框，所以换成别的输入法再复制，同 TB-342；脚本待加）。

### TB-350 [P1] 鸿蒙：没允许读取剪贴板时复制的，在系统设置里允许后也不补记
- **前提**：同 TB-340，已允许读取剪贴板；装着另一个输入法（模拟器上是系统自带的）。
- **操作**：在系统 **设置** 里把幽默输入法的「读取剪贴板」权限关掉；先点一下普通文本框，让幽默输入法在权限关着时弹出一次（键盘只有弹出时才看得到权限关了）；再把当前输入法换成另一个输入法，在别的 App 的输入框里复制 `before grant`；回系统 **设置** 把这项权限打开；换回幽默输入法，点普通文本框，看候选栏，开剪贴板看「最近」；再复制 `after grant`，看候选栏和「最近」。
- **预期**：允许后点框时候选栏没有 `before grant` 的提示，「最近」里也没有它（允许之前复制的不补记，在系统设置里允许的也一样，只要权限关着时键盘弹出过一次；一次也没弹出过的会补记，见 docs/settings.md 剪贴板一节）；`after grant` 照常提示并记进「最近」。
- **鸿蒙**：单测 `harmony/entry/src/test/ClipRead.test.ets` 的 `turnedOnElsewhereACopyMadeWhileTheKeyboardWasDownIsNotTakenIn`（没允许时复制、允许后不补记）、`aCopyOfNoKnownTimeFoundAsItComesOnIsNotTakenIn` 和 `aCopyOfNoKnownTimeSeenWhileOffIsNotTakenInByTheNextProcess`（剪贴板没给复制时间时也不补记，键盘进程重起后也不）；设备上照上面的步骤手工跑（同 TB-344 换成别的输入法再复制）。

### TB-345 [P1] iOS：只带格式文字（HTML、RTF）的复制也能粘贴、收进「最近」
- **前提**：B0，iOS，开着完全访问，「从其他 App 粘贴」设为「允许」。
- **操作**：在 Mac 上只往粘贴板写 HTML（不带纯文字）：`osascript -l JavaScript -e 'ObjC.import("AppKit"); const p = $.NSPasteboard.generalPasteboard; p.clearContents; p.setStringForType("<b>粗体</b>字", "public.html")'`；模拟器开着 Simulator 的 **Edit → Automatically Sync Pasteboard**，点一下模拟器窗口让它同步过去（真机：用「通用剪贴板」从这台 Mac 带过去）；回到幽默输入法的普通文本框，打开剪贴板面板，点 **粘贴**。不要用 Safari、备忘录复制粗体字来做：它们同时放了纯文字，走的是纯文字那一支，测不到这里。
- **操作（两项）**：再往粘贴板写两项，第一项只有一张图的 HTML、第二项是带字的 HTML：`osascript -l JavaScript -e 'ObjC.import("AppKit"); const p = $.NSPasteboard.generalPasteboard; p.clearContents; const a = $.NSPasteboardItem.alloc.init; a.setStringForType("<img src=\"a.png\">", "public.html"); const b = $.NSPasteboardItem.alloc.init; b.setStringForType("<b>第二项</b>", "public.html"); p.writeObjects($([a, b]))'`，同上同步过去，打开剪贴板面板点 **粘贴**。同步过去的只剩一项时（看 `UIPasteboard.general.numberOfItems`，或真机上用「通用剪贴板」），这一步记为设备上不可达。
- **预期**：框里是「粗体字」（没有标签），「最近」第一条也是「粗体字」；不提示「没读到：系统没允许，或里面没有文字」。超过约 30 万字节的 HTML 照旧说太长。两项时框里是「第二项」：第一项读不出字就读下一项，不说没读到。
- **iOS**：手工照做（XCUITest 待加）。

### TB-128 [P1] iOS：⋯ 里的「键盘」
- **前提**：B0，iOS。
- **操作**：点 ⋯，点 **键盘**；点 **18 键**；再点 ⋯、**键盘**、**全键盘**。
- **预期**：列出拼音能用的键盘（全键盘、18 键、14 键、九键、注音九键、注音全键盘，和用在拼音上的自己的布局），用着的标出来；点了马上换成那种键盘，设置页的 **拼音键盘** 跟着变。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testChooseKeyboard。

### TB-129 [P1] iOS：⋯ 里的简体/繁体、半角/全角、中文标点/英文标点
- **前提**：B0，iOS。
- **操作**：点 ⋯，点 **简体**；打 zhongguo，点「中國」；点 ⋯，点 **繁体**；点 **中文标点** 两次。
- **预期**：三个开关写着现在的样子，点了就变；繁体时候选是「中國」；键盘重开后简繁照旧（存在 `config/conf/chttrans.conf`，备份带走）；英文里没有这三个。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testToggles。

### TB-346 [P1] iOS：换成英文标点后，键面、气泡和长按也是英文标点
- **前提**：B0，iOS；「普通文本」框，拼音。
- **操作**：看逗号键的键面，按住它看气泡和长按弹出的字符，点一下；点 ⋯，点 **中文标点** 换成英文标点，回到键盘再看一遍、点一下；再换回中文标点看一遍。
- **预期**：中文标点时键面、气泡、长按都是 `，`，打出 `，`；换成英文标点后马上都变成 `,`，打出 `,`，显示的和打出的一样；换回后又都是 `，`。
- **iOS**：手工（键面跟着引擎的标点表，开关一换就重读）。

### TB-130 [P1] iOS：文本编辑面板（只有能做的那几个键）
- **前提**：B0，iOS，「普通文本」框里打出「你好」。
- **操作**：展开工具栏，点 **文本编辑**；点 **←**，点 **⌫**；点 **⇥**，点 **⌫**；没选中文字时点 **复制**；点左上角 **‹**。
- **预期**：面板盖住按键，左边是 ← →（按住一直走）和 ⇤ ⇥，右边是剪切、复制、粘贴、⌫；没有 ↑ ↓、选择、全选（键盘扩展不能按行移、不能选文字，xplat.md §8）。← 后 ⌫ 删掉「你」剩「好」，⇥ 后 ⌫ 删掉「好」；没选中时复制说「先选中文字」；‹ 回到字母键盘。在 App 里选中的文字，剪切、复制照常（同 c、x 下滑）。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testTextEditing。

### TB-131 [P1] iOS：「不用我的输入习惯」「清掉最近」在 ⋯ 和工具栏上
- **前提**：B0，iOS。
- **操作**：点 **⋯**，点「不用我的输入习惯」，回 App 打开 **词库与短语** 看「用我的输入习惯」开关，再回键盘点回来；点「清掉最近」，选「最近 1 小时」，再点「清掉」。在 App 的 **按键 → 工具栏按钮** 勾上这两个，回到框里展开工具栏，点「不用我的输入习惯」两次。
- **预期**：同 TB-313：第一次提示「已不用我的输入习惯，在 ⋯ 里恢复」，那一格变成「恢复我的输入习惯」（亮着），App 里那一页的开关是关的（每次出现都重读）；点回后提示「已恢复用我的输入习惯」；清掉最近先列三段时间和取消，再问「清掉最近 1 小时学到的？」（写明自己做的不撤、清掉以后不能再「退回恢复前」），点「清掉」后提示「已清掉」，回到键盘；上次恢复留下的旧文件还在时再提示可以去「备份与恢复」删。（手工、需造失败）丢掉恢复前的撤销失败时，清掉后另提示「「备份与恢复」里的「撤销上次恢复」可能带回清掉的内容，先别用它」；B0 上不出现。工具栏上的两个按钮和 ⋯ 里的一样（习惯关着时按钮亮起），⋯ 里照样还有这两格。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testHabitsButtons。

### TB-132 [P1] iOS：英文里工具栏上的「单词提示」
- **前提**：B0，iOS，按 TB-131 在工具栏按钮里勾上 **单词提示**。
- **操作**：拼音下展开工具栏看；换到英文，展开工具栏，点 **单词提示**；打 teh；删掉，再点 **单词提示**。
- **预期**：拼音下没有这个按钮；英文下有，读「单词提示：开」；点了提示「单词提示：关（逐个字母上屏）」、图标变成关着的样子，打 teh 没有候选，字母原样上屏；再点提示「单词提示：开」。密码框、网址框、邮箱框和关了拼写检查的框里不出（同安卓）。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testHabitsButtons。

### TB-320 [P1] 鸿蒙：单手模式缩到一边，换边、退出单手模式
- **前提**：B0（竖屏），鸿蒙。
- **操作**：在工具栏 **⋯** 里点 **单手模式**；点旁边空白里的箭头；再点斜箭头；再在 ⋯ 里点 **单手模式**，点 n i h a o 空格，然后点斜箭头。
- **预期**：整个键盘（按键连同工具栏、候选栏，符号、表情面板和剪贴板也一样）缩到屏幕宽度约八成，靠右；空出的左边有「←」和斜箭头两个按钮（读「移到左边」「退出单手模式」）；单手时字照常打出，框里是「你好」；点「←」后键盘换到左边，按钮到右边（读「移到右边」）；斜箭头点了恢复全宽；再开单手，键盘回到左边（换过的边记住了）。⋯ 里 **单手模式** 开着时是亮的。

### TB-321 [P1] 鸿蒙：悬浮键盘浮在应用上，拖到哪停在哪，下次还在原处
- **前提**：B0（竖屏），鸿蒙。
- **操作**：在工具栏 **⋯** 里点 **悬浮键盘**；按住键盘最下面的拖动条往屏幕上半部分拖，松手；点 n i 空格；点系统返回收起键盘，再点「普通文本」框。
- **预期**：键盘变窄（约屏幕宽度七成，不小于 300 vp）、浮在页面上，最下面是一条窄的拖动条（中间一根短横条，左边调大小的斜双箭头，右边往下到底的箭头）；拖到哪里就停在哪里；字照常打出「你」；重新弹出后还在拖到的地方。⋯ 里 **悬浮键盘** 是亮的，**单手模式** 不在（悬浮时没用）。

### TB-322 [P1] 鸿蒙：悬浮键盘调大小、放回底部
- **前提**：B0（竖屏），鸿蒙，按 TB-321 开着悬浮键盘。
- **操作**：按住拖动条左边的斜双箭头往左上拖，松手；再往右下拖到底；点拖动条右边往下到底的箭头。
- **预期**：往左上拖时键盘变大（右边那个角不动，按键一起放大，最宽到停靠时的宽），往右下拖变小，最小 260 vp；松手后大小记住；点往下的箭头后键盘回到屏幕底部、全宽，⋯ 里 **悬浮键盘** 关着；再开悬浮键盘时是刚调的大小、在原处。

### TB-323 [P1] 鸿蒙：悬浮键盘带阴影和圆角，拖到底边放回底部
- **前提**：B0（竖屏），鸿蒙，按键振动开着。
- **操作**：在工具栏 **⋯** 里点 **悬浮键盘**；按住拖动条往上拖一段，松手；再按住拖动条一直往下拖到屏幕最底下，不松手停一下，然后松手；再在 ⋯ 里点 **悬浮键盘**。
- **预期**：悬浮键盘四角跟按键一样圆，四周有一圈淡淡的阴影；往下拖到最低处时（导航栏上方还空着一条），这条空位里从下往上展开一条蓝框（主题的强调色）并振一下；这时松手，键盘放回底部、全宽，⋯ 里 **悬浮键盘** 关着；再开悬浮键盘，回到往下拖之前停的地方。往下拖没到最低处就松手，键盘停在松手的地方，不放回。

### TB-324 [P1] 鸿蒙：读屏时调整悬浮键盘大小的放大、缩小，调到头振一下
- **前提**：B0（竖屏），鸿蒙 6.1（API 26）以上开着读屏；按 TB-321 开着悬浮键盘。
- **操作**：读屏焦点移到拖动条左端的「调整悬浮键盘大小」，打开操作菜单，选 **放大**，多选几次；再选 **缩小** 多次。不开读屏时：按住斜双箭头一直往左上拖到不再变大，再往右下拖到不再变小。
- **预期**：每选一次键盘大一成（或小一成），右边那个角不动；到最大时读「已是最大」，到最小时读「已是最小」，并振一下；手指拖到最大、最小时也各振一下（跟随"按键振动"设置）。鸿蒙 6.0（API 20–24）的读屏没有自定义操作，菜单里没有放大、缩小（见 xplat.md §8）。

### TB-325 [P1] 鸿蒙：悬浮键盘拖动条放上面、始终显示悬浮条
- **前提**：B0（竖屏），鸿蒙。
- **操作**：设置 → 外观里把 **悬浮键盘拖动条** 选成「上面」，打开 **始终显示悬浮条**；回到「普通文本」框；看键盘；长按键盘最上面那条中间的短横，不松手往上拖一段再松手；点拖动条右边往下的箭头；最后把两项改回去。
- **预期**：停在底部的键盘最上面多了一条（中间一根短横，没有按钮），按键行高度不变，整个键盘高出这一条；长按短横时振一下，键盘缩成悬浮键盘停在手指下面，接着跟着手指走，松手停在那里；悬浮时拖动条在键盘最上面（比工具栏深一点，深色主题浅一点），右边的箭头放回底部；单手模式时这一条也缩到键盘那一边。

### TB-326 [P1] 鸿蒙：网页里的邮箱框、网址框照框的类型出键盘
- **前提**：B0，鸿蒙 UAT 包（`--ps uat web-email`、`web-url` 打开只有一个 `type=email`、`type=url` 框的网页）。
- **操作**：分别打开这两个网页，点框。
- **预期**：ArkWeb 把 `type=email` 报成邮箱框、`type=url` 报成网址框（同安卓 WebView）：邮箱框的键盘有 @ 和后缀键，网址框有 / 和后缀键；普通网页框两样都没有。

### TB-370 [P1] 工具栏的按键音、振动开关
- **前提**：B0；**设置 → 按键 → 工具栏按钮** 里勾上 **按键音**、**振动**；**按键音**、**按键时振动** 都是「跟随系统」；系统设置里触摸提示音、触摸振动开着。
- **操作**：展开工具栏，看两个图标，点 **按键音**；打几个字；再点一下；点 **振动**；回设置页看这两项。把两项改回「跟随系统」，系统里关掉触摸提示音，回到键盘看 **按键音** 的图标，点一下。
- **预期**：图标先是开着的；第一次点后提示「按键音：关」，图标变成打叉的喇叭，打字没声音；再点提示「按键音：开」，图标变回喇叭，设置页是「启用」；点振动提示「振动：关」，图标是打斜线的手机，设置页「按键时振动」是「禁用」。系统触摸提示音关着时图标是打叉的喇叭（键本来就不响），点一下提示「按键音：开」、设置页是「启用」，打字有声音。⋯ 面板里放不下的这两个按钮同样亮/不亮。鸿蒙版一样（看系统的按键音、触感反馈开关）；iPhone 读不到系统的开关：「跟随系统」的振动图标是关着的，点一下是「振动：开」；按键音图标是开着的，点一下是「按键音：关」（鸿蒙、iPhone 手工照做）。
- **JVM**：`FeedbackButtonsUatTest.theBarsSoundAndVibrationFlipTheSettingsAndSaySo`、`FeedbackButtonsUatTest.withTheSystemsOffFollowingItIsDrawnOffAndTheFirstTapTurnsItOn`；设备上冒烟一遍。
