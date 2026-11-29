# 读屏：探索触摸读键盘和面板

键盘、面板由画布画（060 重绘），读屏读的是画布给的虚拟节点（`KeyboardCanvasView` 的 Speech，规则见 dev/design/060-render-p2.md S3、§5.3）。
这些用例开着 TalkBack（AVD youmo 的 google_apis 镜像自带）用探索触摸逐个摸键：手指落在键的中间，读屏的焦点框（accessibility focus）
就该落在这个键的节点上，节点的框就是画出来的键，说的话就是键上的字。脚本只核对节点（读的话、框）；摸键看焦点要手动做：模拟器上 `input tap` 绕过探索触摸直接打字，往触摸屏设备 sendevent 也不出焦点（连应用自己的控件也不出），自动摸不了（S7b 试过）。

引导页和版本介绍的读屏（翻页读第几页、输入法行读第几个）见 [21-guide.md](21-guide.md) 的 GD-18。

共同的预期（每条都核对）：
- 每个能点的键或格子都有话可读（节点的 text 或说明不空）；
- 节点框都在键盘（面板）里，互不重叠，没有零面积的框；
- （手动）摸每个键的中心，读屏焦点框落在这一个键上（不是别的键，不是没有焦点）；只摸不双击时什么都不上屏。

## 键盘

### AX-01 [P1] 全键盘（qwerty）探索触摸
- **前提**：B0，打开 TalkBack。
- **操作**：摸每个键。
- **预期**：共同的预期；q 读「q，1」，空格读「空格，拼音」，退格读「退格」。

### AX-02 [P1] 14 键探索触摸
- **前提**：B0-14键，打开 TalkBack。
- **操作**：摸每个键。
- **预期**：共同的预期；QW 读「Q W，1」，分词键读「分词」。

### AX-03 [P1] 18 键探索触摸
- **前提**：B0-18键，打开 TalkBack。
- **操作**：摸每个键。
- **预期**：共同的预期。

### AX-04 [P1] 九键探索触摸
- **前提**：B0-九键，打开 TalkBack。
- **操作**：摸每个键（含左边的标点列）。
- **预期**：共同的预期；数字键读「字母，数字」（如「ABC，2」）。

### AX-05 [P1] 注音大千（注音全键盘）探索触摸
- **前提**：B0-注音全键盘，打开 TalkBack。
- **操作**：摸每个键。
- **预期**：共同的预期。

### AX-06 [P1] 注音九键探索触摸
- **前提**：B0-注音九键，打开 TalkBack。
- **操作**：摸每个键。
- **预期**：共同的预期。

### AX-07 [P1] 五笔探索触摸
- **前提**：B0-五笔，打开 TalkBack。
- **操作**：摸每个键。
- **预期**：共同的预期。


## 面板

### AX-09 [P1] 表情面板的格子
- **前提**：B0；点工具栏的表情打开表情面板，再打开 TalkBack。
- **操作**：摸面板里每个表情格子和底行的键。
- **预期**：共同的预期；表情格子读表情本身（如「😀」）；底行的空格读「空格」。

### AX-10 [P1] 颜文字面板的格子
- **前提**：B0；表情面板里点「:-)」换到颜文字，再打开 TalkBack。
- **操作**：摸每个颜文字格子和底行的键。
- **预期**：共同的预期；格子读颜文字本身（如「:D」）；底行的空格读「空格」。

### AX-11 [P1] 符号面板的格子
- **前提**：B0；点「符」打开符号面板，再打开 TalkBack。
- **操作**：摸每个符号格子、左边的分类和底行的键。
- **预期**：共同的预期；格子读符号本身（如「，」）。

### AX-13 [P1] 触摸浏览时手写开着也不写字
- **前提**：B0-手写；打开 TalkBack。
- **操作**：在拼音键盘的字母上摸过去（手指移动超过小半个键）。
- **预期**：字母不变淡，不出笔迹、不写字，读屏照常读摸到的键（用户定：TalkBack 触摸浏览时不写，0.6.0 的在键上划也没有「键盘手写」了）。
- **JVM**：`KeyHandwritingUatTest.notInAPasswordFieldNorEnglishNorQuickInputNorWhileTalkBackExplores`（触摸浏览开着时不写）；设备上不跑。

### AX-17 [P1] 生僻字屏蔽的网格
<!-- 061-rare-char-block.md §6.4 -->
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 打开开关；打开 TalkBack。
- **操作**：点一张卡片进去，摸顶上那条勾选条和几个格子；在一个格子上双击；摸右边的字母条；在一个格子上双击并按住，再双击隔一格的另一个格子；返回，点第二张卡片进去，摸右边的字母条。
- **预期**：共同的预期；勾选条读组名、字数和「全部屏蔽 / 部分屏蔽 / 全部放行」；格子读成复选框：字和它的读音（多音字读出全部读音，如「荅，dā、dá」），屏蔽的读「已选中」；双击切换后读出的状态跟着变。双击并按住（读屏的长按，没有手指的位置）只切换这一格，之后点别的格子只切换那一格，不当成从按住的那格拖过去、把中间的格子也连着切换，不崩。换到第二组后字母条从这一组的第一个字母读起（不停在上一组翻到的地方；搜索后也一样）。
- **JVM**：`RareCharsPageUatTest.thePageHoldsBackAndLetsThrough`（格子的 `AccessibilityNodeInfo` 是可勾选的 CheckBox、屏蔽时已勾选，读的是字和全部读音；勾选条的描述）、`RareCharsTouchTest.aLongPressWithNoFingerIsNoDrag`（没有手指位置的长按只切换一格，不拖）、`RareCharsTouchTest.newLettersAreAtTheirTop`（换组、搜索后字母条从头开始）；TalkBack 本身在设备上手工看。

## 长按候选

### AX-12 [P1] 长按候选弹出的菜单逐项读
- **前提**：B0，打 nihao。
- **操作**：长按第一个候选「你好」；打开 TalkBack，摸菜单的每一项。
- **预期**：菜单里每一项（屏蔽、固定首位、为什么排在这……）都有话可读，读屏焦点落在摸到的那一项上；菜单项的框都在屏幕里、互不重叠。

### AX-14 [P1] Shift 键叫「大小写」
- **前提**：B0；系统语言简体中文、繁体中文（台湾）、English 各做一次。
- **操作**：打开 TalkBack，摸全键盘左下的 Shift 键；关掉 TalkBack，打开 **按键 → 按键字符和快捷键 → 功能键** 页看这个键。
- **预期**：简体下读「大小写」、功能键里写「大小写」；繁体下都是「大小寫」；English 下都是 Shift。
- **JVM**：`ShiftKeyNameTest.theShiftKeyIsNamedOnItsCapAndToAScreenReader`（简体、繁体、英文三行；读屏读的和页面上写的是同一个字串）；设备上不跑。

### AX-15 [P2] 编码行在输入框里：读屏读框里的拼音
- **前提**：B-IF，打开 TalkBack。
- **操作**：在「普通文本」框点 n i h a o，再选「你好」。
- **预期**：TalkBack 读框里的变化，不卡、不重复念一长串；选字后读「你好」。是否逐字母念、念成什么，记在结果里（设计页 M16 待测）。
- **JVM**：没有；在设备上手工跑。

### AX-16 [P1] 读屏：读音行可双击展开；词卡的字行逐个读；返回读「返回 银行」；展开后焦点在新内容第一项；超过 8 个字的读音行读成文字
- **前提**：B0，打开 TalkBack，「普通文本」框。
- **操作**：打 yinhang，长按「银行」；摸读音行，双击；摸字行；双击「行」；摸返回行，双击；摸上屏、复制。打一整句，长按，摸第一行。
- **预期**：读音行读「银行，yín háng，按钮，双击即可展开词卡」；双击后焦点在词卡的整词上（读「银行，读音 yín háng」）；字行各读「行，háng，部首 行，6 画」，双击看字卡；字卡上焦点在返回行，读「返回 银行」；上屏、复制各是一项；整句的读音行读成文字，不是按钮。
- **JVM**：app `CandidateMenuUatTest.talkBackReadsTheLineTheRowsAndTheWayBackAndIsTakenToWhatOpened`（节点、描述、动作标签、48 dp，焦点只断言收到了 ACTION_ACCESSIBILITY_FOCUS）；焦点落在哪里在设备上看。

### AX-18 [P1] 手写、单手、悬浮按钮读出是开关和开、关
- **前提**：B0-手写，打开 TalkBack。
- **操作**：摸工具栏的手写按钮；写一个字后摸候选栏上的手写按钮；打开单手、悬浮再摸它们的按钮；切到拼音，展开工具栏，摸输入习惯、简繁按钮（默认不固定在工具栏上，要展开才有；简繁只在拼音下出现）。
- **预期**：读成开关（「手写，开关，已开」这类，各机型读法略有不同），关掉后读「未开」。工具栏的输入习惯、简繁按钮读名字，不读成开关。手写开着时摸字母区照旧读键、不写字（用户定：TalkBack 触摸浏览时不写，见 AX-13）。
- **JVM**：`HandwritingUatTest.theCandidateBarsButtonIsLitWhileHandwritingIsOnAndTurnsItOff`（候选栏的手写按钮可勾选、已勾选；不是开关的按钮不读成开关）、`ToolButtonNodeTest.aButtonNamedForItsStateIsNoCheckableNode`（工具栏的输入习惯、简繁按钮不读成开关）；真机上再听一遍读法。

### AX-19 [P1] 读屏：键盘样式两项、单手和悬浮按当时的方向读开关
- **前提**：真机，打开 TalkBack；横屏样式没设过（横拿分体）。
- **操作**：在 **外观 → 大小与样式** 摸 **竖屏键盘样式**、**横屏键盘样式**；横拿在 ⋯ 和工具栏上摸单手、悬浮；双击单手，键盘重建后摸单手旁的斜箭头；竖过来再摸 ⋯ 里的单手。
- **预期**：两项读出名字和当前的样式；横拿分体时单手读「未开」，双击后键盘变单手，焦点落在单手按钮上，读「已开」；斜箭头读「退出单手模式」；竖过来 ⋯ 里的单手读「未开」（竖屏那项没变）。
- **设备**：真机手工听（读法各机型不同）；开关的状态和名字由 `KeyboardStyleUatTest.theBarsOneHandedWhereSplitNotWhereFloating`、AX-18 的测试覆盖。

### AX-20 [P1] 读屏触摸浏览时，展开候选上不画笔画，双指拖照旧翻页
- **前提**：真机，B0，另外笔画筛选；打开 TalkBack。
- **操作**：打 shi，双击 ⌄ 展开候选；单指摸过几个候选；双指上下拖；双击一个候选。
- **预期**：单指摸读出候选，不发笔画；双指拖翻页（TalkBack 把双指拖当成一根手指的拖动交给键盘，这时不当笔画）；双击选上候选。关掉 TalkBack 后照 PY-145 画笔画。
- **JVM**：`StrokePageUatTest.aScreenReadersTouchExplorationDrawsNone`；ime-core `PageStrokeTouchTest.aPageDrawsAsTheKeysDoAndNotWhereTheyDoNot`；真机上手工试一遍。

### AX-21 [P1] 读屏：分组卡两个节点挨着读，选择卡是单选，折叠卡读展开收起
<!-- 061-settings-cards.md §2.8 -->
- **前提**：B0-设置，开着 TalkBack。
- **操作**：生僻字屏蔽页从开关往后逐个滑；按键字符和快捷键页逐个滑顶上的键盘；点 a 打开编辑框，逐个滑。
- **预期**：生僻字页依次读「扩展区，14,802 个，已屏蔽 14,802，按钮」「扩展区，14,802 个，全部屏蔽，复选框」「三级字，……，按钮」……（一张卡的两个挨着），样字和箭头不单独读；
  键盘读「全键盘，单选按钮，已选中，改过 N 个键，8 项中的第 1 项」；编辑框读「长按菜单，首选 @，共 N 个，已展开」「上滑，长按首选 @，已收起」，双击展开后下一个就是卡里的第一个单选。
- **JVM**：`GroupCardTest.a card read body then strip, the next card after this strip`、`ChoiceCardTest.the body is one node read as a radio button named by the keyboard`、`FoldCardTest.the title row is one button saying the summary and whether it is open`、`RareCharsCardsUatTest.theCardsAndTheLettersAreReadOut`（节点的类名、文字、说法、状态、顺序）；TalkBack 本身真机上手工听一次。

### AX-22 [P1] 读屏：剪贴板的标签、圆点卡片和卡片的动作
<!-- dev/design/063-clipboard-favorites -->
- **前提**：B0，开着 TalkBack；复制「公园」，放上标为敏感的「mima1234」。
- **操作**：打开剪贴板面板，逐个滑过栏上的标签和卡片；在「公园」上打开动作菜单（TalkBack 的「操作」）；收藏它和圆点那条，切到收藏页再看第二条的动作菜单。
- **预期**：标签读「最近，标签，已选中」「收藏，标签」；圆点卡片读「敏感内容，已隐藏」，不读一串圆点；最近页卡片的动作里有「收藏」，收藏页的有「取消收藏」「移到最前」（第一条没有移到最前）。
- **JVM**：`ClipboardFavoritesUatTest.tabsCardsAndTheirActionsAreRead`（节点的角色说明、选中、圆点卡片的说明、动作的名字）；TalkBack 本身真机上手工听一次。

### AX-23 [P1] 读屏：滑动列的每一项和它的动作
- **前提**：B0-九键，开着 TalkBack。
- **操作**：逐个滑过九键左列；在第一项和 `?` 上打开动作菜单（TalkBack 的「操作」）。
- **预期**：每项读出它的字；`?` 的动作有「移到最前」「编辑这一列」「删除这一项」，第一项没有「移到最前」；动作做了和长按菜单一样，提示条带撤销。
- **JVM**：`ScrollColumnMenuTest.talkBackDoesTheMenusThreeThings`（动作选了马上生效，提示条写「已移到最前」带撤销，点撤销放回原处；命令项读命令名，「复制」读「复制」）、`.aSceneRemadeLeavesTalkBacksActionsAsTheyWere`；设备上从节点树读字和动作。TalkBack 本身真机上手工听一次：在 **滑动列** 的数字键盘那一类加命令「复制」，点 **123** 听它读「复制」，在 `+` 上用动作删除它。

### AX-24 [P1] 读屏：数字键盘的锁（长按返回）
- **前提**：B0，开着 TalkBack。
- **操作**：点 **123**，滑到 **返回**，双击并按住；再滑到 **返回**；再打开符号面板，滑到它的锁。
- **预期**：TalkBack 下 返回 读「返回」，提示「双击并按住即可锁定」；锁上后读「返回，已锁定」，提示「……即可解锁」；面板的锁照旧。状态「已锁定」用的是 Android 11（API 30）起的系统字段，Android 10 上 androidx 把它存进节点的附加数据，只有经 androidx 读节点的读屏（比如新版 TalkBack）念得出，有 Android 10 的机器时手工听一次；设备脚本在 Android 10 上不查状态（读节点的工具只读系统字段）。
- **JVM**：`StickyNumbersUatTest.held返回IsSaidAndShown`、`NumberColumnTest.theLockIsShownOn返回AndThePadsKeysKept`、ime-core `SceneA11yTest.theNumberPads返回SaysItsHoldAndItsLock`；TalkBack 本身真机上手工听一次。
