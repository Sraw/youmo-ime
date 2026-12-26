# 16 横屏与分体键盘

区域代号 `LS`。设备横过来宽度至少 600 dp（多数手机横屏是 700–930 dp；可以用 `adb shell wm size` 和 `wm density` 算：宽 px ÷ (dpi / 160)）。

## 分体

### LS-01 [P0] 横屏自动分体
- **前提**：B0-横屏。
- **操作**：看键盘。
- **预期**：字母键分成左右两半，每半每行 5 个键：左 `q w e r t` / `a s d f g` / `⇧ z x c v`，右 `y u i o p` / `g h j k l` / `v b n m ⌫`；中间留空；G、V 两边各一个；底排的空格横跨中间。两半的键一样宽，各自从屏幕边缘排到中间的空白。
- **JVM**：`LandscapeUatTest.landscapeSplitsTheLetters`（851×393 dp：两边各 5 键、G V 两边都有、键一样宽、空格跨中间；图）；设备上不跑，横屏打字看 LS-03。
- **鸿蒙**：设备脚本 LC-80（转成横屏后两半的键、宽度、空格）。
- **iOS**：harness 的 `SplitHarnessTests.testTheLettersGoInTwoHalvesSidewaysAndBothType`。

### LS-03 [P0] 分体时左右两半都能打字
- **前提**：B0-横屏。
- **操作**：用左半边点 w，右半边点 o，右半边点 m，左半边点 e，右半边点 n，点空格。
- **预期**：框里是「我们」（或 `women` 的首选）。
- **JVM**：`LandscapeUatTest.bothHalvesType`（w、e 在左半，o、m、n 在右半，依次送 w o m e n 和空格）；设备上留作冒烟（真引擎把 women 出成「我们」，两半的触摸走真窗口）。
- **iOS**：harness 的 `SplitHarnessTests.testTheLettersGoInTwoHalvesSidewaysAndBothType`。

### LS-04 [P1] 两边的 G、V 一样
- **前提**：B0-横屏，切到英文。
- **操作**：点左半边的 g；点右半边的 g；点左半边的 v；点右半边的 v。
- **预期**：候选最左是「ggvv」（或改正后的词，右边紧挨着原样 ggvv）：两边的 g、v 打出的字母相同。
- **JVM**：`LandscapeUatTest.bothGsAndVsTypeTheSame`（英文、两边的 g 发出同一个键、两边的 v 也是；候选由引擎出）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheHalvesTypeAsTheWholeDoes`。

### LS-05 [P1] 分体时滑动和长按照常
- **前提**：B0-横屏。
- **操作**：在右半边的 o 上向上滑；长按左半边的 q 选 `Q`。
- **预期**：框里是「9Q」。
- **JVM**：`LandscapeUatTest.swipeAndLongPressOnTheHalves`（右半边 o 上滑发出 9、左半边长按 q 选 Q 发出 Q；上屏由引擎做）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheHalvesTypeAsTheWholeDoes`。

### LS-09 [P1] 改设置马上生效
- **前提**：B0-横屏，键盘是分体的。
- **操作**：展开工具栏点 **…** → **主题**（进到外观），**大小与样式 → 横屏键盘样式** 选"普通"，返回测试页点「普通文本」框。
- **预期**：键盘不再分体，不用重启应用。
- **JVM**：`LandscapeUatTest.splitOffTakesAtOnce`（横屏键盘样式改"普通"后回到框里不再分体，G 只有一个）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheDockIsKeptAndFollowsTheSettings`。

### LS-10 [P1] 设置页的预览跟着分体
- **前提**：B0-设置，设备横屏。
- **操作**：打开 **外观**，看上面的键盘预览；再进 **大小与样式** 看预览。
- **预期**：预览是分体的，样子和测试页里横屏的键盘一样（键的宽窄比例一致，不是挤在一起的细长键）；把"横屏键盘样式"改成"普通"后预览马上变成不分体。
- **JVM**：`LandscapeUatTest.thePreviewSplitsToo`（横屏外观页的预览分体（两个 g）、改"普通"马上不分体；图）；设备上不跑。

### LS-13 [P1] 网址框的分体键盘底排
- **前提**：B0-横屏，点「网址」框。
- **操作**：看底排，点 **.com**。
- **预期**：底排有 `/`、`.`、`.com`，空格横跨中间；框里是「.com」。
- **JVM**：`LandscapeUatTest.addressFieldSplitBottomRow`（网址框分体底排有 / . .com、空格跨中间，点 .com 上屏）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheHalvesTypeAsTheWholeDoes`。

## 分体时其他面板靠边

### LS-14 [P1] 数字键盘靠右，带工具栏
- **前提**：B0-横屏（分体时其他面板为默认"靠右"）。
- **操作**：点 **123**。
- **预期**：数字键盘缩成单手宽（大约竖屏手机的宽度），靠屏幕右边；它上面的工具栏也跟着缩到同样宽度、同样靠右；左边是空白，空白中间有一个指向左的箭头。
- **JVM**：`LandscapeUatTest.numbersAtTheRightWithTheirBar`（数字键盘单手宽靠右、工具栏同宽靠右、左边空白里有"移到左边"；图）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testThePanelsFollowTheLettersTheyWereOpenedFrom`。

### LS-15 [P1] 点箭头换到另一边
- **前提**：B0-横屏，点了 **123**，数字键盘靠右。
- **操作**：点左边空白里的箭头；点 **返回** 回字母；转成竖屏再转回横屏；点 **123**；再到 **外观 → 大小与样式** 看 **分体时其他面板**。
- **预期**：数字键盘和工具栏移到左边，箭头出现在右边空白里并指向右；回字母、转屏以后再点 **123**，数字键盘还在左边；**分体时其他面板** 变成"靠左"。
- **JVM**：`LandscapeUatTest.theArrowMovesItAcrossAndItStays`（点箭头移到左边、箭头换到右边；回字母、重建键盘（转屏）后数字键盘仍在左；设置值变成"靠左"）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheDockIsKeptAndFollowsTheSettings`。

### LS-16 [P1] 回到字母键盘又铺满并分体
- **前提**：B0-横屏，点了 **123**。
- **操作**：点 **返回**。
- **预期**：回到分体的字母键盘，工具栏铺满整个宽度，没有箭头。
- **JVM**：`LandscapeUatTest.lettersAgainFullAndSplit`（回字母后分体、工具栏铺满、没有箭头）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testThePanelsFollowTheLettersTheyWereOpenedFrom`。

### LS-17 [P1] 符号面板靠边
- **前提**：B0-横屏。
- **操作**：点 **符**；点一个符号。
- **预期**：符号面板靠右、单手宽，分类列在左边，符号排成几列能点到；点了符号后框里出现它，回到分体字母键盘。
- **JVM**：`LandscapeUatTest.symbolsAtTheSide`（符号面板靠右单手宽，点一个符号上屏并回到分体字母；图）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testThePanelsFollowTheLettersTheyWereOpenedFrom`。

### LS-18 [P1] 表情面板靠边
- **前提**：B0-横屏。
- **操作**：点工具栏的笑脸。
- **预期**：表情面板靠右、单手宽，能上下滑、点表情能打出。
- **JVM**：`LandscapeUatTest.emojiAtTheSide`（表情面板靠右单手宽，点表情上屏）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testThePanelsFollowTheLettersTheyWereOpenedFrom`。

### LS-19 [P1] 剪贴板面板靠边
- **前提**：B0-横屏，复制过一段文字。
- **操作**：展开工具栏，点剪贴板。
- **预期**：剪贴板面板靠右、单手宽，点条目能粘贴，粘贴后回到分体键盘。
- **JVM**：`LandscapeUatTest.clipboardAtTheSide`（剪贴板面板靠右单手宽，点条目粘贴后回到分体键盘）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testThePanelsFollowTheLettersTheyWereOpenedFrom`。

### LS-20 [P1] 九键靠边
- **前提**：B0-横屏，在 **输入法 → 拼音** 里把 **键盘** 选成「九键」。
- **操作**：点 6 4 4 2 6，点空格。
- **预期**：九键靠右、单手宽，工具栏 / 候选栏也同宽靠右；框里是「你好」。
- **JVM**：`LandscapeUatTest.nineKeysAtTheSide`（九键靠右单手宽，点 6 4 4 2 6 发出 5 个键，候选栏同宽靠右；「你好」由引擎出（T9 的 A 类）；图）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheDockIsKeptAndFollowsTheSettings`。


### LS-22 [P1] 选"铺满"
- **前提**：B0-设置，**分体时其他面板** 选"铺满"；转横屏，回测试页点「普通文本」框。
- **操作**：点 **123**。
- **预期**：数字键盘铺满整个宽度，没有箭头。
- **JVM**：`LandscapeUatTest.fullWidthTakesTheWholeWidth`（"铺满"时数字键盘铺满、没有箭头）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testThePanelsFollowTheLettersTheyWereOpenedFrom`。

### LS-23 [P1] 两种样式都是普通时"分体时其他面板"不可用
- **前提**：B0-设置，**竖屏键盘样式**、**横屏键盘样式** 都选"普通"。
- **操作**：看 **分体时其他面板**。
- **预期**：这一项是灰的，点不了。
- **JVM**：`LandscapeUatTest.dockGreyedWhenSplitIsOff`（两种样式都普通时"分体时其他面板"不可用）；设备上不跑。

### LS-24 [P1] 竖屏时面板照旧铺满
- **前提**：B0（竖屏，竖屏键盘样式为默认的普通）。
- **操作**：点 **123**；再点 **符**。
- **预期**：都铺满宽度，没有箭头。
- **JVM**：`LandscapeUatTest.portraitPanelsFull`（竖屏数字键盘、符号面板铺满、没有箭头）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testUprightItSplitsOnlyWhereChosen`。

### LS-24a [P1] 竖屏键盘样式选分体时面板铺满
- **前提**：B0-设置，**竖屏键盘样式** 选"分体"，**分体时其他面板** 为"靠右"；竖屏手机回测试页点「普通文本」框。
- **操作**：点 **123**；再点 **符**。
- **预期**：字母键盘分体，但数字键盘和符号面板都铺满宽度，没有箭头。
- **JVM**：`LandscapeUatTest.portraitAlwaysSplitPanelsFull`（竖屏键盘样式分体时字母分体，数字键盘、符号面板铺满、没有箭头）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testUprightItSplitsOnlyWhereChosen`。

### LS-25 [P1] 靠边时数字框直接出靠边的数字键盘
- **前提**：B0-横屏。
- **操作**：点「数字」框。
- **预期**：弹出的数字键盘靠右、单手宽，工具栏同宽。
- **JVM**：`LandscapeUatTest.numberFieldDocked`（横屏数字框直接出靠右的数字键盘、工具栏同宽）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheDockIsKeptAndFollowsTheSettings`。

## 横屏其他

### LS-27 [P1] 横屏高度
- **前提**：B0-设置，**键盘高度** 选"很高"。
- **操作**：转横屏，回测试页点「普通文本」框。
- **预期**：键盘上方给应用留出至少 120 dp（输入法窗口里栏的上边到窗口顶），按键被压矮，但每行不矮于 36 dp。（高度随设置变由 ST-10 管；底线的算法由 `KeyboardHeightCapTest` 钉住，各种机型的数见 LS-47–51。）
- **JVM**：`LandscapeUatTest.tallestLeavesTheApp120dp`（"很高"时栏上方至少 120 dp、键区至少 4 × 36 dp；图）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheTallestSidewaysLeavesTheAppRoom`。

### LS-28 [P1] 横屏时打字照常出候选
- **前提**：B0-横屏。
- **操作**：点 n i h a o。
- **预期**：候选栏横跨整个宽度，第一个是「你好」。
- **JVM**：`LandscapeUatTest.candidatesAcrossTheWidth`（假候选横跨整个宽度、第一个是「你好」）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheHalvesTypeAsTheWholeDoes`。

### LS-29 [P1] 分体时双拼没有 `;` 键，ing 用 L 的长按
- **前提**：B0-横屏，确认是分体键盘；输入法切到双拼，方案选"微软"。
- **操作**：看右半边第二行 L 的右边；点 x，长按 l，在弹出里选 `;`，看候选。
- **预期**：分体时没有单独的 `;` 键，L 和这一行其他键加宽补满，行尾没有空隙；长按 l 选 `;` 被当作韵母 ing，候选里有「性」「星」等读 xing 的字，不打出分号。什么都没打时选 `;` 照旧打出「；」；自己改过 L 的列表时，里面的 `;` 照打分号（设成按键的才是 ing）。
- **JVM**：`LandscapeUatTest.splitShuangpinHasNoSemicolonKey`（微软双拼分体时没有 ; 键、L 的右边和上一排对齐、长按 l 的弹出里有分号）、`LandscapeUatTest.splitShuangpinSpellsIngByLsLongPress`（真的引擎：点 y 再选 `;` 出「应」，测试用的小词库里没有读 xing 的字）；Rust `in_halves_ls_own_list_presses_the_semicolon_and_the_users_types_it`；设备上不跑。
- **鸿蒙**：harness 的 `DailyHarness/inHalvesLsListSpellsIng`。
- **iOS**：harness 的 `SplitHarnessTests.testShuangpinsIngIsOnLInHalves`。

### LS-30 [P1] 14 键在横屏、分体、单手、悬浮下
- **前提**：B0-横屏。**输入法 → 拼音** 的「键盘」改成「14 键」，回测试页点「普通文本」框。
- **操作**：看键盘；点 BN UI 看编码行和音节条；转回竖屏，打开单手模式，点 BN UI；关掉单手，打开悬浮键盘，点 BN UI；最后在 **外观** 看主题页的键盘预览，量它的键区高度，和竖屏时停在底部的真键盘比。
- **预期**：横屏分体时 14 键整块靠一边，一个拇指宽（和九键一样），编码行和音节条跟着它；单手、悬浮下也一样，编码行和音节条随键盘一起放。主题页键盘预览的键区和真键盘的键区一样高（相差不超过 3dp；预览画的是全键盘，按 18dp 的编码行算键盘高度的上限，竖屏碰不到上限）。
- **JVM**：`LandscapeUatTest.theFourteenKeysAtTheSideWithTheirCodeRow`（横屏分体 14 键靠一边不到半宽，编码行和音节条在它上方，金图 keys14_side）、`LandscapeUatTest.theFourteenKeysOneHandedFloatingAndAsTheThemesPreviewHasThem`（单手、悬浮时编码行和音节条随键盘；主题页预览键区和真键盘差不超过 3dp）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheFourteenAndEighteenKeysDock`。

### LS-31 [P1] 双拼 18 键在横屏下
- **前提**：B0-横屏。添加"双拼"，**输入法 → 双拼** 的「键盘」改成「18 键」，回测试页点「普通文本」框，换到双拼。
- **操作**：看键盘；点 BN IO 看编码行和音节条。
- **预期**：横屏分体时 18 键和 14 键一样整块靠一边，三行齐全，编码行和音节条跟着它；点 BN IO 后音节条里有 ni。
- **JVM**：`LandscapeUatTest.theEighteenKeysAtTheSideAsTheFourteen`（18 键靠一边、三行齐全，编码行和音节条跟着，音节条有 ni，金图 keys18_side）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testTheFourteenAndEighteenKeysDock`。

### LS-32 [P1] 横屏：词卡左右两列，从词卡点开的字卡也是两列；悬浮键盘一列
- **前提**：B0-横屏，「普通文本」框。
- **操作**：打 yinhang，长按「银行」，点读音行，点「行」；换悬浮键盘再做一遍。
- **预期**：停靠时词卡左边是整词和字行，右边是上屏、复制；点开的字卡也是两列，「‹ 银行」在左列顶上。横屏展开后菜单项在卡下面，往下滑；菜单的滚动条一直显示（不淡出）。悬浮键盘上都是一列。
- **JVM**：app `CandidateMenuUatTest.inLandscapeTheWordCardIsTwoColumnsWithLinesUnderIt`（图 `word_card_land`）、`CandidateMenuUatTest.onTheFloatingKeyboardTheWordCardIsOneColumn`；设备上不跑。

## 宽屏算横屏（折叠屏、平板竖拿）

屏幕宽 600 dp 以上，横拿竖拿都算横屏。没有折叠屏时，用 `adb shell wm size 1767x2208` 加 `wm density 420`（673×841 dp，展开竖拿）、`wm size 1082x2340`（412 dp 宽，外屏）模拟，测完 `wm size reset; wm density reset`；有折叠屏模拟器（`7.6in Foldable`、`pixel_fold`）时用 `adb emu fold` / `adb emu unfold`。

### LS-33 [P1] 折叠屏展开竖拿按横屏排
- **前提**：B0，展开竖拿（673×841 dp）；**键盘高度** 跟随主题（内置主题是标准）。
- **操作**：回测试页点「普通文本」框，看键盘；转成横拿再看。
- **预期**：竖拿时键盘按横屏排：字母分体，间距是横屏的；高度和横拿一样（标准档键区 4 × 56 dp，键盘约 312 dp 含导航条），不是竖屏的 30%（约 252 dp）。
- **JVM**：`WideScreenUatTest.anUnfoldedFoldableUprightIsLaidOutTurned`（673×841 dp 竖拿：横屏、大屏、键区 4 × 56 dp、主题 `@landscape`、自动分体、设置页的一对屏两个都是横屏）、`WideScreenUatTest.theUnfoldedFoldableTurnedIsAsHigh`（841×673 dp 横拿：同样 4 × 56 dp）、`WideScreenUatTest.theExpandedCandidatesTakeTheTurnedColumnsUpright`（展开候选是横屏的 8 列）；设备上看一次（`wm size 1767x2208` + `wm density 420`）。

### LS-34 [P1] 折叠屏外屏、手机竖拿不变
- **前提**：B0，外屏（412 dp 宽）或普通手机竖拿。
- **操作**：回测试页点「普通文本」框，看键盘。
- **预期**：和 0.6.0 一样：竖屏的高度（标准档屏高 30%）、间距，字母不分体。外屏竖拿时九键旁边也不出侧区。
- **JVM**：`WideScreenUatTest.theOuterScreenIsAPhoneUprightAsBefore`（412×891 dp：不是横屏、屏高 30%、没有 `@landscape`、不分体）、`WideScreenUatTest.theOuterScreensExpandedCandidatesTakeTheUprightColumns`（展开候选是竖屏的 6 列）；设备上不跑。

### LS-35 [P1] 打开键盘时折叠、展开马上重排
- **前提**：折叠屏模拟器（或用 `wm size` 在 412 dp 宽和 673 dp 宽之间换），B0，外屏。
- **操作**：点「普通文本」框，打 nihao 不选；展开；再折叠。
- **预期**：展开后键盘马上按横屏排（分体、横屏的高度，九键旁边是 **宽屏时窄键盘旁边** 设的侧区），折叠后回到竖屏的样子；打到一半的拼音和候选都还在（LS-61），不卡、不留旧大小的键盘。
- **设备**：需要折叠屏模拟器或手工换 `wm size`，没写成脚本。无窗口的模拟器上 `adb emu fold`/`unfold` 只改折叠状态、不换屏幕尺寸（Resizable 的 `resize-display` 也不行），换尺寸用 `wm size 884x2208`（外屏）和 `wm size 1768x2208`（内屏），见 073-foldable-work/now.md。

### LS-36 [P2] 平板竖拿算横屏，横屏键盘样式没设过时分体
- **前提**：B0，平板竖拿（或模拟器竖屏 600 dp 以上，比如 `wm size 1600x2560` 加 `wm density 320`，800×1280 dp）；**横屏键盘样式** 没设过（屏宽 ≥ 600 dp 时分体）。
- **操作**：点「普通文本」框，看键盘。
- **预期**：字母分体；高度和平板横拿一样（标准档键区 4 × 56 dp）。宽 599 dp 的竖屏不算横屏、不分体，600 dp 就算。
- **JVM**：`WideScreenUatTest.aTabletUprightIsTurnedAndSplits`（800×1280 dp：横屏、分体、键区 4 × 56 dp）、`WideScreenUatTest.justNarrowerIsUpright`（599 dp：竖屏、不分体，设置页的屏和键盘的一致）、`WideScreenUatTest.sixHundredWideIsTurned`（600 dp：横屏、分体）；设备上不跑。

### LS-37 [P2] 设置页按这块屏的样子画
- **前提**：折叠屏展开竖拿（673×841 dp）。
- **操作**：打开 **按键 → 按键字符和快捷键**，看键帽和「画不下」的灰字；打开 **外观**，把设置和另一个应用分屏，看主题预览。
- **预期**：键帽按横屏的键画（和展开时真键盘一样，上滑、下滑图标选「底部」的画在角上）；两种拿法画得不一样时灰字说「竖拿…，横拿…」。分屏时主题预览按整块屏的键盘画，不按设置页那半块窗口。
- **JVM**：`WideScreenUatTest.theSettingsPreviewInHalfASplitScreenIsTheDisplays`（展开竖拿、设置页窗口只有 336 dp 宽时，预览里的键按显示屏画：横屏、分体，候选栏是横屏的高度，宽是显示屏的）；屏的一对由 `KeyboardScreensTest.eachScreenIsLandscapeAsWideAsItIs` 钉住。设备上用 `wm size` 看一次。

### LS-38 [P2] 展开竖拿：键角和字卡和手机横拿一样
- **前提**：B0，展开竖拿；**滑动图标位置** 的上滑选「底部」。
- **操作**：看字母键；打 `unvzi`（拼音 u 拆字：女子），长按候选「好」看字卡。
- **预期**：上滑的小字画在角上（右上），不画在字母下面；字卡分两栏（读音、例词在左，部首、拆字、笔顺在右），读音显示 3 行后可以滚动。
- **JVM**：`WideScreenUatTest.theLowKeysMarksAndTheCardAsTurned`（673 dp 竖拿时场景是横屏，「底部」改到右上；字卡两栏、读音 3 行）；设备上不跑。

### LS-60 [P0] 展开后九键旁边是数字侧区，侧区的 7 和数字面板的 7 一样
- **前提**：B0，九键；折叠屏展开（673×841 dp）或 Resizable 模拟器的折叠屏尺寸；**分体时其他面板** 靠右，**宽屏时窄键盘旁边** 数字侧区（默认）。
- **操作**：点「普通文本」框；点侧区的 7；点 123 再点 7；返回。
- **预期**：九键靠右，左边贴屏边是数字侧区（左列符号、1–9、符、0、.），两块中间一个换边箭头；两次都上屏 7。点 123 后数字面板照旧靠右、左边空着（面板不出侧区）。
- **JVM**：`FoldableUatTest.aPadBesideTheNineKeysTypesAsTheNumberPad`、`FoldableUatTest.panelsStayDockedWithoutAPad`、`FoldableUatTest.theSideAreaStartsAfterTheSideMargin`；设备上照跑截图。
- **iOS**：harness 的 `SplitHarnessTests.testTheNineKeysDockWithTheNumberPadAndTheArrowMovesThem`。

### LS-61 [P0] 打拼音打到一半折叠、展开，编码还在
- **前提**：同 LS-60。
- **操作**：九键打 nihao 不选；折叠；再展开；选「你好」。
- **预期**：编码和候选都还在，「你好」上屏。应用自己处理尺寸变化（不重建页面）和重建页面、同一个框重新开始的两种都一样；重建后换了别的框（网页里同一页的另一个框也算），编码清掉。内外屏密度不同时也一样。编码行选 **输入框里** 时照旧（编码在框里，重建的页面留不住它）。
- **JVM**：`FoldableUatTest.halfTypedPinyinStaysThroughAFoldAndAnUnfold`、`FoldableUatTest.anAppRemadeForTheFoldKeepsTheCodeForItsSameField`、`FoldableUatTest.aFoldToAScreenOfAnotherDensityKeepsTheCode`；同页另一个框：engine-binding `RustResizedTest.aFieldOfTheSamePageIsAnotherField`。
- **设备**：手动，`wm size` 换外屏、内屏尺寸（测试台的普通文本框会重建页面，`VideoActivity` 的弹幕框不重建）；密度不同用 `wm density` 改（手势导航下 IME 自己画的导航条要到下一次弹出键盘才按新密度算高，差几 dp，看得过去）。

### LS-62 [P0] 按住一个键时折叠：不上屏、不删字
- **前提**：同 LS-60。
- **操作**：按住九键的 ABC 不放，折叠（换成外屏尺寸），再抬手。
- **预期**：什么也没上屏、没删字，抬手后无动作（键盘重建时按着的键被取消）。长按弹出、emoji 肤色开着时折叠也一样：弹出没了、什么也没上屏；候选长按菜单、展开候选开着时折叠：关掉，编码还在。
- **JVM**：`FoldableUatTest.aKeyHeldThroughAFoldTypesNothing`、`aLongPressPopupUpThroughAFoldIsCancelled`、`anEmojiTonePickerUpThroughAFoldIsCancelled`、`theCandidateMenuUpThroughAFoldCloses`、`expandedCandidatesThroughAFoldClose`。
- **设备**：手动，`input motionevent DOWN` 后 `wm size`，再 `UP`。

### LS-63 [P1] 换边按钮：九键和侧区一起换边
- **前提**：同 LS-60。
- **操作**：点两块中间的箭头；退出键盘再进设置页看 **分体时其他面板**。
- **预期**：九键到左边，数字侧区到右边贴屏边；设置页显示靠左。
- **JVM**：`FoldableUatTest.theSwapButtonMovesTheKeysAndThePadTogether`。
- **iOS**：harness 的 `SplitHarnessTests.testTheNineKeysDockWithTheNumberPadAndTheArrowMovesThem`。

### LS-64 [P1] 两侧符号栏：九键居中，左右各一列符号
- **前提**：同 LS-60，**宽屏时窄键盘旁边** 选两侧符号栏。
- **操作**：点左列的「，」。
- **预期**：九键居中，左列 ，。？！符，右列 、：；…123，没有换边箭头；上屏「，」。标点切成半角后左列是 , . ? !，切回来又是中文的。
- **JVM**：`FoldableUatTest.columnsCentreTheNineKeys`、`FoldableUatTest.theSideAreaStartsAfterTheSideMargin`。
- **iOS**：harness 的 `SplitHarnessTests.testSymbolColumnsOrNothingBesideTheNineKeys`。

### LS-65 [P1] 选「空着」：和 0.7.2 一样
- **前提**：同 LS-60，**宽屏时窄键盘旁边** 选空着。
- **预期**：九键靠一边，另一边空着只有换边箭头。
- **JVM**：`FoldableUatTest.noneAndFullLeaveNoSideArea`。
- **iOS**：harness 的 `SplitHarnessTests.testSymbolColumnsOrNothingBesideTheNineKeys`。

### LS-66 [P1] 分体时其他面板选铺满：没有侧区，这一项灰掉
- **前提**：同 LS-60，**分体时其他面板** 选铺满。
- **预期**：九键铺满、没有侧区；**宽屏时窄键盘旁边** 灰掉。
- **JVM**：`FoldableUatTest.noneAndFullLeaveNoSideArea`；灰掉看设置页。
- **iOS**：harness 的 `SplitHarnessTests.testTheDockIsKeptAndFollowsTheSettings`。

### LS-67 [P1] 单手、悬浮开着：没有侧区
- **前提**：同 LS-60，开单手或悬浮。
- **预期**：没有侧区，单手、悬浮照旧。
- **JVM**：`FoldableUatTest.oneHandedOrFloatingHasNoSideArea`。

### LS-68 [P1] 鸿蒙：分体时全键盘分成两半，九键、数字键盘整块靠一边
- **前提**：鸿蒙，B0；横屏键盘样式是分体（展开的折叠屏、平板上没设过就是分体；或恢复带 SPLIT 的安卓备份）。
- **操作**：横拿或展开，点「普通文本」框看全键盘；换九键；点 123。
- **预期**：全键盘字母分成左右两半，中间留空（和安卓一样，场景自己分）；九键、数字键盘不分，整块按 **分体时其他面板** 靠一边，工具栏、候选栏铺满整个宽度；展开候选、剪贴板、表情、符号面板也靠一边，**⋯** 面板、文本编辑铺满。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeyboardActs.splitLettersInHalvesOthersDock；设备上看一次（Mate X7 模拟器展开，截图见 dev/design/073-hm-foldable-report.md）。

### LS-69 [P1] 自定义九键布局也有侧区；侧区的数字键跟数字键盘一起改
- **前提**：同 LS-60，用一个基于九键的自定义布局。
- **操作**：在 **按键字符和快捷键** 的数字键盘页给 7 设长按；长按侧区的 7。
- **预期**：侧区照样在；长按出刚设的。
- **设备**：手动。

### LS-70 [P1] 主题带 layouts/wide-pad.xml：侧区换成主题的
- **前提**：同 LS-60，导入一个带 `layouts/wide-pad.xml` 的主题包。
- **预期**：侧区是主题的那块；换回不带的主题用自带的。
- **设备**：手动。
- **iOS**：harness 的 `SplitHarnessTests.testAThemesOwnNumberPad`。

### LS-71 [P1] 备份往返带上「宽屏时窄键盘旁边」
- **前提**：设成两侧符号栏，导出备份；改回数字侧区；导入。
- **预期**：恢复成两侧符号栏；没有这一项的旧备份不改这一项（恢复前是什么还是什么）。
- **设备**：手动（备份读写按设置表自动带上这一项）。

### LS-72 [P2] 平板尺寸竖拿、横拿都按大屏；切回手机尺寸按手机排
- **前提**：Resizable 模拟器，九键。
- **操作**：在平板、手机尺寸之间切。
- **预期**：平板两个方向都有侧区；手机尺寸横着有（LS-83），竖着没有。
- **JVM**：`FoldableUatTest.aTabletTurnedIsLarge`、`FoldableUatTest.theOuterScreenHasNoSideArea`。

### LS-83 [P1] 普通手机横屏分体：九键旁边也有数字侧区、两侧符号栏
- **前提**：B0，九键，直板手机横拿；**横屏键盘样式** 分体，**分体时其他面板** 靠左，**宽屏时窄键盘旁边** 数字侧区。
- **操作**：点「普通文本」框；点侧区的 7；点换边箭头；设置里改成两侧符号栏再看；改成空着再看。再打开 **横屏时铺到刘海下面**，用有刘海的手机往两边各横一次；换成三键导航再看。
- **预期**：九键靠左，右边贴屏边是数字侧区，中间一个换边箭头，7 上屏，箭头把两块一起换边。两侧符号栏时九键居中，左右各一列标点，没有箭头。空着时和以前一样只有箭头。侧区的键看得清、点得准，不压在刘海、摄像头孔和屏幕侧边的导航键下面。剩下的地方太窄（除去键盘和箭头不到 120 dp）时照旧空着。
- **JVM**：`FoldableUatTest.aPhoneOnItsSideHasThePadToo`、`FoldableUatTest.aPhoneOnItsSideHasTheColumnsToo`、`FoldableUatTest.theSideAreaStaysOffANavigationBarBesideIt`、`FoldableUatTest.noSideKeyGoesUnderACutoutTheKeysReachUnder`；真的刘海在设备上看。
- **iOS**：harness 的 `SplitHarnessTests.testTheDockIsKeptAndFollowsTheSettings`。

### LS-84 [P1] 每个键盘单独设置：只让九键分体，26 键占满宽度
- **前提**：B0，九键，手机横拿；**横屏键盘样式** 普通，**每个键盘单独设置 → 九键 → 横屏** 分体。
- **操作**：点「普通文本」框，按 6、4；点 🌐 切到英文，马上按一个字母；再切回来。然后把总的样式选成分体、九键的横屏选成普通，各看一次。
- **预期**：九键靠一边，旁边是数字侧区；切到英文占满宽度，G 只有一个，马上按的那个字母也打出来，切换时不闪、不重开键盘。反过来时九键占满、英文分成两半。九键选了分体后，**分体时其他面板**、**宽屏时窄键盘旁边** 都能改。五笔等码表用 18 键、14 键、九键时，各按那一种键盘的设置；用 26 键时按 26 键的。
- **JVM**：`BoardStylesUatTest.theNineKeysSplitAloneAndEnglishFillsTheWidthInTheSameView`、`BoardStylesUatTest.aBoardOfItsOwnNormalFillsTheWidthWhileTheRestSplit`、`BoardStylesUatTest.theOtherPanelsAreOfferedForOneBoardsSplit`、`BoardStylesUatTest.aTablesKeysGoByTheirBoardsOwn`。
- **iOS**：harness 的 `SplitHarnessTests.testTheNineKeysAloneSplit`、`SplitHarnessTests.testATablesKeysDockAndGoByTheirBoardsOwn`。

### LS-85 [P1] 每个键盘单独设置：面板跟着当时的字母键盘
- **前提**：LS-84 的设置。
- **操作**：九键上点「123」；切到英文再进数字面板；符号、表情、剪贴板也各从两边进一次。
- **预期**：从九键进的靠一边，从英文进的占满宽度。
- **JVM**：`BoardStylesUatTest.thePanelsGoWithTheLetterKeyboard`。
- **iOS**：harness 的 `SplitHarnessTests.testThePanelsFollowTheLettersTheyWereOpenedFrom`。

### LS-86 [P1] 每个键盘单独设置：单手、悬浮还是一起的，关掉各回各的
- **前提**：LS-84 的设置，九键。
- **操作**：**⋯** 里打开单手模式，再关掉；悬浮键盘同样。
- **预期**：开着时九键、英文都是单手（悬浮），没有侧区；关掉后九键回到分体、英文回到普通。
- **JVM**：`BoardStylesUatTest.oneHandedHoldsForEveryBoardAndGivesEachItsOwnBack`。
- **iOS**：harness 的 `SplitHarnessTests.testOneHandedGoesBackToTheSplit`。

### LS-87 [P1] 每个键盘单独设置：自己的布局用自己的设置
- **前提**：导入一个九键的布局，用在拼音；总的样式普通。
- **操作**：给它的横屏选分体；再只给九键选分体；换一个写了 `on-split="none"` 的；换一个读不出的。
- **预期**：自己选了分体就靠一边、旁边有侧区，英文照样占满；只给九键选时它不跟；写了 `none` 的分体时也占满；读不出、暂用九键的跟九键的设置。自己分组的布局写了 `on-split="split"`、十个键的行写了 `split="halves"` 的，分体时占满宽度、那一行分成两半。
- **JVM**：`BoardStylesUatTest.aUsersNineKeysSplitWhileTheTwentySixStayFull`、`BoardStylesUatTest.aUsersNeverTakesItsBasesOwn`、`BoardStylesUatTest.aLayoutThatDoesNotSplitFillsTheWidth`、`BoardStylesUatTest.groupedKeysThatSplitAreInHalves`、`BoardStylesUatTest.aLayoutNotReadGoesByItsBasesOwn`。
- **iOS**：harness 的 `SplitHarnessTests.testAnImportedLayoutGoesByItsOwnStyle`。

### LS-88 [P1] 每个键盘单独设置：这一页列出哪些键盘；备份带上
- **前提**：两个自己的布局，一个勾了「用在拼音」，一个哪里都没用；拼音用九键。
- **操作**：打开 **外观 → 大小与样式 → 每个键盘单独设置**；九键横屏选分体，导出备份，改回去，导入。
- **预期**：先是 App 的八个键盘，再是勾了的那个布局（名字后面「（自定义）」），没用的不列；在用的写「（在用）」；每行默认「跟着总的设置（…）」；写了 `none` 的布局写「这个布局不分体」。导入后九键又是分体。布局删掉后，它选过的不再让 **分体时其他面板** 能改；中间改过别的键盘，再导入同一个布局，选过的还在。
- **JVM**：`BoardStylesPageTest.theAppsBoardsThenTheUsersAnInputMethodHas`、`BoardStylesPageTest.aBackupBringsEachBoardsOwnBack`、`BoardStylesUatTest.aLayoutDeletedOffersNothingAndItsChoiceIsThereWhenImportedAgain`。
- **鸿蒙**：`Layouts` 的 `eachKeyboardsOwnStyleListsTheAppsThenTheUsersAnInputMethodHas`、`StyleSettings` 的 `each_boards_own_style_is_kept_as_stored_for_rust_to_read`、`KeyboardActs` 的 `splitLettersInHalvesOthersDock`。

## 竖屏、横屏键盘样式

### LS-89 [P1] 鸿蒙：两侧符号栏中间的九键看得见、点得到
- **前提**：鸿蒙，B0-九键，手机横拿；**横屏键盘样式** 分体，**宽屏时窄键盘旁边** 两侧符号栏。
- **操作**：点中间的 5；清掉，点左列最上面的「，」。
- **预期**：5 打出编码；「，」上屏。两列之间的键不被两列盖住。
- **脚本**：`uat/scripts/16-landscape-split.py`。

### LS-39 [P1] 默认：竖屏普通、横屏分体
- **前提**：B0（竖屏、横屏键盘样式都没设过），手机横屏宽 ≥ 600 dp。
- **操作**：竖拿点「普通文本」框看键盘；转到横屏再看；再转回竖屏。
- **预期**：竖拿是普通的整块键盘；横拿分体（G 两边都有）；转回竖屏又是整块。和 0.6.0 默认的样子一样。
- **JVM**：`KeyboardStyleUatTest.notSetTurnedSplits`（没设过、851 dp 宽横屏：分体）、`KeyboardStyleUatTest.notSetUprightIsWhole`（竖屏：整块铺满）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testUprightItSplitsOnlyWhereChosen`。

### LS-81 [P1] 来回转屏：每次都换成当时那个方向的样式（Android 12 及以下）
- **前提**：B0-九键（竖屏、横屏键盘样式都没设过），Android 12 或更低（12L 起系统的做法不同，照样要对），手机横屏宽 ≥ 600 dp。
- **操作**：竖拿点「普通文本」框；转到横屏，点 🌐 切到英文；转回竖屏；收起键盘再点框；再转一个来回。竖拿切回拼音，按 6、4（ni） 不选，再转一个来回。最后把 **横屏键盘样式** 选成"悬浮"，再转一个来回。
- **预期**：横屏时英文分体，每次转回竖屏都是整块的（G 只有一个），高度和转之前一样；打到一半的 ni 和候选还在；选了悬浮后横屏悬浮，转回竖屏停在底部、铺满。
- **JVM**：`KeyboardStyleUatTest.eachTurnIsSeenWhereTheSystemReusesItsConfiguration`（系统把同一个 Configuration 就地改了再给：转两个来回，分体、整块交替，打的拼音不结束）、`KeyboardStyleUatTest.floatingTurnedIsDockedAgainUprightWhereTheSystemReusesItsConfiguration`（横屏悬浮，转回竖屏停靠）；设备上不跑。

### LS-40 [P1] 横屏悬浮、竖屏停靠，各记各的
- **前提**：B0-设置，**竖屏键盘样式** 选"普通"，**横屏键盘样式** 选"悬浮"。
- **操作**：竖拿点「普通文本」框；转到横屏；再转回竖屏；重开手机后再横拿一次。
- **预期**：竖拿停在底部、铺满；横过来是悬浮键盘（用横屏那份大小、位置），不分体；竖回来又停在底部。重开后照旧。（另一条规则只由 JVM 查，前提不同：横屏样式没设过、宽屏上是分体时，在竖屏把竖屏样式改成单手、悬浮，横屏那边的键盘不重建、照旧分体。）
- **JVM**：`KeyboardStyleUatTest.turnedFloatingUprightDockedEachItsOwn`（横屏悬浮、不分体）、`KeyboardStyleUatTest.uprightDockedWhereTurnedFloats`（竖屏铺满）、`KeyboardStyleUatTest.theOtherShapesStyleMakesNothingAnew`（改另一个方向的样式，键盘不重建）；重开手机设备上不跑（样式存在设置里，和别的设置一样）。

### LS-41 [P1] 横屏单手：靠一边，换边，退出回到分体
- **前提**：B0-设置，**横屏键盘样式** 先选"分体"，再选"单手"。
- **操作**：横拿点「普通文本」框；点旁边空白里的箭头；再点斜箭头；转到竖屏看。
- **预期**：横拿时整个键盘约 420 dp 宽靠一边（第一次靠右），不分体；箭头换到另一边；斜箭头读「退出单手模式」，点了回到分体；竖屏照旧是普通的整块。
- **JVM**：`KeyboardStyleUatTest.turnedOneHandedAtTheSideRememberedAndBackToSplit`（横屏单手靠记住的左边、不分体，点「退出单手模式」重建后分体，横屏样式存成分体）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testOneHandedGoesBackToTheSplit`。

### LS-42 [P1] 键盘上切换只改当时那个方向
- **前提**：B0-横屏（横屏样式没设过、分体）。
- **操作**：在「普通文本」打 ni 不选，展开工具栏点 **⋯ → 悬浮键盘**；打开 **设置 → 外观 → 大小与样式** 看两项；回来把悬浮键盘拖回底部；再开悬浮，去系统设置强行停止输入法，回来点框，拖回底部。
- **预期**：变成悬浮时 ni 和候选还在；设置页「横屏键盘样式」是悬浮，「竖屏键盘样式」还是普通；拖回底部回到分体；强行停止后再拖回底部，也回到分体。
- **JVM**：`KeyboardStyleUatTest.floatingFromThePanelIsTheTurnedOnesAndDocksBackToSplit`（⋯ 里点悬浮只写横屏、竖屏没动，打的拼音不结束，拖回底部是分体）、`KeyboardStyleUatTest.afterATurnTheTurnedShapeIsTheOneWrittenAndMadeAnewOnce`（竖屏开、转到横屏后点悬浮写的是横屏，只重建一次）、`KeyboardStyleUatTest.turnedBeforeTheViewIsMadeAnewThePanelWritesTheBuiltShape`（屏已转、视图还没重建时 ⋯ 里点单手，写的是建视图时的竖屏）；强行停止设备上手工（底下那层和样式存在同一处，`KeyboardStyleMigrationAppTest`、`KeyboardStylesTest.theKeyboardsToggleWritesItsShapeOnlyBothKeys` 读写都断言了）。

### LS-43 [P2] 横屏分体时也能单手，打拼音时切换不丢
- **前提**：B0-横屏（分体）。
- **操作**：打 ni 不选；展开工具栏点 **⋯ → 单手模式**；再点一次。
- **预期**：变成单手（约 420 dp 靠一边，不分体），ni 和候选都还在；再点回到分体，ni 还在；竖屏样式不变。
- **JVM**：`KeyboardStyleUatTest.splitToOneHandedAndBackKeepsWhatIsTyped`（分体 → 单手 → 分体，各重建一次，没有 `focusOutIn`/`reset`，只写横屏）；设备上不跑。
- **iOS**：harness 的 `SplitHarnessTests.testOneHandedGoesBackToTheSplit`。

### LS-44 [P2] 折叠屏、平板：内屏两个方向都用横屏键盘样式
- **前提**：折叠屏模拟器或 `wm size` 换成 673×841 dp；**竖屏键盘样式** 选"普通"，**横屏键盘样式** 选"悬浮"。
- **操作**：展开竖拿、展开横拿各点一次框；折叠（或换回 412 dp 宽）再点。
- **预期**：展开时两个方向都是悬浮；折起来（外屏）是普通。
- **设备**：需要折叠屏模拟器或手工换 `wm size`，没写成脚本；展开竖拿读横屏那项由 `KeyboardStylesTest.aWideScreenUprightReadsTheLandscapeOne` 钉住。

### LS-45 [P2] 悬浮键盘正滑回底部时转屏
- **前提**：B0，竖屏开着悬浮键盘（竖屏样式悬浮），横屏样式悬浮。
- **操作**：按住拖动条拖回底部，松手后立刻转屏；转回来。
- **预期**：横过来仍是悬浮（横屏那项不变）；竖回来是停在底部的普通（拖回底部改的是竖屏那项）。不崩、不留两块键盘。
- **JVM**：`KeyboardStyleUatTest.slidingDownAsTheScreenTurnsDocksTheShapeItWasMadeOn`（点放回底部、滑下时转屏：竖屏存成普通，横屏仍悬浮）、`KeyboardStylesTest.aViewMadeOnTheOtherShapeWritesThatOne`；设备上不跑。

### LS-46 [P2] 宽不到 600 dp 的横屏没设过时不分体
- **前提**：模拟器 `wm size 1280x720` 加 `wm density 360`（横屏约 569×320 dp），或 Android 14 以下带三个按钮侧边导航栏的手机横拿；横屏样式没设过。
- **操作**：横拿点框；打开 **设置 → 外观 → 大小与样式** 看 **横屏键盘样式**；选"分体"，回来再点框。
- **预期**：没设过时是普通的整块键盘；设置页显示"普通"；选了分体后分体。
- **JVM**：`KeyboardStylesTest.notSetTurnedUnder600IsNormal`（592 dp 宽横屏没设过：普通）、`KeyboardStylesTest.notSetTurnedFrom600Splits`（640 dp：分体，设置页照实际显示，什么都不存）；设备上不跑。

## 横屏高度（按每行高度，给应用留底线）

横屏键区是 4 行 ×「每行高度」：手机五档 34/41/48/54/59 dp，屏幕短边 600 dp 以上（平板、折叠屏内屏）48/52/56/60/64 dp；键盘上方至少给应用留 120 dp，键被压时每行最矮 36 dp（按布局实际行数），36 dp 优先。量法：`adb shell dumpsys window windows` 里输入法窗口和应用窗口的高，按键的高看截图（`uiautomator dump` 不列画布上的键）。

### LS-47 [P1] 常见手机横屏、标准档：三键导航和手势导航
- **前提**：常见手机（1080×2340@440，393×851 dp），B0；宿主是 webview_shell 打开 uat 的测试页 `fields.html`。
- **操作**：横屏，点 textarea；三键导航、手势导航各看一次；手势导航时打 `nihao` 不选。
- **预期**：三键导航时键盘约 232 dp、每行约 48 dp、应用窗口约 137 dp（网页 innerHeight 约 65）；手势导航时键盘约 249 dp、每行约 40 dp、应用窗口至少 120 dp（网页至少 48）。打拼音时浮在上方的编码行盖住应用最下面 18 dp，输入框所在那一行仍看得见。
- **JVM**：app `ImeRoomViewTest.theAppKeeps120dpUnderTheBar`、`ImeRoomViewTest.theBarsInsetsComingWorkTheKeysOutAgain`（导航条的高后到时按键重算，差 1 dp 以内不重算）；设备上的数是 2026-11-14 在模拟器上量的（API 29/33/34/36，见 061-landscape-height-impl-report），不在每次 UAT 里跑。

### LS-48 [P1] 横屏「很高」
- **前提**：同 LS-47，**键盘高度** 选"很高"。
- **操作**：三键导航、手势导航各看一次。
- **预期**：三键导航每行约 52 dp、应用至少 120 dp；手势导航每行约 40 dp、应用至少 120 dp（"很高"和"标准"一样高：都碰到底线）。
- **JVM**：`LandscapeUatTest.tallestLeavesTheApp120dp`；设备上的数是 2026-11-14 在模拟器上量的（API 29/33/34/36，见 061-landscape-height-impl-report），不在每次 UAT 里跑。

### LS-49 [P1] 折叠屏展开、平板：四个方向一样高
- **前提**：折叠屏展开（`wm size 1767x2208` + `wm density 420`）、平板（`wm size 1600x2560` + `wm density 320`），B0，标准档。
- **操作**：横拿、竖拿各点一次「普通文本」框；**横屏键盘样式** 选普通，再选单手，各看一次；测完 `wm size reset; wm density reset`。
- **预期**：标准档键盘约 312 dp（含导航条），每行约 56 dp，四种方向一样高；选普通、单手时也一样高。
- **JVM**：`WideScreenUatTest.anUnfoldedFoldableUprightIsLaidOutTurned`、`WideScreenUatTest.theUnfoldedFoldableTurnedIsAsHigh`、`WideScreenUatTest.aTabletUprightIsTurnedAndSplits`、`KeyboardAreaTest.aTabletAShortSideOver600IsLargeWhicheverWayHeld`（601×962 dp 平板减掉导航条后仍是大屏）；设备上的数是 2026-11-14 在模拟器上量的（API 29/33/34/36，见 061-landscape-height-impl-report），不在每次 UAT 里跑。

### LS-50 [P2] 小手机横屏：每行最矮 36 dp
- **前提**：`wm size 720x1280` + `wm density 320`（360×640 dp），手势导航，B0。
- **操作**：横屏点「普通文本」框；把 **编码行** 改成「嵌在键盘里」并换成拼音 14 键再看；换成注音再看；再在 Chrome 打开一个全屏网页视频页的输入框（状态栏隐藏）看；测完 `wm size reset; wm density reset`。
- **预期**：每行 36 dp、字正常大小、应用约 104 dp；编码行嵌在键盘里、14 键时每行仍 36、应用约 72 dp；注音每行 36（5 行）、应用约 68 dp；全屏应用里每行约 38、键盘约 240 dp、应用约 120 dp。
- **JVM**：`ImeRoomViewTest.aSmallPhonesZhuyinKeepsItsFiveRows`（注音 5 行 × 36 dp，比 4 行的拼音多占应用）、`LowLandscapeScreenshotTest`（每行 36 dp、28 dp 时符号、表情、剪贴板、语音、展开候选、数字键盘和注音的截图）；设备上的数是 2026-11-14 在模拟器上量的（API 29/33/34/36，见 061-landscape-height-impl-report），不在每次 UAT 里跑。

### LS-51 [P2] 五档依次变高，切样式、转屏不跳
- **前提**：大手机（`wm size 1344x2992` + `wm density 480`，448×997 dp），三键导航，B0。
- **操作**：横屏，**键盘高度** 依次选五档；标准档时在普通、分体、单手之间切换；转屏 20 次（每次回到横屏）。
- **预期**：五档每行依次约 34/41/48/54/59 dp；切样式时高度不变、不跳动；转屏时键盘不先矮后高（不往上滑一截）。
- **JVM**：Rust `turned_a_level_is_a_row_of_the_table`、`turned_the_row_is_the_same_on_every_screen_of_a_kind`；转屏看设备。

## 横屏的展开候选

### LS-52 [P2] 横屏展开候选的底栏
- **前提**：B0；横屏（分体或普通）。
- **操作**：打 shi 展开候选，点 ˊ；上下拖；点一个候选。
- **预期**：底栏在表格和右边一列下面、横跨整页；ˊ 筛候选，这一页留着；拖动翻页；点的候选上屏。
- **再试**：换成悬浮键盘（竖屏、横屏各一次），同样点、拖、点：结果同上。
- **JVM**：`FilterBarUatTest.inLandscapeTheBarIsUnderTheListAndTheKeysAcrossThePage`；悬浮键盘设备上手工。

### LS-53 [P2] 横屏、深色、字号最大时三处都能用
<!-- 061-settings-cards.md §8.2 -->
- **前提**：B0-设置；分别转成横屏、开深色、把系统字号调到最大各做一遍。
- **操作**：进生僻字屏蔽；进按键字符和快捷键；点 a。
- **预期**：横屏：四张卡片一行，键盘卡片一行八张，编辑框打开时三张都收起、三行摘要和「确定」都在屏幕里；深色：卡片的底、边、选中、角标都看得清，字不发灰；
  大字号：键盘卡片 3 列，名字不被切，编辑框开头没有那一大段说明。
- **JVM**：`SettingsCardsLayoutTest.onItsSide`（横屏一行、三张收起、标题行和「确定」在可见区里）；截图 `KeyShortcutsPageScreenshotTest.landscape`、`KeyShortcutsPageScreenshotTest.theLargestFont`、`RareCharsCardsUatTest.theCardsAtNight`、`RareCharsCardsUatTest.theCardsInTheLargestFont`、`RareCharsCardsUatTest.theCardsOnTheSide`；设备上各看一次。

### LS-54 [P1] 横屏分体时剪贴板面板靠边，收藏页能粘贴
<!-- dev/design/063-clipboard-favorites -->
- **前提**：B0，横屏，键盘是分体（靠右）；复制「横屏收藏」。英文界面再看一次。
- **操作**：打开剪贴板面板，长按「横屏收藏」选 **收藏**；看栏；点 **收藏** 标签（截图），点「横屏收藏」。再把 **键盘高度** 调到最矮看一次。
- **预期**：面板在靠边的那一半，栏上 **←**、最近、收藏和垃圾桶都在；收藏页列出它，点了粘贴；矮键盘时也一样；英文界面标签 Recent、Favorites 不截断。
- **JVM**：`LandscapeUatTest.clipboardsTabsAtTheSideAndAFavouritePastes`（靠边、垃圾桶在、收藏页粘贴；图）、`ClipboardFavoritesUatTest.oneHandedTheBarHoldsBothTabsAndTheTrash`（单手时两个标签不截断、垃圾桶在；英文；图）、截图 `LowLandscapeScreenshotTest` 的 `clipboard_28dp`、`clipboard_36dp`；设备上不跑。

### LS-55 [P1] 全屏应用里第一次弹出键盘不盖住输入框
- **前提**：B0，Android 11（API 30）以上（测试台的 `VideoActivity` 要），手势导航（UAT 的模拟器默认是三键导航：`adb shell cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.gestural`，测完换回 `com.android.internal.systemui.navbar.threebutton`），横屏；装了测试台（uat/TESTBED.md 的 `VideoActivity`），用 `--es mode once`（像 B 站：按键盘第一次报的高度摆弹幕框）。幽默输入法的进程先结束（`adb shell 'kill $(pidof <包名>)'`），让这次是新进程里的第一次弹出。
- **操作**：`am start -n org.fcitx.fcitx5.android.testbed/.VideoActivity --es mode once`，点底部的弹幕框，截图；返回收起，再点一次，截图；`adb logcat -s Testbed:I` 看 `video_input` 的 `ime` 事件。
- **预期**：两次弹幕框都整个露在键盘上沿上面，两张图一样；每次弹出 `ime` 的值只有一个（模拟器 1080×2340@440 上 750），第一次不先报一个小的再变大（修好前是 684 再 750，框被盖住 66 px，即状态栏的高）。
- **JVM**：`ImeRoomViewTest.aNewViewsFirstFrameIsItsLast`（新建的键盘第一次排版就是最后的高度，不再长高）、`DockedRoomTest.theHeightMeasuredIsTheRoomBeforeTheLayout`（Robolectric 没有真的 insets，只断言排版这一半）；设备上的数是 2026-11-30 在 API 36 模拟器上量的，不在每次 UAT 里跑（`manual:`，没写成脚本：要结束进程、装测试台、换手势导航，看 logcat）。

### LS-56 [P1] 鸿蒙折叠屏：展开再折回，九键左边的符号栏对得上
- **前提**：B0，鸿蒙折叠屏真机（或鸿蒙折叠屏模拟器），外屏；输入法用拼音九键。
- **操作**：在外屏点「普通文本」框，截图；展开，截图；再折回外屏，截图；点左边符号栏里的一个符号；不切输入法。
- **预期**：三张图里九键左边的符号栏都在键区左边那一列里，和数字键的行对齐，不偏、不叠在键上；折回后点到的就是手指下那个符号。不用切换输入法再切回来才恢复。
- **设备**：需要鸿蒙折叠屏，没写成脚本。

### LS-57 [P1] 鸿蒙折叠屏：符号面板展开后格子跟着变宽
- **前提**：B0，鸿蒙折叠屏真机（或鸿蒙折叠屏模拟器），外屏。
- **操作**：在外屏点「普通文本」框，打开符号面板，截图；展开，截图；再折回外屏，截图；再展开，截图；按住一个符号。
- **预期**：四张图里每个格子的底色都铺满格子，符号在底色正中，不贴在底色右边、不跑出底色；按住时按下的底色也一样大。
- **设备**：需要鸿蒙折叠屏，没写成脚本。

### LS-90 [P1] iPhone：横过来按键不在刘海、圆角和主屏幕横条下面
- **前提**：iPhone 真机，有刘海或灵动岛的和带主屏幕按钮的各一台（模拟器看不出手指点不点得到），B0；拼音 26 键，再换九键。
- **操作**：横过来，点「普通文本」框；点 q、a、p、退格和底排两头的键；九键时点侧区的 7 和换边箭头；往另一边横过来再做一遍。
- **预期**：系统把键盘放在刘海和圆角里边，最靠边的键整个看得见、点得到；底排不压主屏幕横条，点底排不会回到主屏幕。带主屏幕按钮的 iPhone 键盘铺满屏宽，中间照样分开。
- **iOS**：真机手动。

### LS-58 [P1] 打开「横屏时铺到刘海下面」：带刘海或挖孔的手机横过来，键盘铺到刘海那一边的屏幕边上
- **前提**：B0，**外观 → 大小与样式** 里打开 **横屏时铺到刘海下面**（默认关）；模拟器模拟挖孔屏（`adb shell cmd overlay enable-exclusive --category com.android.internal.display.cutout.emulation.hole`），关掉自动旋转，真的把屏幕转过来（`settings put system user_rotation 1`，再 `3`），不用 B0-横屏的改分辨率。
- **操作**：两个方向各在测试页的「普通文本」框弹出键盘，截图。测完转回竖屏（`user_rotation 0`）、关掉挖孔（`cmd overlay disable …hole`）。
- **预期**：两个方向键盘都从刘海那一边的屏幕边上开始（转 90° 时键盘左边贴着屏幕左边，转 270° 时右边贴着屏幕右边），和导航栏那一边之间没有露出一条后面应用的画面；刘海可以压在键上，键上的字不躲开它（修好前键盘在刘海那一边让出约 136 px，露出一条应用）。竖着时照旧让开状态栏里的刘海（应用藏起状态栏时看 LS-80）。
- **JVM**：`LandscapeUatTest.theKeyboardsWindowGoesUnderACutout`（输入法窗口的刘海模式：API 30 起 ALWAYS，API 29 SHORT_EDGES）、`KeyboardScreensTest`（横屏的键盘宽度不再减去刘海）；设备上照跑（真的窗口和 insets）。
- **鸿蒙**：设置在 **外观 → 大小与样式**；用带挖孔的模拟器（Pura 90）把屏幕转过去再转到另一边，不用模拟挖孔。Pura 90 横过来时系统的按钮在键盘左右两边，占的比挖孔宽：开着关着按键都到系统按钮旁边为止，不压在挖孔下，两边都是键盘背景。让开多宽由 `Panel.test.ets` 断言。

### LS-59 [P1] 「横屏时铺到刘海下面」关着（默认）：按键让开刘海，那一条是键盘背景，不露出应用
- **前提**：B0（**横屏时铺到刘海下面** 关着）；模拟挖孔屏、真的转屏，同 LS-58。
- **操作**：两个方向各在测试页的「普通文本」框弹出键盘，截图；再到 **外观 → 大小与样式** 打开 **横屏时铺到刘海下面**，两个方向再各截一张；最后关掉它，转回竖屏、关掉挖孔。
- **预期**：关着时，转 90° 键盘的按键从挖孔右边开始（键盘左边离屏幕左边约一个挖孔宽），转 270° 按键到挖孔左边为止；挖孔那一条是键盘的背景色，不是后面应用的画面，候选栏、工具栏也让开那一条。打开后和 LS-58 一样按键铺到屏幕边上。竖着时两种都照旧让开状态栏里的刘海。
- **JVM**：`KeyboardScreensTest.turnedTheKeysKeepClearOfTheCutoutsStrip`（横屏的键盘宽度减去刘海那一条）；设备上照跑（真的 insets、截图看那一条的颜色）。
- **鸿蒙**：设置在 **外观 → 大小与样式**；用带挖孔的模拟器（Pura 90）把屏幕转过去再转到另一边，不用模拟挖孔。Pura 90 横过来时系统的按钮在键盘左右两边，占的比挖孔宽：开着关着按键都到系统按钮旁边为止，不压在挖孔下，两边都是键盘背景。让开多宽由 `Panel.test.ets` 断言。

### LS-80 [P1] 竖着拿、应用藏起状态栏：键盘弹出时屏幕最上面没有一条浅色
- **前提**：B0；有刘海的手机竖着拿，或模拟器模拟刘海（`adb shell cmd overlay enable-exclusive --category com.android.internal.display.cutout.emulation.tall`）；装了输入测试台，用它的全屏页竖着打开（`am start -n org.fcitx.fcitx5.android.testbed/.VideoActivity --ez upright true`：黑底，状态栏藏起来；再加 `--ez light true` 是白底），像藏起状态栏的浏览器。Android 10–14 上才看得出对错（系统从 Android 15 起不画这一条）：`UAT_AVD` 用一台 API 35 以下、带测试页浏览器的模拟器跑（`system-images;android-33;default;arm64-v8a` 自带；`youmo29` 没有，手工照做）。
- **操作**：黑底、白底各一次：点底部的弹幕框弹出键盘，截图；返回收起，再截图。
- **预期**：两张图屏幕最上面（刘海那么高的一条）颜色一样，都是应用自己的黑色、白色；键盘弹出时没有多出一条浅色（修好前是一条 #F2F0F4 这样的浅灰，深色应用上很显眼）。
- **JVM**：`LandscapeUatTest.theKeyboardsWindowPaintsNoStripUnderTheCutout`（输入法窗口的状态栏颜色透明、不加对比底色，停靠、悬浮、重新开始输入都一样；修好前在 API 29 上不过）、`LandscapeUatTest.uprightTheKeyboardsWindowStaysBelowACutout`（竖着时窗口用默认的刘海模式，转横跟着换；刘海在键旁边的照旧铺过去）；设备上照跑（真的窗口和 insets）。

### LS-73 [P0] 鸿蒙：打拼音打到一半折叠、展开，编码还在
- **前提**：鸿蒙，B0，折叠屏模拟器（Mate X7）。
- **操作**：打 nihao 不选；折叠；再展开；按空格。
- **预期**：同 LS-61：编码和候选都还在，「你好」上屏。应用为新尺寸结束再开始同一个框时也在（2 秒内，按应用、Ability、输入类型、回车键类型、大写方式、提示文字认框：鸿蒙没有框的 id、名字）；结束之后同一次折叠再来的事件不把编码丢掉；换了别的框编码清掉，不上屏；隔得久的结束照常清掉。
- **鸿蒙**：`harmony/tools/harness.sh` 的 TypingHarness.foldKeepsTheCodeForTheSameField、TypingHarness.foldThenAnotherFieldDropsTheCode、TypingHarness.aFoldsLaterEventKeepsTheCode（另有 aFinishLongAfterTheFoldDropsTheCode）。设备上不单列：模拟器上 App 自己的页面折叠时不重开输入，走不到结束再开始；会重建页面的应用要真机看事件顺序。

### LS-74 [P0] 鸿蒙：按住一个键时折叠，不上屏
- **前提**：鸿蒙，B0，折叠屏模拟器。
- **操作**：按住 q 不放，折叠，再抬手。
- **预期**：什么也没上屏（同 LS-62：手指当作被系统取消，长按弹出关掉；候选菜单、展开候选关掉，编码还在）。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeyboardActs.foldLetsGoOfTheFinger。

### LS-75 [P1] 鸿蒙：内外屏密度不同，折叠后按键的判定跟着新密度
- **前提**：鸿蒙，B0，内外屏密度不同的折叠屏。
- **操作**：折叠或展开后点键、上滑、长按。
- **预期**：点哪个键上哪个键；滑动、长按的距离和时间按新屏的 vp 算（以前只在键盘第一次出现时读一次密度，换屏后滑动判定偏大或偏小）。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeyboardActs.densityChangeMakesTheTouchesAnew、KeyboardActs.densityChangeBuildsAnew。侧区、筛选栏、展开候选旁那列在密度变化后重算像素、重设键（页面不在 harness 里），没在密度不同的设备上验。

### LS-76 [P1] 鸿蒙：展开后九键旁边的数字侧区、两侧符号栏、换边箭头
- **前提**：鸿蒙，B0-九键，Mate X7 模拟器展开；**分体时其他面板** 靠右，**宽屏时窄键盘旁边** 数字侧区。
- **操作**：点侧区的 7；点换边箭头；设置里改成两侧符号栏，点左列的「，」；改成空着。最后把「分体时其他面板」选「铺满」，不离开外观页看下一行「宽屏时窄键盘旁边」。
- **预期**：同 LS-60、LS-63、LS-64、LS-65：侧区贴屏边，7 上屏；箭头把九键和侧区一起换边，设置页显示靠左；两侧符号栏时九键居中、没有箭头；空着时只有箭头。选「铺满」后「宽屏时窄键盘旁边」当场变灰，不用重新打开设置页。设置里这两项在用不到分体的屏上灰掉。
- **设备**：手动（Mate X7 模拟器，截图见 dev/design/073-hm-foldable-report.md）。未验：设置页显示靠左、两项灰掉、两侧符号栏和空着（模拟器包没有数据组，App 的设置传不到键盘）。

### LS-77 [P1] 鸿蒙：展开竖拿时调悬浮键盘的宽度，松手后不弹回
- **前提**：鸿蒙，B0，Mate X7 模拟器展开竖拿（673×841 vp）；**横屏键盘样式** 选"悬浮"。
- **操作**：按住悬浮键盘底条左边的按钮往左拖，调宽一些，松手；收起键盘再点框。
- **预期**：松手后宽度就是刚调的（同安卓：展开竖拿的宽度、位置记在横屏那份里，读写同一份）；再弹出还是这个宽度。折起来（外屏）用竖屏那份。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeyboardActs.floatingKeysAreTheStylesShape（673×841 选横屏那份，337×841 选竖屏那份）；设备上手动一次（截图见 dev/design/073-hm-foldable-report.md）。

### LS-78 [P1] 展开横放、左边有刘海：数字侧区和九键从刘海右边量起
- **前提**：B0，左侧有挖孔的折叠屏或平板（或模拟器开 Display cutout「左侧」），**横屏时铺到刘海下面** 关着，拼音九键。
- **操作**：展开后横放，挖孔在左；点「普通文本」框；再把 **宽屏时窄键盘旁边** 换成「两侧符号栏（键盘居中）」看一次。
- **预期**：数字侧区（或左边那列符号）从刘海条的右边开始，不伸到刘海下面；右边不多出一条同宽的空；两侧符号栏时九键在刘海右边的区域里居中。
- **JVM**：`FoldableUatTest.theSideAreaStartsAfterTheSideMargin`（用侧边距走同一条路：Robolectric 没有刘海）；设备上照跑。

### LS-79 [P1] 鸿蒙：宽屏侧区滑动列的长按菜单、停在整项、点列边缘
- **前提**：鸿蒙，B0-九键，Mate X7 模拟器展开；**宽屏时窄键盘旁边** 选数字侧区，侧区里有符号滑动列。
- **操作**：长按侧区左列的「，」→ 移到最前；再长按它 → 撤销（或把它挪回原位）。拖动这一列停在两项之间松手。长按一项把菜单打开，菜单开着时点换边箭头。点这一列最上一项上方、最下一项下方的缝（键面外、槽位内）。侧区里有项数比格子少的列时，再点它最下一项下面的空白（没有这样的列就跳过这一句；这条预期另由鸿蒙单元测试 `ColumnGap.test.ets` 的 `aTapPicksTheItemInSight` 断言）。
- **预期**：菜单出在侧区里那一项旁边；顺序改了又恢复；松手后滚到整项，不露出半项，项画在键面里、不画出灰色键面；换边时菜单关掉；点缝时上屏挨着它、看得见的那一项（列滚过以后也是，不是滚出去看不见的那项；同 iOS），不是没反应；列里的项比格子少时，点最下一项下面的空白什么也不上屏。
- **设备**：手动（Mate X7 模拟器）；页面不在 harness 里。

### LS-82 [P2] 鸿蒙：键盘下面系统那一排的底色和按钮跟主题
- **前提**：B0，鸿蒙 6.0.2 以上；一个浅色主题、一个深色主题，一个写了 `navbar { color }` 的彩色主题。
- **操作**：各选一次，在「普通文本」框弹出键盘，看最下面 🌐 那一排；再打开悬浮键盘。
- **预期**：那一排的底色接着键盘下沿，写了 `navbar` 的是它写的颜色；按钮在深色底上是白的、浅色底上是黑的。悬浮时那一排照系统的。
