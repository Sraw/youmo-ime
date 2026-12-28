# 04 数字、符号、表情面板

区域代号 `PAN`。

### PAN-01 [P0] 123 打开数字键盘，返回 回到字母
- **前提**：B0。
- **操作**：点 **123**；点 4、2；点 **返回**。
- **预期**：数字键盘上面三行是 `1 2 3 ⌫`、`4 5 6 空格`、`7 8 9 =`，左边是和这三行一样高的一列，露出 `+ - * /`（上下滑还有别的符号，同九键左列），底排是 `符 返回 0 . ↵`（⌫ 在右上角，同九键；底排左边两格同字母键盘：符 在第一格，返回 从 123 的位置起，占 1 4 7 那一列；0 在 8 下面、. 在 9 下面，和上面的数字一样宽）；框里是「42」；点 返回 后回到 26 键字母键盘。
- **JVM**：`KeyboardUatTest.numberPadAndBack`（四行键、⌫ 在 3 右边、点 4 2 发出的键、返回 回字母；图）；设备上不跑。

### PAN-02 [P0] 数字、电话输入框直接是数字键盘
- **前提**：B0。
- **操作**：点「数字」框；再点「电话」框。
- **预期**：两次弹出的都是数字键盘，不是字母键盘。
- **JVM**：`PanelUatTest.numberAndPhoneFieldsOpenTheNumberPad`（数字框、电话框都直接是数字键盘）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testEveryKindOfNumberField。

### PAN-03 [P1] 数字键盘的 符 打开符号面板
- **前提**：B0，点 **123**。
- **操作**：点底排第一格的 **符**。
- **预期**：打开符号面板。
- **JVM**：`PanelUatTest.numberPadSymbolsKeyOpensThePanel`（数字键盘点 符 打开符号面板）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testTheSymbolsBottomRow。

### PAN-04 [P0] 符号面板：点符号打出并回到键盘
- **前提**：B0。
- **操作**：点 **符**；左边点"中文"分类；点「《」。
- **预期**：符号面板左边是分类：常用、中文、英文、网址、括号、箭头、数学、序号、图形、全角、拼音（用过符号以后，最上面多一个"最近"）；点「《」后框里是「《》」（成对，见 PAN-30），面板关掉回到字母键盘。
- **JVM**：`PanelUatTest.symbolPanelTypesAndCloses`（分类顺序、「《」上屏并回到键盘、用过后多「最近」；图）；设备上不跑。

### PAN-29 [P1] 符号面板打开时的分类；英文一栏
- **前提**：B0（没用过符号面板：清掉数据或新装）。
- **操作**：点 **符**，看左边哪个分类亮着；在「常用」里点「？」。再点 **符**；点「箭头」，点「→」；再点 **符**。最后点「英文」，看格子。
- **预期**：第一次打开亮的是「常用」；用过「？」后再打开亮的是「最近」（第一个是「？」）；点过「箭头」以后再打开就是「箭头」（记住上次看的）。再强行停止输入法（或重启手机）后点 **符**，仍是「箭头」。「英文」里没有 1–0 十个数字，第二行开头是英文的 `,` `.`。
- **JVM**：`PanelUatTest.thePanelOpensOnTheRecentlyUsedTillACategoryIsPicked`（三次打开亮的分类）、`PickerDataTest.theEnglishTabHasNoDigitsButTheEnglishCommaAndFullStop`（英文一栏没有数字、有 `,` `.`）、`PanelUatTest.theCategoryPickedIsKeptForTheNextStart`（点过的分类重新建键盘后还在；只是重新打开不算点过；记着的分类已没有时照没点过处理）、`PickerDataTest.everySymbolCategoryIsFoundAgainByItsId`（每个分类按自己的 id 记、按 id 找回原处）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testTheCategoryTheSymbolsOpenOn。

### PAN-111 [P1] iPhone：长按符号面板里的符号，弹出别的写法
- **前提**：iOS，B0。
- **操作**：点 **符** → 「英文」，长按 `,`，不滑直接松手；再点 **符** → 「英文」，长按 `,`，手指滑到另一个上松手；再长按 `,`，滑到弹出的字外面松手；点 **符**，在「最近」里长按刚打的那个；长按一个没有别的写法的（如「→」）。长按出来后上下滑。
- **预期**：长按后符号上方弹出同类的（`,` 是 `.` `?` `!` `:` `;` 等，`$` 是 `¢` `€` `£` 等），和安卓的一样、次序一样，没有铅笔；弹出时振一下，滑到别的上轻振一下；松手打出那一个并回到字母（栏上锁着时留在面板里），「最近」里记的是打出的那个；在外面松手不打字、面板还在。「最近」里的和没有别的写法的，长按不弹。弹着时列表不跟着滑。VoiceOver 下这些写法在操作菜单里。
- **iOS**：MotionHarnessTests.testASymbolHeldGivesItsVariants；手势本身手工。

### PAN-30 [P0] 符号面板里点的括号成对，⌫ 一起删
- **前提**：B0（**通用输入 → 括号和引号成对输入，光标停在中间** 开着，默认）。
- **操作**：点 **符**，点"中文"分类，点「《」；看框和光标；再点 ⌫。换"括号"分类，逐个点 〖 〘 ❨ ❲ ❴ « ‹ ❛ ❝ 「 （ 【，每点一个后点 ⌫。
- **预期**：点「《」后框里是「《》」，光标在两个中间；⌫ 把两个一起删掉，框空了。其余每个左括号、左引号也一样：成对出现、光标在中间、⌫ 一起删（和键盘上打的括号一样，KB-26）。
- **JVM**：`PanelUatTest.aBracketFromThePanelGoesInPairedAndBackspaceTakesBoth`（「《|》」、⌫ 后空）；设备上点「中文」第一页的「（」，看「（）」、⌫ 后空（`uat.py run`）。

### PAN-31 [P1] 面板里点右括号，跨过成对补上的那个
- **前提**：B0。
- **操作**：点 **符** →"中文"→「「」；再点 **符** →"中文"→「」」。
- **预期**：第一次后框里「「」」光标在中间；第二次不再多一个「」」，光标跳到「」」后面，框里仍是「「」」。
- **JVM**：`PanelUatTest.theClosingOneFromThePanelStepsOverTheOnePutIn`；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testThePanelsBrackets。

### PAN-32 [P1] 电话号码框里括号不成对
- **前提**：B0，测试页的「电话」框（数字键盘）。
- **操作**：点 `(`，再点 `)`。
- **预期**：点 `(` 后框里只有 `(`，没有补上 `)`；点 `)` 后框里是 `()`，光标在最后（拨号这类应用边打边排号码，多出来的括号碍事）。
- **JVM**：`PanelUatTest.inAPhoneNumbersFieldThePadsBracketsAreAlone`；设备上不跑。

### PAN-33 [P1] 括号成对关掉、密码框里，面板的括号不成对
- **前提**：B0-设置，**通用输入 → 括号和引号成对输入，光标停在中间** 关掉；另在测试页的「密码」框做一次（这个开关开着）。
- **操作**：点 **符** →"中文"→「《」。
- **预期**：两种情况框里都只有「《」，没有补上「》」。
- **JVM**：`PanelUatTest.offOrInAPasswordThePanelsBracketIsAlone`；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testThePanelsBrackets。

### PAN-34 [P1] 网址框里面板的 ( 和键上打的 ) 跨过
- **前提**：B0，测试页的「网址」框；全键盘 p 的长按里加上 `)`（**按键 → 按键字符和快捷键**）。
- **操作**：点 **符** →"英文"→ `(`；再长按 p 选 `)`。
- **预期**：点 `(` 后框里 `()`、光标在中间；选 `)` 后跨过补上的那个，框里仍是 `()`、光标在最后，不是 `())`（网址框里键上的 `)` 原样打出，不经输入法，照样跨过）。
- **JVM**：`PanelUatTest.inAnAddressTheKeysClosingOneStepsOverThePanels`；设备上不跑。

### PAN-05 [P1] 锁住符号面板连续选几个
- **前提**：B0，点 **符**。
- **操作**：点下面的锁；点「→」「←」「↑」（在"箭头"分类）。
- **预期**：锁上后点符号面板不关；框里是「→←↑」。
- **JVM**：`PanelUatTest.lockedPanelStaysForSeveral`（锁上后点 → ← ↑ 面板不关、框里是「→←↑」）；设备上不跑。

### PAN-07 [P1] 最近用过的符号
- **前提**：B0，点 **符**，在"图形"里点「★」。
- **操作**：再点 **符**，点"最近"分类。
- **预期**："最近"里第一个是「★」。
- **JVM**：`PanelUatTest.recentHasTheLastSymbolFirst`（点过「★」后"最近"里第一个是它）；设备上不跑。
- **iOS**：`PendingInputHarnessTests.testNoRecentSymbolOfAPrivateField`：用户名、验证码、卡号框里点的符号不在"最近"里，原来的「★」还在；`testNoRecentSymbolOnceTheFieldIsSecret`：打字中途变成密码框，从那以后点的也不在。

### PAN-08 [P1] 符号面板的返回和 12/34
- **前提**：B0，点 **符**。
- **操作**：点 **12/34**；再打开符号面板，点 **返回**。
- **预期**：12/34 打开数字键盘；返回回到字母键盘。
- **JVM**：`PanelUatTest.panelsNumbersKeyAndBack`（12/34 打开数字键盘、返回回到字母）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testTheSymbolsBottomRow。

### PAN-09 [P0] 表情面板：分类和打出表情
- **前提**：B0。
- **操作**：点工具栏右边的笑脸；点"动物与自然"标签；点「🐱」。
- **预期**：上面是分类标签（最近使用、笑脸、人物、动物与自然、食物与饮料、旅行与地点、活动、物品、符号、旗帜），列表可上下滑；框里出现「🐱」。
- **JVM**：`PanelUatTest.emojiPanelTabsAndTyping`（标签数和顺序、「动物与自然」里点 🐱 上屏；彩色表情的图）；设备上不跑。

### PAN-10 [P1] 默认肤色
- **前提**：B0-设置，**剪贴板与表情 → 默认表情肤色** 选第三种肤色。
- **操作**：回到测试页，打开表情面板，在"人物"里找"竖大拇指"并点它。
- **预期**：打出的是带那种肤色的 👍（不是黄色）。
- **JVM**：`PanelUatTest.theDefaultSkinTone`（默认肤色选第三种后人物里的 👍 带那种肤色、打出 👍🏼）；设备上不跑。

### PAN-11 [P1] 表情面板回到键盘
- **前提**：B0，打开表情面板。
- **操作**：点面板下面的 **返回**。
- **预期**：回到字母键盘。
- **JVM**：`PanelUatTest.emojiPanelBackToLetters`（表情面板 返回 回字母）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testBackFromTheEmoji。

### PAN-12 [P1] 表情面板按拼音搜表情
- **前提**：B0，打开表情面板。
- **操作**：点下面的放大镜；点 x i a o；点 ⌫ 四下删光；点 d z；点上面一排里的「👍」；点 **返回**。
- **预期**：打 xiao 时上面一排列出和"笑"有关的表情（例如 😄）；打 dz 时出「👍」（点赞）；点后框里出现「👍」，它也出现在"最近使用"里；返回后回到表情列表。
- **JVM**：`PanelUatTest.emojiSearchByPinyin`（xiao 出 😄、删光后 dz 出 👍、点后上屏、最近使用第一个是它（测试用的小 emoji.data 里有这两个词）；图）；设备上不跑。

### PAN-14 [P1] 数字键盘的空格也能滑动移光标
- **前提**：B0，点「长文本」框，光标在末尾。
- **操作**：点 123；按住空格往左滑一段再松开；点 1。
- **预期**：光标往前移、不打出空格，1 打在光标挪到的地方，不在末尾。（关掉 **滑动空格移动光标** 后光标不动，由 ST-18 管。）
- **JVM**：`PanelUatTest.numberPadSpaceSlidesTheCursor`（数字键盘空格左滑只发出 ←、不打空格，再点 1 发出 1；光标挪多远由引擎把 ← 交给框）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testSpaceSlidOnTheNumberPad。

### PAN-15 [P1] 本应用输入框里选的表情不进"最近使用"
- **前提**：B0-设置。
- **操作**：点设置页顶上的搜索框，打开表情面板，点一个没用过的表情（例如 🐱）；回测试页「普通文本」框打开表情面板看"最近使用"；再在这里点 🐱，关掉面板再打开看"最近使用"。
- **预期**：在设置搜索框里点的 🐱 不在"最近使用"里（本应用自己的输入框不记录，见 docs/keyboard.md）；在测试页点的 🐱 在。
- **JVM**：`PanelUatTest.ownFieldsKeepNoRecentEmoji`（本应用框里点的 🐱 不进最近使用，别的应用框里点的进）；设备上不跑。

### PAN-16 [P0] 日期、时间框是完整的数字键盘
- **前提**：B0，一个应用里 `inputType` 为日期或时间的输入框（测试页的 date/time 在 Chrome 里弹的是它自己的选择器，不用键盘）。
- **操作**：点这个框；滑左边一列。
- **预期**：直接是数字键盘，和普通框点 123 的一样（0.7.1 起）：左边一列从上到下是 `+ - * / % , : ( ) #`（有 - / :），9 右边是 `=`、0 右边是 `.`，没有空着的格子。
- **JVM**：`FieldPadUatTest.phoneDateAndTimeFieldsGetTheFullPad`（日期、时间、日期时间框的键和 123 的一样，左列是数字键盘那一类，每个键都能点，没有空着的格子）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testEveryKindOfNumberField。

### PAN-17 [P0] 电话框是完整的数字键盘，有 + * #
- **前提**：B0。
- **操作**：点「电话」框；再点「电话（inputmode=tel）」框；滑左边一列。
- **预期**：直接是数字键盘，和普通框点 123 的一样（0.7.1 起）：左边一列先是 `+ - * /`，往下滑是 `%` `,` `:` `(` `)` `#`；右上角是 ⌫；9 右边是 `=`、0 右边是 `.`，没有空着的格子。
- **JVM**：`FieldPadUatTest.phoneDateAndTimeFieldsGetTheFullPad`（电话框的键和 123 的一样，左列是数字键盘那一类，每个键都能点，没有空着的格子）；设备上不跑。

### PAN-18 [P1] 数字密码框是完整的数字键盘
- **前提**：B0。
- **操作**：点「数字密码」框。
- **预期**：和点 123 打开的一样，是完整的数字键盘（左列 + - * / % , : ( ) #，还有 = 和 .）；框不收的符号点了由框自己滤掉。
- **JVM**：`FieldPadUatTest.pinFieldsGetTheFullPad`；设备上不跑。

### PAN-19 [P1] 小数框、能填负数的框、整数框都是完整的数字键盘
- **前提**：B0。
- **操作**：点「小数」框、「整数」框、「数字」框，各看一眼键盘。
- **预期**：三个框都是完整的数字键盘，「.」和左列的「-」都在（框声明的类型常和它实际收的不一致，比如记账应用的金额框说是小数却收负号，所以不按类型去掉键；框不收的键由框自己滤掉）。
- **JVM**：`FieldPadUatTest.everyNumberFieldGetsTheFullPadItsMinusSent`（只说是数字、小数、带负号、两样都要的框都是完整的数字键盘，点左列的 - 发出 -）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testEveryKindOfNumberField。

### PAN-35 [P1] 说是小数却收负号的框能打 -，带负号的框也能
- **前提**：B0；装了输入测试台（uat/TESTBED.md）。
- **操作**：点测试页「小数（inputmode=decimal）」框（声明小数、什么都收，同记账应用的金额框），点 - 5；再到输入测试台 **普通 EditText 输入类型** 页点「带符号数字」框，点 - 3。
- **预期**：两个框都是完整的数字键盘（左边一列 + - * / 往下还有别的，9 右边 =，0 右边 .）；小数框里是「-5」，带符号数字框里是「-3」。
- **JVM**：`FieldPadUatTest.everyNumberFieldGetsTheFullPadItsMinusSent`（各种数字框都是完整的数字键盘，点 - 发出 -）；设备上照跑：真的应用框收没收到 -。
- **iOS**：FlowsUatHarnessTests.testEveryKindOfNumberField。

### PAN-20 [P0] 离开数字框回到原来的键盘
- **前提**：B0。
- **操作**：点「普通文本」框；点「电话」框；点回「普通文本」框。再点「电话」框，点 返回 再点 123；点「普通文本」框点 123。
- **预期**：回到普通文本框是原来的字母键盘；电话框里 返回 后再点 123 回到数字键盘（有 =）；普通文本框的 123 也是这块数字键盘（有 =）。
- **JVM**：`FieldPadUatTest.leavingANumberFieldGoesBackToTheLetters`（离开数字框回到字母；框里的 123 回到数字键盘，普通框的 123 是同一块）；设备上不跑。
- **iOS**：用数字标点框代替电话框（电话框由系统换成它自己的键盘）：KeysUatHarnessTests.testANumberFieldAndBack。

### PAN-21 [P1] 按住面板里的符号，有气泡
- **前提**：B0。
- **操作**：点「符」，按住第一个符号不放，看一眼再抬手。
- **预期**：按住时符号上方出现气泡（和键盘上的按键一样，由绘制引擎画）；抬手打出这个符号。
- **JVM**：`PanelUatTest.aSymbolHeldShowsItsBubble`（按住时出现引擎画的气泡，抬手打出这个符号）；设备上不跑。

### PAN-22 [P1] 表情搜索的字母键（设备）
- **前提**：B0（表情搜索的字母键由引擎画，060-render-p2 S6）。
- **操作**：点「表情」；点放大镜；点 x i a o；点 **返回**。
- **预期**：字母键三行、和键盘一样的键面；打 xiao 时上面一排有 😄；返回后回到表情列表。
- **JVM**：同 PAN-12（`PanelUatTest.emojiSearchByPinyin`）；引擎画的键上点、滑、退格的结果见 `SmallBoardsSceneGesturesTest.emojiSearch`。

### PAN-23 [P1] 符号面板的格子（设备）
- **前提**：B0（格子是各自一个单键场景，060-render-p2 S6）。
- **操作**：点「符」；点格子里的「，」；点「返回」再点「表情」；点「:-)」进颜文字，往下翻到 `(｡>﹏<｡)ﾉﾞ✧*。`。
- **预期**：格子里的符号白键、居中；点后框里出现「，」；表情格子里是彩色 emoji，在格子里居中；
  颜文字的长字整个显示，两边没有被切掉（放不下时字变小，rules B §8a）。
- **JVM**：`SmallBoardsSceneGesturesTest.symbolGrid`、`PickerSceneCellTest`。

### PAN-24 [P1] 表情、颜文字面板底排的句号、逗号跟着标点模式
- **前提**：B0，中文标点。
- **操作**：点「表情」，看底排句号键的键面，点它；点「:-)」进颜文字，看底排逗号键，点它。切到英文标点（工具栏 **⋯** 或 Ctrl+.）后再各点一次。
- **预期**：中文标点时键面是「。」「，」，框里打出「。」「，」；英文标点时键面是「.」「,」，打出「.」「,」。按下时没有气泡，不进最近使用。
- **JVM**：`SmallBoardsSceneGesturesTest.thePickersFullStopShowsWhatItTypes`、`thePickersFullStopTypesNothingBeforeTheMarksAreKnown`（`:app:testDebugUnitTest`）。（仅 JVM）首次启动、标点还不知道时点它不打字，第一次轻震一下；设备上抓不到这个时刻。
- **iOS**：BoardsUatHarnessTests.testThePanelsMarkFollowsThePunctuation。

### PAN-25 [P1] 面板里的 ⌫ 空格 ⏎ 有槽、有标记
- **前提**：B0，**上滑**、**下滑** 都开，默认的槽。
- **操作**：在「普通文本」框打几个字。在符号面板、表情、颜文字、展开的候选、表情搜索（打几个字母）上看 ⌫ 的键角；各上滑 ⌫、再下滑 ⌫；在符号面板上滑空格。
- **预期**：每个面板的 ⌫ 都画清除、恢复两个图标；符号面板等上滑清空输入框、下滑恢复；表情搜索里上滑清空查询、下滑恢复查询（输入框不动）；空格上滑出编辑菜单。
- **JVM**：app `PanelKeysUatTest.slotsAndMarks`。

### PAN-26 [P2] 颜文字、表情面板的 ，。 有长按
- **前提**：B0，中文标点；打开颜文字面板。
- **操作**：长按 ，；长按 。；切到表情面板再长按 。。
- **预期**：， 与 KB-73 同一列表，。 与全键盘 。 键的长按同一列表。
- **JVM**：app `PanelKeysUatTest.punctuationLongPress`。

### PAN-27 [P1] 密码框里，面板 ⌫ 上滑设成「复制」也不复制
- **前提**：B0；上滑开；**按键字符和快捷键 → 功能键 → ⌫** 的上滑设为 **复制**。
- **操作**：在普通文本框里写「你好」，全选，打开符号面板，上滑 ⌫，粘贴到别处看。再在密码框里写「你好」，全选，打开符号面板，上滑 ⌫，粘贴。
- **预期**：普通框里复制了「你好」；密码框里不复制，剪贴板还是之前的内容。两种情况框里的字都不变。和字母键盘上的同一个上滑一样。
- **JVM**：app `PanelKeysUatTest.aPasswordIsNotCopiedFromAPanel`。

### PAN-28 [P1] 数字键盘、符号面板的动作长按和别的键盘一样
- **前提**：B0；快捷短语有至少一条。
- **操作**：1. 点数字输入框，长按数字键盘的 `符`。2. 普通文本框打开符号面板，长按 `123`。3. 在字母键盘上长按空格，记下发生了什么；再到数字键盘上长按空格。4. 长按数字键盘左列的 `+`。
- **预期**：1. 打开快捷短语。2. 打开 Unicode 输入。3. 两个键盘长按空格做的事相同。4. 弹出 移到最前、编辑这一列…、删除「+」 三项的菜单（运算符在列里，不再是键；菜单的细节见 KB-117），松手后菜单还在，不打出 `+`。
- **JVM**：app `PanelKeysUatTest.actionLongPressesEverywhere`、`.numberPadsSpaceHeldAsTheLetters`；第 4 步 `ScrollColumnMenuTest.theNumberPadsColumnHasTheSameMenu`、`.aHeldItemsMenuStaysAfterTheLiftAndMovesToTheFrontUndone`。

### PAN-36 [P0] 数字键盘左列：先露出 + - * /，往下滑有别的
- **前提**：B0。
- **操作**：在普通框点 **123**；看左列；往下滑左列；点 `%`、`(`；清空，打 `12*3=`。再到测试台 `form` 页：点 `form_text`、**123**，把左列滑下去，按 →| 到 `form_text2` 看左列；在 `form_text2` 把左列滑下去，收起键盘，再点 `form_text2`（这时是字母键盘）、点 **123** 看左列。再到测试台 `webview` 页：点 `w_text`、123，把左列滑下去，点网页上方的「restartInput（网页）」看左列；再点 `w_search` 看左列。
- **预期**：左列一开始是 `+ - * /`，往下滑有 `% , : ( ) #`；列里的符号和九键左列一个样子（字色是主题的功能键字色）；点 `%`、`(` 上屏 `%()`（括号成对默认开着，补上 `)`）；`12*3=` 照打出来（应用自己算的出计算结果）。→| 到 `form_text2` 还是数字键盘，左列回到 `+ - * /`；收起再点同一个 `form_text2`，左列停在原处（中间没到过别的框；去过别的框再回来算新的开始，回到 `+ - * /`）。网页（没设 id 的 WebView）restartInput 后左列停在原处，点 `w_search` 回到 `+ - * /`。
- **JVM**：`NumberColumnTest.theFullPadsColumnShowsTheOperatorsFirst`、`.aTapTypesAsThePadsKeysDid`、`.anotherFieldShowsTheColumnFromItsStart`、`.aNumberKeyboardKeptForLaterOpensFromItsStartInAnotherField`、`.aFieldRestartedKeepsWhereTheColumnWas`（应用的框、没设 id 的 WebView restartInput 后停在原处）、`.theSameFieldLeftAndComeBackToKeepsWhereTheColumnWas`（收起再点同一个框）、`ScrollColumnMenuTest.theNineKeysColumnStaysPutThrough123AndBack`、`.aListEditedInPlaceKeepsItsPlace`、`.punctuationSwitchedUnderAHeldItemKeepsItsTap`（按着列里一项时切了中英标点，松手照打）；设备上照跑：真的计算器框。
- **iOS**：ColumnListsHarnessTests.testTheColumnStaysInTheSameFieldShownAgain。鸿蒙见 PAN-91。

### PAN-37 [P1] 拼音打字中点左列的 +，和以前的 + 键一样
- **前提**：B0-拼音。
- **操作**：打 `ni`，点 **123**；点左列的 `+`。再清空，两手交替快打 `12+34`（一手点数字，另一手点左列）。
- **预期**：打字中左列仍是符号；点 `+` 先上屏第一个候选，再打出半角 `+`（和 0.6.2 数字键盘上的 `+` 键一样）。快打时一个字都不丢，框里是「12+34」。两根手指同时按在左列上，什么也不打；一根手指正拖着左列时另一根碰到它，拖动照常。
- **JVM**：`NumberColumnTest.aPlusIsThePadsKey`、`.aFingerOnTheColumnAndOneOnAKeyEachType`、`.twoFingersOnTheColumnTypeNothing`、`.aSecondFingerOnTheColumnLeavesItsDragGoingOn`；设备上照跑（两手快打）。
- **iOS**：FlowsUatHarnessTests.testDigitsAndTheColumnFromTwoHands。

### PAN-38 [P1] 横屏、单手、悬浮下左列对齐它的位置
- **前提**：B0。
- **操作**：点 **123**；分别在横屏、单手、悬浮（拖大拖小各一次）下看左列，上下滑、点一项。数字键盘不分成两半：横屏默认分体时它连同工具栏缩成单手宽靠一边，横屏这一项看的就是它。
- **预期**：左列总是正好盖在它那一格上（底色是那一格的），能滚、能点，点了打出那一项。
- **JVM**：`NumberColumnTest.theColumnSitsOnItsSlot`（列的位置就是场景里那一格）；设备上照跑。

### PAN-39 [P0] 表单里数字键盘跨框保持
- **前提**：B0；testbed `form` 页。
- **操作**：在 `form_text` 点 **123**；按 →| 依次走过 `form_text2`、`form_amount`、`form_text3`、`form_default`；手点 `form_email`；手点 `form_note`；再手点回 `form_text2`。
- **预期**：
  - `form_text2` 是数字键盘；
  - `form_amount` 是完整的数字键盘；
  - `form_text3`、`form_default` 是数字键盘；
  - `form_email` 是字母键盘；
  - `form_note` 和再点回的 `form_text2` 都是字母键盘（经过邮箱框时已经恢复原规则）。
- **JVM**：`StickyNumbersUatTest.keptAcrossPlainFields`；设备上跑。
- **iOS**：`StickyPadHarnessTests.testUnlockedTheyStayTillPutAway`（没锁：换到普通框还是数字键盘，收起再弹出是字母）。

### PAN-40 [P1] 恢复原规则的几种情况
- **前提**：B0；testbed `form` 页、`types` 页。
- **操作**：
  1. 在 `form_text` 点 123，点 **返回**，再按 →|；
  2. 点 123 后收起键盘，再点 `form_text2`；
  3. 点 123 后切到别的 App 的普通框；
  4. 直接点 `form_amount`，再按 →| 到 `form_text3`；
  5. `types` 页：在「电话」框点 返回 再点 123，然后点 `text` 框（同一页里，不换页，免得换页时键盘收起）；
  6. `types` 页：在 `no_learning` 框点 123，再点 `text` 框。
- **预期**：
  - 第 1–5 步，到下一个框都是字母键盘；
  - 第 6 步是数字键盘（无痕框也算普通框）。
- **JVM**：`StickyNumbersUatTest.backHiddenOtherAppOrFieldPadLetGo`、`.anIncognitoFieldIsPlain`；设备上跑。

### PAN-41 [P1] 网页里的框
- **前提**：B0；testbed `webview` 页。
- **操作**：在 `w_text` 点 123；点 `w_noauto`；点 `w_email`；再点回 `w_text`。
- **预期**：
  - `w_noauto` 是数字键盘；
  - `w_email` 是字母键盘；
  - 再点回的 `w_text` 是字母键盘。
- **JVM**：`StickyNumbersUatTest.aWebViewsRestartIsANewField`（`restart(inputType)`）；设备上跑。

### PAN-42 [P0] 数字键盘的锁（长按返回）
- **前提**：B0；testbed `form` 页。
- **操作**：
  1. 在 `form_text` 点 123，长按 **返回**；
  2. 收起键盘，再点 `form_text2`；
  3. 手点 `form_email`，再点 `form_text3`；
  4. 转成横屏再转回来；
  5. 再长按 **返回**，收起键盘，点 `form_text`；
  6. 点 123、长按返回，再点 **返回**，点 `form_text2`；
  7. 点 123、长按返回，切到别的 App 的普通框；
  8. 点 123、长按返回，收起键盘，回桌面，不点任何框，再回到 testbed 点 `form_text`；
  9. 收起键盘，点导航栏的最近任务（方块键），按返回回到 testbed，点 `form_text2`；
  10. 收起键盘，下拉通知栏再收起，点 `form_text`。
- **预期**：
  - 第 1 步，振动一下，仍是数字键盘（长按不回字母），返回 右上角出现一把小锁（强调色）；
  - 第 2 步是数字键盘；
  - 第 3 步：`form_email` 是字母键盘，`form_text3` 又是数字键盘；
  - 第 4 步，仍是数字键盘，锁着；
  - 第 5、6、7 步，最后都是字母键盘；
  - 第 8、9、10 步都是数字键盘，锁着：只有在别的 App 的框里弹出键盘才算换 App，桌面、最近任务、通知栏都不算（回桌面时系统把输入法绑到桌面，日志里有 `onBindInput`，锁也不解开；正式包不写这行日志，只在 debug 包上查）；
  - TalkBack 下 返回 仍读「返回」，长按的动作读「锁定」/「解锁」，锁着时状态读「已锁定」。
  - 小锁的颜色是主题的 `key:locked badge`（[主题格式](../docs/theme-format.md) 的部位 `badge`、状态 `:locked`），默认主题是强调色；主题把它写成别的颜色时小锁跟着变（默认是强调色只在 JVM 上查；改了色的主题在网页主题制作里做一个、锁上看一次）。
  - （只在 JVM 上查）0.6.3 以前自己导入的数字键盘布局，返回旁边带单独的锁键（`role="lock"`）：点锁键照样锁上，锁键图标换成锁上的、读屏读「解锁」，再点解开。
  - （只在 JVM 上查）自己的数字键盘布局里 返回 右上角已有角标（比如上滑的快捷图标）时，小锁画在左上角；两个上角都有角标时锁画在左上角，那个角标不画。
- **JVM**：`StickyNumbersUatTest.theLockKeepsThroughHidingAndLetterFields`（长按返回锁上、不回字母）、`.held返回IsSaidAndShown`、`CustomPanelTest.aNumberLayoutsOwnLockKeyStillLocks`（自己布局里单独的锁键：点了锁上，图标换成锁上的，读「解锁」）；Rust `locked_返回_wears_a_lock_in_its_corner`（锁着时返回在 `:locked` 状态，右上角一把小锁，字不挪）、`the_default_look_tints_a_locked_number_pads_lock_the_accent`（默认主题小锁是强调色）、`the_lock_takes_the_top_corner_left_free`（右上角有角标时锁在左上角，两角都有时盖掉左上角那个）；设备上跑。
- **iOS**：`StickyPadHarnessTests`：第 1、2、3、5、6 步，经过密码框以后，从数字键盘打开符号面板点一个再回来、同一网页里换到邮箱框、切输入法、布局自带的锁键、收起键盘以后再换 App；拉下控制中心时键盘被系统放掉、换了新的一块也还锁着；第 10 步的控制中心 XCUITest testTheLockedNumbersThroughControlCentre（键盘开着、收起后各一次，再点没用过的框）；第 7–9 步手工（iPhone 不告诉键盘是哪个 App：离开过 App 以后，用过的那个框还锁着，点到别的框解开）。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `BoardsHarness.theNumberPadStaysAcrossFieldsAndItsLockThroughHiding`（第 1–3、5–7 步：锁上、收起再点框、邮箱框、解锁、换应用）。转屏、回桌面、最近任务、通知栏和小锁的样子没有测试，手工看。

### PAN-43 [P1] 锁着时：符号面板返回仍锁着，表情面板返回解开，终端框是字母
- **前提**：B0；testbed `form` 页、`behavior` 页（页下面的 `terminal` 框，TYPE_NULL）。
- **操作**：
  1. 在 `form_text` 点 123、长按 **返回**，点 **符**，再点符号面板的 **返回**；
  2. 到 `behavior` 页点 `terminal` 框；再回 `form` 页点 `form_text`；
  3. 打开表情面板（工具栏的 **表情**，或长按 ⏎ 选 Emoji），点 **返回**；收起键盘，点 `form_text2`。
- **预期**：
  - 第 1 步回到数字键盘，锁还锁着（返回 角上有锁，长按读「解锁」）；
  - 第 2 步 `terminal` 是字母键盘，回到 `form_text` 又是数字键盘、锁着；
  - 第 3 步表情面板的返回回到字母键盘，`form_text2` 也是字母键盘：锁解开了。
- **JVM**：`cargo test` 的 `sticky_numbers_as_kotlin`；两种面板的返回各发什么在设备上看；设备上跑。

### PAN-44 [P1] 符号面板、表情面板里选中的分类看得出
- **前提**：B0；**主题** 依次换成内置的 Material（浅色、深色）、简蓝、墨灰、清新、素雅、机械键帽。
- **操作**：点 **符**，在左边点「箭头」；再打开表情面板（工具栏的 **表情**），点上面的一个分类。
- **预期**：符号面板左边亮着的「箭头」有一块和别的分类不一样的底色（主题色的块，或反色的块），一眼看得出；表情面板上面选中的分类同样有一块底色。主题写了 `picker categories:selected` 就照它画。
- **JVM**：`PickerCategoryShownTest`（每个内置主题、每一版、两种分类栏：选中的底色和别的分类的底色对比不低于 1.5:1，上面的字和这块底不低于 1.8:1）、keyboard-scene `PanelLooksTest.thePickerATheme`（`picker categories:selected` 和 `picker:selected categories` 一样读）；画出来的样子在设备上看。

### PAN-45 [P1] 鸿蒙：表情面板、肤色和搜表情
- **前提**：B0，鸿蒙。
- **操作**：点工具栏的 **表情**，点上面的人物分类，长按 👋，点第二个；再长按 👋，不抬手往右滑到第三个肤色松手；再长按 👋，先滑到最右一个，不抬手往左滑回第三个松手；点 **搜索**，打 xiao，点第一个表情；再连按 ⌫ 4 下，点 **返回**。
- **预期**：长按出来另外 5 个肤色，点的那个上屏；滑的时候高亮的是手指下面那个，松手上屏的就是它（两次都是第三个；脚本没做滑的这两步，手工看）；搜索行里是「xiao」和表情，xiao 不进框，点的表情上屏；⌫ 删的是搜的字母，框里的两个表情都还在。

### PAN-60 [P1] iOS：表情面板、颜文字和按拼音找表情
- **前提**：B0，iOS。
- **操作**：工具栏点 **表情**，点一个；按住一个笑脸半秒再松手；点「最近使用」；到「人物」，按住第一个手势，滑到一个肤色松手；点搜索键，打 kaixin，点找到的第一个；⌫ 点一下，再按住；点上面的「笑脸」；点 `:-)`，点一个颜文字；点 **返回**。
- **预期**：点的都上屏，「最近使用」里有刚点的；没有别的肤色的，按久了松手照样上屏；肤色条在表情上面，松手的那个上屏；情侣、亲吻的表情都在；按住 ⌫ 只清掉搜索的字母，不删框里的字；**返回** 回到字母键盘。关掉「用我的输入习惯」后「最近使用」不显示也不再记，密码框里用的也不记。
- **iOS**：`ios/tools/sim-test.sh` 的 testEmojiPanel、testEmojiHeld、testEmojiNotKept（`unit` 的 harness 测试）、test5LevelsEmoji（高档，开面板前、滚过一遍、关掉后的内存，上限 60 MB）、`RecentStoreTests`、`EmojiInkTests`。

### PAN-61 [P1] 符号面板的网址一栏
- **前提**：B0，拼音，中文标点。
- **操作**：「普通文本」框点 **符** →「网址」，看格子；点 `www.`；打 baidu，按回车上屏字母；再点 **符**，点 `.com`；⌫ 一下。再点 **符**，点锁，点「最近」，点 `www.`。工具栏 ⋯ 里点亮 **全角**，再点一次 `www.`、`/`。
- **预期**：「网址」在「英文」下面；第一屏是 `www. https:// http://`、`.com .cn .com.cn .net`、`.org .edu.cn .gov.cn .io`，`https://`、`@163.com`、`@gmail.com`、`@outlook.com` 占两格，每一项都整个看得见、没有缩小（360 dp 宽、悬浮、单手、横屏也看一遍）。点 `www.` 整段上屏、半角、后面没有空格，回到字母键盘；再点 **符** 还在「网址」；打完是 `www.baidu.com`，⌫ 只删掉 `m`。「最近」里是整段的 `.com`、`www.`，点了也是整段上屏。开着全角时打出来的仍是半角的 `www.`、`/`。
- **JVM**：`PickerDataTest.theAddressTabHasWholePiecesThenMarksAllHalfWidth`（内容和位置）、`PickerDataTest.iosAndHarmonyHaveTheSameSymbols`（iOS、鸿蒙的十一个分类和安卓一字不差）、`PickerSceneCellTest.everyAddressPieceWholeAndNotShrunkAt360dp`（360 dp 宽每一项完整、不缩小，前三行）、`PanelUatTest.anAddressPieceGoesInWholeAndIsKeptWhole`（整段上屏、记住分类、最近、退格）、`BarUatTest.anAddressPieceIsHalfWidthWhateverTheModes`（真引擎，全角、中文标点开着）；设备上跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的 testAddressPieces（全角开着，两格宽、整段上屏、退格）、`SymbolPanelTests.testTheAddressPiecesWholeAfterEnglishAndRemembered`。
- **鸿蒙**：`entry/src/test` 的 AddressPieces（内容、两格的几项、最近和分类的记住）；格子在设备上看。

### PAN-110 [P1] 符号面板的拼音一栏
- **前提**：B0，拼音，中文标点。
- **操作**：「普通文本」框点 **符** →「拼音」（左边最下面，要往上滑），看格子；点 `ǎ`；再点 **符**，看打开在哪一类；点锁，点 `ǖ`、`ń`；⌫ 一下；点「最近」。
- **预期**：一行四个，是同一个元音的四声：`ā á ǎ à`、`ō ó ǒ ò`、`ē é ě è`、`ī í ǐ ì`、`ū ú ǔ ù`、`ǖ ǘ ǚ ǜ`，最后是 `ü ê ḿ ń`、`ň ǹ`，都认得清、没有方框。点一个打一个，⌫ 整个删掉，框里剩 `ǎǖ`；再点 **符** 还打开在「拼音」；「最近」里有这几个。
- **JVM**：`PickerDataTest.thePinyinTabHasAVowelsFourTonesToARow`、`PickerDataTest.iosAndHarmonyHaveTheSameSymbols`（只查内容）；字形、滑到这一类和点按在设备上手工看。
- **iOS**、**鸿蒙**：手工照做。

### PAN-71 [P1] 鸿蒙、iPhone：候选、按钮、符号、表情、条目按下时也振动、出按键音
- **前提**：B0，鸿蒙或 iPhone 真机（模拟器不振；iPhone 要允许完全访问）；**声音与振动** 里 **按键时振动**、**按键音** 都选 **启用**。
- **操作**：1. 打 `nihao`，点一个候选；长按一个候选；点 ⌄ 展开再点一个。2. 点工具栏的按钮、**⋯** 和里面的一个；长按一个按钮。3. 符号面板点分类、点符号、长按一个有别的写法的；表情面板点分类、点表情、长按一个能换肤色的，在弹出的里面左右滑。4. 九键点左边的滑动列、拼音；文本编辑点几个键和 ⌫；剪贴板点一条、长按一条；快速输入列表点一条。5. 两项都改成 **禁用**，各再点几下。6. iPhone：关掉完全访问，点候选和工具栏。
- **预期**：1–4. 每次按下振一下、响一下，和按字母键一样；长按出菜单、弹出别的写法时重一档；表情弹出的里面换一个轻轻一下；文本编辑和剪贴板搜索的 ⌫ 是退格的声音。iPhone 上换肤色不振。5、6. 都不振、不响。
- **iOS**：`TapFeelTests`（点在哪种东西上出哪种声音，遮罩、菜单不出）；harness 的 `ClipOfferHarnessTests.testTheBarAndThePanelsFeelAsKeys`（每点一下正好一次，按键不重复）、`testNothingIsFeltWithoutFullAccess`；触感和声音要在真机上试。
- **鸿蒙**：没有自动的；`pressFeel`、`KeyFeedback` 的触感和声音要在真机上试。

### PAN-70 [P1] 鸿蒙：点 123 打开的数字键盘跨框留着，长按返回锁住
- **前提**：B0，鸿蒙；一个有几个普通框、一个数字框、一个邮箱框的页（备忘录、浏览器表单都行）。
- **操作**：1. 普通框里点 123，换到另一个普通框、数字框、再回普通框；换到邮箱框，再回普通框。2. 点 123，长按 **返回**；收起键盘，点别的普通框、邮箱框、再点普通框；点 **符**，从符号面板返回；换到别的 App 的框。3. 锁着时再长按 **返回**；锁着时点一下 **返回**。4. 在 **按键字符和快捷键** 里把 ⌫ 的上滑设成 **表情**、下滑设成 **符号面板**；点 123，点 **符**，在 ⌫ 上上滑打开表情面板，再在 ⌫ 上下滑打开符号面板，点 **返回**。
- **预期**：1. 普通框、数字框里一直是数字键盘；邮箱框是字母，之后的普通框也是字母。2. 长按时震一下、不回字母，**返回** 角上出现小锁；收起再弹出、换普通框都是数字键盘带小锁，邮箱框是字母，之后的普通框又是数字键盘；从符号返回是数字键盘，还锁着；别的 App 里解开，是字母。3. 再长按小锁消失、键盘不变；点一下回到字母、锁解开。读屏把长按念成「锁定」「解锁」。4. 回到数字键盘，不是字母。
- **自动**：`harness/Boards.test.ets` 的 `theNumberPadStaysAcrossFieldsAndItsLockThroughHiding`（`harmony/tools/harness.sh`）；规则见 Rust `sticky_door::tests`。

### PAN-90 [P0] 鸿蒙：符号面板的分类、点符号打出并回到键盘，括号成对、⌫ 一起删
- **前提**：鸿蒙，B0。
- **操作**：点 **符**，看左边的分类，往下滑到底；点「中文」分类，点「《」；点 ⌫；再点 **符** 看左边；「括号」分类里逐个点 ❨ （ ❲ ❴ 「 【，每点一个后点 ⌫。
- **预期**：分类依次是常用、中文、英文、网址、括号、箭头、数学、序号、图形、全角、拼音；点「《」后框里是「《》」，面板关掉回到字母；一下 ⌫ 两个都没了；用过以后最上面多一个「最近」；括号都这样。

### PAN-91 [P0] 鸿蒙：数字键盘左列先露出 + - * /，按 →| 换框还是数字键盘，左列回到开头；收起再点同一个框停在原处
- **前提**：鸿蒙，B0；输入测试台「回车键」页。
- **操作**：点 `ime_next`、**123**，看左列；往下滑，点 `%`、`(`；删光；左列滑下去，按 →| 到 `ime_previous` 看左列；再把左列滑下去，收起键盘，点 `ime_previous`、**123** 看左列。
- **预期**：一开始是 + - * /，往下有 % , : ( ) #；框里是 `%()`；换到下一个框还是数字键盘，左列回到 + - * /；收起再点同一个框，左列停在收起前的地方。
- **鸿蒙**：单元测试 ColumnGap.test.ets 的 aColumnMadeAnewStartsWhereItCameToRestAndAnotherFieldsAtItsFirst。

### PAN-190 [P1] iOS：符号面板的锁、上次停的表情页都记得住
- **前提**：B0，iOS，开了允许完全访问。
- **操作**：点 **符**，点 **锁**；打开表情面板，点到颜文字；重启手机（或连开几个大 App 让系统收掉键盘）；点 **符**，连点两个符号；点工具栏的表情。再点一次 **锁**，表情停在表情页，重来一遍。
- **预期**：锁还锁着，选完符号留在面板里；表情打开的是颜文字。第二遍锁开着，打开的是表情。没开完全访问时锁只在这次管用，会提示改动不保存。
- **iOS**：harness 测试 testTheLockAndTheEmojiPageAreKept（PanelsHarnessTests）、testQuickPhrasesSayWhy（FullAccessHarnessTests）。

### PAN-191 [P1] 鸿蒙：键盘重启后，符号锁、表情页、剪贴板停的那页都还在
- **前提**：B0，鸿蒙。
- **操作**：1. 点 **符**，点 **锁**；打开表情面板，点到颜文字；打开剪贴板，点 **收藏**。2. 重启手机（或连开几个大 App 让系统收掉键盘）；点 **符**，连点两个符号；点工具栏的表情；打开剪贴板。3. 在别的 App 里复制一段字，再打开剪贴板。4. 在 App 里存一份备份，回来点开 **锁**，再恢复这份备份，点 **符**。
- **预期**：2. 锁还锁着，选完符号留在面板里；表情打开的是颜文字；剪贴板打开的是 **收藏**。3. 打开的是 **最近**，刚复制的在最前面。4. 又锁上了。
- **鸿蒙**：harness 的 whatWasLeftOpenIsThereForTheNextProcess（PanelsHarness）；拖过的按钮是 theLoneButtonsPlaceDraggedToIsThereForTheNextProcess（PanelHarness）；备份见 `KeyboardPicks.test.ets`；剪贴板打开哪一页是 Rust 的 `clipboard_pages::opening`，和安卓同一条。

### PAN-192 [P1] 鸿蒙：在幽默自己的框里点的表情、符号不进「最近」
- **前提**：B0，鸿蒙；设置里 **用我的输入习惯** 开着。
- **操作**：打开幽默输入法 App，在设置搜索框里打开表情面板点 🐙，再打开看 **最近使用**；换成备忘录的框，同样点 🐙，再打开看；符号面板点「※」照样来一遍。
- **预期**：两次都打出来。App 自己的框里点过后 **最近使用** 里没有它，备忘录里点过后排在第一个。
- **鸿蒙**：harness 的 whatIsPickedInTheAppsOwnBoxesIsNotAmongTheRecentlyUsed（PanelsHarness）。UAT 包里自己的框当别的应用用，要用平常的包看。
