# 02 全键盘

区域代号 `KB`。全键盘：拼音、双拼、英文、码表共用的 26 键键盘。

### KB-01 [P0] 点字母打拼音，候选栏显示候选
- **前提**：B0。
- **操作**：点 n、i。
- **预期**：框里还是空的；`ni` 显示在候选栏上方那一行里；键盘上方的工具栏换成候选栏，第一页有"你"。
- **JVM**：`BarUatTest.lettersTypedPutTheCandidatesOnTheBar`（真宿主：点 n i 拼音行「ni」、候选栏有「你」、框里还空）和 `HostReplayUatTest.spaceCommitsTheFirstSentence`（打 nihao 有候选、空格上屏）；设备上留作冒烟（真引擎和真数据下的第一屏候选）。

### KB-02 [P0] [共用] 英文里点字母直接打出字母
- **前提**：B0，点地球键切到英文。
- **操作**：点 o、k，再点空格。
- **预期**：框里是「ok 」（单词后自动加了空格）。
- **JVM**：`KeysUatTest.englishLettersTypeThemselvesASpaceAfter`（:lib:ime-eval:uatTest，真数据）（英文 ok 空格后框里「ok 」）；设备上不跑。

### KB-03 [P0] 向上滑字母键打出键角的数字
- **前提**：B0。
- **操作**：手指按在 w 键上向上滑再松开。
- **预期**：框里是「2」，没有拼音候选。
- **JVM**：`KeyboardUatTest.swipingALetterUpTypesItsCorner`（上划 w 只向引擎发一次角标 2）；设备上不跑。

### KB-04 [P1] 长按字母键后直接松手打出键角的字符
- **前提**：B0。
- **操作**：长按 e 键，弹出字符后不移动手指直接松开。
- **预期**：框里是「3」。
- **JVM**：`KeyboardUatTest.aLongPressLetGoTypesTheCorner`（长按 e 原地松开只发角标 3）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testALetterHeld。

### KB-05 [P1] 长按弹出更多字符，滑到哪个打哪个
- **前提**：B0。
- **操作**：长按 q 键，弹出一排字符后手指滑到 `Q` 上再松开。
- **预期**：弹出的字符里有 `1` 和 `Q`；框里是「Q」。
- **JVM**：`KeyboardUatTest.aLongPressesChoicesTypeWhereTheFingerIs`（长按 q 弹出 1 和 Q，滑到 Q 松开只发 Q）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testALetterHeld。

### KB-06 [P1] 打中文时键角显示中文标点
- **前提**：B0。
- **操作**：看 m 键和 v 键的键角。
- **预期**：m 的键角是「、」，v 的键角是「？」（全角）。切到英文后再看，分别是 `\` 和 `?`。
- **JVM**：`KeyboardUatTest.cornersShowChinesePunctuationWhileChinese`（标点开着时 m、v 角标是、和？，英文时是 \ 和 ?）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testTheCornersMarks。

### KB-07 [P0] Shift 让下一个字母大写
- **前提**：B0，点地球键切到英文。
- **操作**：点 ⇧，点 h，点 i。
- **预期**：候选栏最左边是「Hi」；点空格后框里是「Hi 」。
- **JVM**：`KeysUatTest.shiftCapitalisesTheNextLetter`（:lib:ime-eval:uatTest，真数据）（Hi 第一、空格后「Hi 」（⇧ 送出大写由 KeyboardUatTest KB-08 看））；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testShiftMakesTheNextLetterACapital。

### KB-08 [P1] 双击 Shift 大写锁定
- **前提**：B0，点地球键切到英文。
- **操作**：快速点两下 ⇧，点 o、k；再点一下 ⇧，点 a。
- **预期**：锁定后 ⇧ 键样子变了（表示锁定），o、k 都是大写，候选最左是「OK」；再点 ⇧ 解除锁定后打的 a 是小写。
- **JVM**：`KeyboardUatTest.shiftTwiceLocksCaps`（双击 Shift 状态为大写锁定，O K 都是大写，再按一下回到小写）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testShift。

### KB-09 [P0] 退格删除一个字
- **前提**：B0，「普通文本」框里已有「你好」，光标在末尾。
- **操作**：点 ⌫ 一次。
- **预期**：框里是「你」。
- **JVM**：`KeyboardUatTest.backspaceOnce`（点一下退格只发一次 BackSpace）；设备上不跑。

### KB-10 [P1] 退格把一个表情整个删掉
- **前提**：B0，从表情面板打一个「👍🏽」（带肤色的），光标在它后面。
- **操作**：点 ⌫ 一次。
- **预期**：表情整个消失，框里为空，不留下半个字符或方框。
- **JVM**：`KeyboardFieldsUatTest.backspaceTakesAnEmojiWithItsSkinToneWhole`（带肤色的表情一次退格删光）；设备上不跑。

### KB-11 [P0] 按住退格连续删除
- **前提**：B0，在「长文本」框里把光标放在末尾。
- **操作**：按住 ⌫ 约 2 秒再松开；再按住 ⌫，按住时手指左右挪一点（不到半个键宽），约 2 秒后松开。
- **预期**：按住期间一个接一个地删，越删越快；松开就停。手指挪一点也照样连续删（只有真正横滑才变成选择，见 KB-12）。
- **JVM**：`KeyboardUatTest.holdingBackspaceRepeatsFasterTillLetGo`（按住退格连删且第二秒比第一秒多，松手即停；手指小幅移动照样连删）；设备上不跑。

### KB-112 [P1] 打拼音时按住退格，删完拼音就停
- **前提**：B0。
- **操作**：点 n i h a o，点空格上屏（框里是「你好」）；再点 n i h a o，按住 ⌫ 约 4 秒（删完拼音后接着按住）再松开。再按住 ⌫ 约 2 秒再松开。
- **预期**：第一次按住：拼音一个字母一个字母删光，编码行和候选消失，然后就停；接着按住、再松开也不删，框里还是「你好」（一个字也没删）。第二次按住（没在打字）：框里的字照常连着删，删空。一下一下点 ⌫ 照旧：删完拼音接着点就删框里的字。双拼、九键、14/18 键、形码、笔画筛选、英文在框里打着的词，以及实体键盘按住 Backspace，同样删完正在打的就停。
- **JVM**：`BackspaceHoldHostTest`（真 KotlinHost、脚本引擎：按住删完拼音停、框里的字不动，再按住删框里的字；没在打字时按住照常连删；一下一下点删完拼音接着删框里的；实体键盘按住 Backspace 一样；按下后长按等待里另一指上屏了，连删不动框里的字；英文在框里打着的词删完就停）。设备上跑全拼这一条。

### KB-12 [P1] 在退格键上向左滑选中并删除光标前的文字
- **前提**：B0，「普通文本」框里已有「今天天气很好」，光标在末尾。
- **操作**：手指按在 ⌫ 上向左慢慢滑一段，先不松手看一眼，再松手。
- **预期**：滑动时光标前的文字随滑动距离被选中（高亮）；松手后选中的部分被删掉。
- **JVM**：`KeyboardUatTest.swipingBackspaceLeftSelectsAndDeletes`（退格左滑选中光标前的字，松手删掉）；设备上不跑。

### KB-395 [P1] 退格左滑选中删除也能往上挪跨行，往下最多缩回光标
- **前提**：B0。输入测试台（`types` 页）的「多行」框（`multiline`）里写三行 `one`、`two`、`three`（回车换行），光标放在 `three` 的 `r` 后面；再到「普通文本」单行框里写 `one two three`，光标放在同样的位置（`r` 后面）。
- **操作**：多行框里手指按在 ⌫ 上往左挪一个字（约 10 dp），不松手往上挪一行（约 28 dp），看一眼，松手。撤回（⌫ 下滑恢复），再按在 ⌫ 上往左挪一个字，往下挪一行，看一眼，松手。单行框里往左挪一个字再往上挪一行，松手。
- **预期**：多行框往左先选中 `r`；往上挪后选区的起点到上一行差不多同一列（`two` 的 `o` 前面），终点还在光标，选中「o、换行、thr」；松手删掉，剩两行 `one`、`twee`（光标在 `tw` 后面）。⌫ 下滑把删掉的放回原处。往下挪时选区缩回、不越过光标：没有选中光标后面的 `ee`，松手什么也不删。单行框里上挪不做事，松手只删 `r`。
- **JVM**：`SwipeSelectLinesHostTest.backspaceSwipeSelectsUpALineAndDeletesItNeverPastTheCursor`（真 `KotlinHost` + 真 `EditText`：上一行后选 6..11、松手删掉；往下落在光标后面时选区收回光标、松手不删；单行框不换行）；Rust：`swipe_selection` 的 `a_back_swipe*`（起点不越过光标）、`key_touches::tests::backspace`（多行框里出 `DeleteLines`）、鸿蒙 `swipe_selects::tests::backspaces_swipe_goes_up_and_down_lines_never_past_where_it_began`。
- **鸿蒙**：`harmony/tools/harness.sh` 的 SwipesHarness.backspaceSlideTakesLines（「你好」换行「我们」，⌫ 左挪再上挪一行，松手后「我们」和换行都删掉）。

### KB-13 [P1] 打拼音时向左滑退格清空正在打的拼音
- **前提**：B0。
- **操作**：点 z h o n g g u o，然后在 ⌫ 上向左滑并松手。
- **预期**：正在打的 `zhongguo` 整个消失，框里为空，候选栏回到工具栏。
- **JVM**：`KeyboardUatTest.swipingBackspaceWhileTypingClearsThePinyin`（有拼音时退格左滑让引擎 reset 清掉拼音）；设备上不跑。

### KB-14 [P0] [共用] 打中文时逗号句号是中文标点
- **前提**：B0。
- **操作**：点 n i h a o，点空格，再点底排的 **，**，再点 **。**。
- **预期**：框里是「你好，。」。
- **JVM**：`HostCasesUatTest.commaAndFullStopAfterChineseAreChinese`（宿主的标点模块，「你好，。」）；设备上不跑。

### KB-15 [P1] [共用] 跟在数字后面的逗号也是中文的
- **前提**：B0。
- **操作**：向上滑 q 键打出 1，再点底排的 **，**。
- **预期**：框里是「1，」。
- **JVM**：`HostCasesUatTest.aCommaAfterADigitIsChinese`（「1，」）；设备上不跑。

### KB-16 [P1] 长按逗号弹出更多标点，挪一点换一个，两排都能选到
- **前提**：B0。
- **操作**：长按底排的 **，**，看弹出；不挪松手；清空，再长按 **，** 往右挪约 25dp 松手；清空，再长按 **，** 往上挪约 25dp 松手；清空，长按 l 键往上挪很远（超过弹出框）再松手。
- **预期**：弹出两排标点，依次是 . ? ! : ; " ' ( ) ~ 的中文形式，浮在键的上方；第一次是一开始选中的那个（「。」），往右挪一点是它右边那个，往上挪一点是它上面那个；挪过头停在最上一行，照样打出一个（不会什么都不打）。
- **JVM**：`KeyboardUatTest.holdingTheCommaOffersTwoRows`（长按逗号弹出两行标点，原地松开打出第一个，往右、往上、上移很远松开都打出一个）；设备上不跑。

### KB-17 [P0] 在空格键上左右滑移动光标
- **前提**：B0，点「长文本」框，光标在末尾。
- **操作**：手指按住空格键向左滑一段再松开；再向右滑一点。
- **预期**：向左滑时光标随手指往前移，滑得越远移得越多；向右滑往后移；不打出空格。
- **JVM**：`KeyboardUatTest.spaceSlidesMoveTheCursor`（空格左滑发几次 Left，右滑短一点发更少的 Right）；设备上不跑。

### KB-18 [P0] 有候选时空格上屏第一个候选
- **前提**：B0。
- **操作**：点 s h i j i a n，点空格。
- **预期**：框里是候选栏原来的第一个候选（例如「时间」），候选栏回到工具栏或显示联想。
- **JVM**：`KeysUatTest.spaceCommitsTheFirstCandidate`（:lib:ime-eval:uatTest，真数据）（shijian 空格上屏第一候选、没有剩下的拼音）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testSpaceTakesTheFirstCandidate。

### KB-19 [P0] [共用] 打拼音时回车把字母原样上屏
- **前提**：B0。
- **操作**：点 a b c，点回车键。
- **预期**：框里是「abc」，没有换行。
- **JVM**：`KeysUatTest.returnCommitsTheLettersAsTyped`（:lib:ime-eval:uatTest，真数据）（abc 回车上屏「abc」）；设备上不跑。

### KB-20 [P1] 搜索框的回车键是"搜索"
- **前提**：B0，点「搜索」框。
- **操作**：看回车键的图标；点 a，点回车键（打拼音时先把字母上屏），再点一次回车键。
- **预期**：回车键是放大镜图标；第二次点回车后页面执行了搜索：「搜索」框下面出现"搜索：a"，框失去焦点，键盘收起；框里是「a」，没有换行。
- **JVM**：`KeyboardUatTest.searchFieldsReturnSearches`（搜索框回车键是搜索，按下执行搜索不换行）；设备上不跑。

### KB-21 [P1] "下一项"框的回车跳到下一个输入框
- **前提**：B0；打开一个回车是"下一项"（`IME_ACTION_NEXT`）、下面还有一个框的原生输入框，点它。模拟器上用调试包的测试宿主 `TypingHostActivity` 带 `--ez next true`（「第一项」「第二项」两个框，见 README"测试宿主"；测试页的 WebView 浏览器不理输入法的"下一项"）；真机上也可以在 Chrome 里点测试页的「下一项」框（下面是「不要提示」框）。
- **操作**：点回车键。
- **预期**：回车键图标是"下一项"箭头；点了以后焦点跳到下面的框（「第二项」，Chrome 里是「不要提示」）。
- **JVM**：`KeyboardUatTest.nextFieldsReturnGoesOn`（下一项框回车键是下一项，按下执行 NEXT）；设备上不跑。

### KB-22 [P0] 网址框里逗号句号换成 / . .com
- **前提**：B0，点「网址」框。
- **操作**：看底排空格两边的键；点 **.com**。
- **预期**：底排有 **/**、**.** 和 **.com**（没有中文逗号句号）；框里是「.com」。
- **JVM**：`KeyboardUatTest.addressFieldHasSlashDotAndDotCom`；设备上不跑。

### KB-23 [P1] 长按 .com 有 .cn .net .org
- **前提**：B0，点「网址」框。
- **操作**：长按 **.com**，滑到 `.cn` 松手。
- **预期**：弹出 `.cn`、`.net`、`.org`；框里是「.cn」。
- **JVM**：`KeyboardUatTest.holdingDotComOffersMore`（长按 .com 弹出 .cn .net .org，选 .cn 上屏）；设备上不跑。

### KB-24 [P0] 邮箱框打拼音字母再按 @，字母原样上屏
- **前提**：B0，点「邮箱」框。
- **操作**：点 x i a o m i n g，再点 **@** 键，再点 q q，点 **.com**。
- **预期**：框里是「xiaoming@qq.com」，没有出现汉字。
- **JVM**：`KeysUatTest.anEmailFieldsLettersBeforeAtAreCommittedAsTyped`（:lib:ime-eval:uatTest，真数据）（邮箱框 @ 和 .com 按共用的规则（board 的 `pending_input.rs`）先把字母原样上屏：「xiaoming@qq.com」）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testPinyinInAnEmailGoesInAsTyped。

### KB-25 [P1] 网址框里数字和符号原样打出
- **前提**：B0，点「网址」框。
- **操作**：向上滑 w 键打 2，长按 h 键选 `/`。
- **预期**：框里是「2/」（半角）。
- **JVM**：`HostCasesUatTest.anAddressFieldTypesDigitsAndMarksAsTheyAre`（网址框打 2、/ 得「2/」）；设备上不跑。

### KB-26 [P0] 括号成对，光标停在中间
- **前提**：B0。
- **操作**：长按 k 键选 `(`（打中文时是「（」）。
- **预期**：框里是「（）」，光标在两个括号中间。
- **JVM**：`cargo test` 的 `a_bracket_comes_in_pairs_the_cursor_between`；设备上不跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testPairs（符号面板的 `(`、`)`、`(`、⌫：`()`、`()`、`()()`、`()`，KB-26–28 一起）；XCUITest testFullWidthPairs（长按 k、l 的「（」「）」：「（）」、⌫ 一起删、「（你好）」）；`ffi-ios` 的 `editing::pairs` 单测和 replay 的 pairs 门。

### KB-27 [P1] [共用] 打右括号跳过已有的那个
- **前提**：B0，按 KB-26 打出「（）」，光标在中间，再打 n i 空格出「你」。
- **操作**：长按 l 键选右括号「）」。
- **预期**：框里是「（你）」，只有一个右括号，光标在最后。
- **JVM**：`cargo test` 的 `the_closing_bracket_steps_over_the_one_there`；设备上不跑。
- **iOS**：见 KB-26 的 testPairs。

### KB-28 [P1] [共用] 紧接着退格把一对一起删掉
- **前提**：B0，按 KB-26 打出「（）」，光标在中间。
- **操作**：点 ⌫。
- **预期**：框里为空。
- **JVM**：`cargo test` 的 `a_backspace_right_after_deletes_the_pair`；设备上不跑。
- **iOS**：见 KB-26 的 testPairs。

### KB-348 [P1] 上滑、下滑设成一对符号，光标停在中间
- **前提**：B0-设置，**按键 → 按键字符和快捷键 → 全键盘**：q 的下滑设成文字 `“”`，w 的下滑设成文字 `《`；回测试页点「普通文本」框。
- **操作**：下滑 q；点 ⌫；下滑 w。再到「密码」框、「电话」框各下滑 q。最后关掉 **通用输入 → 括号和引号成对输入，光标停在中间**，回「普通文本」框清空后下滑 q。
- **预期**：下滑 q 后框里是「“”」，光标在两个中间；⌫ 把两个一起删掉，框空了；下滑 w 后是「《》」，光标在中间（和符号面板点「《」一样，PAN-30）。「密码」框、「电话」框里是「“”」，光标在最后。这个开关关掉后也是光标在最后。
- **JVM**：`TypedPairsUatTest.aSwipesPairLeavesTheCursorBetween`（「“|”」、⌫ 后空、「《|》」，密码框、电话框、只收按键的框和关掉时「“”|」）；Rust `youmo-board` 的 auto_pairs 测试和编辑 parity 语料，鸿蒙 `pairs_tests::a_whole_pair_goes_in_with_the_cursor_between`；设备上做一次 q 的下滑（经设置页真的设好，看光标）。
- **iOS**：FlowsUatHarnessTests.testAPairOnAKey。

### KB-349 [P1] 长按列表里的一对符号，选它或滑到它，光标停在中间
- **前提**：B0-设置，**按键 → 按键字符和快捷键 → 全键盘**：k 的长按添加 `（）` 并设为首选，l 的长按添加 `【】`；回测试页点「普通文本」框。
- **操作**：上滑 k（打出首选）；长按 l 选 `【】`。再到「密码」框上滑 k。
- **预期**：上滑 k 后框里是「（）」，光标在中间；再长按 l 选 `【】` 后是「（【】）」，光标在「【」和「】」中间。「密码」框里是「（）」，光标在最后。
- **JVM**：`TypedPairsUatTest.aLongPressListsPairLeavesTheCursorBetween`（「（|）」、「（【|】）」，密码框「（）|」）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testAPairOnAKey。

### KB-30 [P1] 按键时弹出放大的字符
- **前提**：B0。
- **操作**：按住 a 键不松手，看手指上方。
- **预期**：手指上方弹出一个放大的"a"；松手后消失。
- **JVM**：`KeyboardUatTest.aKeyHeldShowsItLarger`（按住 a 弹出放大的 a，松手收起）；设备上不跑。

### KB-31 [P1] 编码行嵌在键盘里时，拼音那一行是键盘自己的，打字时不挡应用、键盘不变高
- **前提**：B0-设置，**外观 → 大小与样式 → 编码行** 改成「嵌在键盘里」（默认的「浮在键盘上方」见 ST-48：没有这一行，浮条盖在应用上），测试页地址改成 `fields.html#chat`（只显示「聊天」框，它和"发送"按钮贴在页面底部，像聊天应用的输入栏），点「聊天」框：键盘弹出后它紧贴键盘上沿。
- **操作**：看工具栏上方；点 n i h a o；再点 ⌫ 五下删光。
- **预期**：没打字时工具栏上方留着一行空白（和工具栏同色）；打字时 `ni hao` 出现在这一行里，「聊天」框和「发送」按钮一点都没被挡住；整个过程中键盘上沿和「聊天」框的位置都不动。

## 滑行输入

前提里的 **滑行开**：B0-设置，**通用输入** 的 **在键上划** 里选 **滑行输入**（所有输入法共用这一个设置，和 **笔画/声调筛选** 只能选一个，见 ST-46），回测试页点「普通文本」框。

### KB-32 [P1] 滑行输入默认关闭
- **前提**：B0，点地球键切到英文。
- **操作**：手指按在 h 上，不抬手依次划过 e、l、o，在 o 上抬起。
- **预期**：没有画出手指走过的线，也没有上屏一个词；看设置 **通用输入**，**在键上划** 是 **关**。
- **JVM**：`KeyboardUatTest.glideIsOffByDefault`（滑行默认关，从 h 滑到 o 不会滑行出词）；设备上不跑。

### KB-33 [P0] 英文划词：连同空格上屏，先上屏打着的词，换候选、退格整个删，后接标点
- **前提**：B0-英文，在 **通用输入** 的 **在键上划** 里选 **滑行输入**。
- **操作**：点 o k；手指按在 h 上，不抬手依次划过 e、l、o，在 o 上抬起；接着划 w-o-r-l-d；点候选栏里另一个词（例如第二个）；再划一次 h-e-l-l-o，点 ⌫；再划一次 h-e-l-l-o，打一个逗号 `,`。
- **预期**：划的时候键盘上画出手指走过的线；第一次抬手后框里是「ok hello 」（ok 像按了空格那样先上屏），候选栏是它可能的其他词；划 world 后是「ok hello world 」（中间只有一个空格）；点候选后刚上屏的 world 换成那个词；再划出 hello 后点一下 ⌫，整个 hello 连同空格删掉，前面那个词还在；最后划 hello 再打逗号，结尾是「hello, 」（空格移到逗号后面）。
- **JVM**：`HostCasesUatTest.aGlideGoesInWithItsSpaceItsWordChangedOrErasedWholeAMarkTakesTheSpace`（上屏、换词、退格、标点）+ `KeyboardFieldsUatTest.aGlideDrawsTheFingersTrail`（轨迹截图）+ `TextSceneWiringTest.aGlideReadsEachLetterWhereTheKeySendingItIsWhateverItsId`（字母键按键发的字母认，不看 id：主题包布局的 id 不是字母照样滑行、每个字母读在发它的键上；两个键发同一个字母只认布局里靠前的那个；按下时的气泡也是键发的那个字母，不是它的 id。拼音下测，认键各输入法共用）+ `KeyboardFieldsUatTest.aGlideIsReadAfterASwipesTouchIsTakenAway`（手指在滑选键上时被系统打断，之后照样滑行）；设备上不跑。

### KB-35 [P1] 快速点击、上下短划和长按不算滑行
- **前提**：滑行开，切到英文。
- **操作**：快速依次点 o、k；在 q 上往上短划；长按 e。
- **预期**：框里先是「ok」（逐个字母，没有画线）；短划打出 q 的角标符号；长按 e 照常弹出更多字母。
- **JVM**：`KeyboardUatTest.tapsShortSwipesAndHoldsAreNoGlide`（开了滑行，点按、角标上划、长按都照常，不当成滑行）；设备上不跑。

### KB-36 [P1] 密码、网址、邮箱框里不滑行
- **前提**：滑行开，切到英文，点「密码」框。
- **操作**：划 h-e-l-l-o；再点「网址」框、「邮箱」框各划一次。
- **预期**：三个框里都没有画线，也没有整词上屏（这几种框里不能滑是定下的规则，见 docs/settings.md「滑行输入」）。
- **JVM**：`KeyboardFieldsUatTest.noGlideInAPasswordAnAddressOrAnEmail`（密码/网址/邮箱不滑行，密码框截图）；设备上不跑。

### KB-38 [P1] 空格长按为"无"时，按住再松开是一个空格
- **前提**：B0，**按键 → 长按空格** 设为"无"（默认是语音输入），切到英文，点「普通文本」框。
- **操作**：点 a b；按住空格约 1 秒不动，再松开。
- **预期**：框里是「ab 」；没有弹出任何东西（长按空格是语音输入时，在密码框里也是这样）。
- **JVM**：`KeyboardUatTest.holdingTheSpaceSetToNothingIsOneSpace`（空格长按设为无时按住不弹东西，松手只打一个空格）；设备上不跑。
- **鸿蒙**：`DailyHarness/noGlideAndNoHeldSpaceUnlessAsked`。
- **iOS**：`BoardsHarnessTests/testAHeldSpaceDoesWhatIsChosen`（「无」、安卓备份带来的「语音输入」都是一个空格）。

### KB-39 [P1] 键上的字母跟着 Shift 变大小写，三排都是
- **前提**：B0（全拼；L 右边的 ; 键这时藏着，但一样会碰到这个问题）。
- **操作**：看键盘上的字母；点一下 ⇧ 再看；再点一下 ⇧。
- **预期**：没开 Shift 时三排字母都是小写（包括最下面一排 z x c v b n m），开了 Shift 三排都是大写，再点回到小写。
  （0.3.0 发版前发现：加了 ; 键以后最下面一排一直显示大写。）
- **JVM**：`KeyboardUatTest.shiftChangesAllThreeRows`（三排字母关/开/关；图）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testShift。

### KB-106 [P1] 全键盘打拼音时 ⇧ 是分词
- **前提**：B0（全拼，全键盘）；读屏关。
- **操作**：点 x i，看 ⇧ 的位置；点它，再点 a n，看编码行和候选；点「西安」。再把输入法换成双拼（自然码），点 x i、⇧ 的位置、a j（自然码的 an）。
- **预期**：没打字时那里是 ⇧；打出 `xi` 后变成写着「分词」的键（字和 14 键的分词键一样，宽度和位置同 ⇧），点了编码行是 `xi'an`，候选有「西安」，选了框里是「西安」，键又变回 ⇧（字母小写）。双拼下一样：打字时是分词，编码里有分隔，选「西安」上屏。键盘没有闪一下或整个重画（其它键不动）。开着读屏时，打字中摸到这个键念「分词」。
- **JVM**：`ShiftSeparatorTypedTest.shiftSplitsXianWhilePinyinIsTyped`（真引擎：xi 分词 an 是 xi'an，选西安上屏，分词的位置同 ⇧、读「Syllable separator」，上屏后是 ⇧）、`ShiftSeparatorTypedTest.shiftSplitsOnZiranmasFullKeyboard`（真引擎，自然码：xi 分词 aj，选西安上屏）、`ShiftSeparatorCanvasTest.pinyinTypedSwapsShiftKeepingTheScenes`（打字开始做一次画面，之后来回复用）、`ShiftSeparatorCanvasTest.aFieldsActionAndTheSeparatorReuseTheKeptScenes`（带「发送」的框：回车字样和分词分开变，之后各轮全用留着的画面）、`TextBoardSceneTest.separatingShowsTheSeparatorInShiftsPlace`；设备上截图看打字中的「分词」。
- **iOS**：FlowsUatHarnessTests.testTheDividerInShiftsPlace。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `CommonHarness.shiftIsTheSeparatorWhilePinyinIsTyped`（全拼：xi 分词 an，选西安，键变回 ⇧）。双拼、读屏没有测试，手工看。

### KB-107 [P1] 分词不动 ⇧ 的状态；英文、码表打字时 ⇧ 不变
- **前提**：B0（全拼，全键盘）。
- **操作**：点 x i，点「分词」，点 a n，点空格。清空，点 ⇧（字母变大写），点 x i，点「分词」，点 a n，点空格；看字母。切到英文打 `he`，看 ⇧ 的位置；切到五笔打 `gg`，看那个位置。
- **预期**：分词打出 `'`，不是大写的 `"`。先点了 ⇧ 的那次：第一个字母作大写 `X` 直接进框，⇧ 随之用掉，后面的照常是拼音 `i'an`，上屏后字母是小写。英文打字时那里仍是 ⇧（点了下一个字母大写）；五笔打字时那里仍是 ⇧（五笔没有「拼」键），不是分词。按住 ⇧ 时打出第一个字母（另一指）、在分词上松手：打出分词，⇧ 不变。按住「分词」时上屏（另一指点空格）再松手：⇧ 和按下前一样；什么都不打，三个平台一样（这个键是打完之前画的，不让它打出「‘」；安卓 0.8.0 及以前会打出「‘’」）。之后导入的、恢复 0.6.1 及以后做的备份带进来的主题自带全键盘布局（没写分词键），在 **外观 → 布局** 里选它给拼音用后，⇧ 一直是 ⇧：打拼音时点它字母变大写，不打 `'`；升级时已装的见 ST-143，旧备份恢复的见 PR-63。
- **JVM**：`ShiftSeparatorCanvasTest.aShiftKeptBesideTheSeparatorStaysShift`（布局另有分词键、⇧ 还在时点 ⇧ 仍是 ⇧）、`ShiftSeparatorCanvasTest.theSeparatorKeepsShiftAsItWas`（分词发 `'`、不带 Shift，打完 ⇧ 还开着）、`ShiftSeparatorCanvasTest.shiftDownAsTypingBeginsUpIsTheSeparator`（⇧ 上按下、换成分词后松手发 `'`）、`ShiftSeparatorCanvasTest.theSeparatorLiftedAfterTypingEndedTypesNothingAndKeepsShiftOnce`（打完才松开的分词什么也不发，⇧ 不用掉）、`ShiftSeparatorCanvasTest.aThemesOwnShiftStaysShiftWhilePinyinIsTyped`（没分词键的主题布局 ⇧ 照旧是 Shift，点、长按都不发 `'`）、`ShiftSeparatorCanvasTest.aThemesPlainApostropheKeyUsesUpShiftOnce`（主题里发 `'` 的普通键照旧：带 Shift，一次性大写用掉）；设备上切英文、五笔看一眼。
- **iOS**：FlowsUatHarnessTests.testTheDividerInShiftsPlace（⇧ 点一下时 x 作大写 X 直接进框、⇧ 随之用掉，分词仍是 `'`；按住 ⇧、另一指打 x、松手：打出分词，之后没有大写）。按住「分词」时上屏再松手没有测试，手工看。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `BoardsHarness.aShiftLiftedOnceItIsTheDividerTypesIt`（按住 ⇧、另一指打 x、松手：打出分词，⇧ 不变）、`CommonHarness.shiftIsTheSeparatorWhilePinyinIsTyped`（英文打字时 ⇧ 不变）。先点了 ⇧ 的那次、五笔、按住「分词」时上屏再松手没有测试，手工看。

### KB-41 [P2] 等长按时已滑出键的下边，弹出后第一下往旁边挪不关掉
- **前提**：B0。
- **操作**：长按 q，等弹出时手指往下挪到键的下边外约 3dp；弹出后往右挪约 25dp（不往下）松手。
- **预期**：框里打出弹出框里的一个字符（不是空）：弹出后第一次挪动没有把弹出框关掉。25dp 不到一个弹出键宽，焦点通常还在手指下那个字符上（如「1」）。
- **JVM**：`KeyboardUatTest.aFirstMoveSidewaysAfterSlippingOffKeepsThePopup`（手指滑出 q 下沿后第一次横移，长按照样出结果）；设备上不跑。

## 笔画筛选（键盘这一半）

前提里的 **笔画开**：B0-设置，在 **通用输入** 的 **在键上划** 里选 **笔画/声调筛选**，回测试页点「普通文本」框。笔画怎么筛候选见 PY-103、PY-104、T9-57、SP-25，划多远才算一笔见 KB-101–104 和 ST-134。

### KB-42 [P1] 打着拼音时在键上画一笔：发出这一笔，不打字母
- **前提**：笔画开。
- **操作**：打 hao；从 w 往右划过三个键抬起（横）；从 t 往下划两行（竖）；从 o 往左下划（撇）；从 e 往右下划（点）；从 e 往右划再往下拐（折）；再从 x 往上划两行；接着从 x（最下一行）往下划一个多键高、在 e 上往右下划一个多键高、在 a 上往右划一个多键高（都要超过 **筛选灵敏度** 的距离，默认「中」是 0.48 个键高，约 4mm）；再点一下 q。然后在 **输入法 → 拼音** 里把 **键盘** 选成「14 键」，打 hao，从 GH 往下划两行；再把键盘选成「九键」，点 9 2 6 4，从 2 往右下划。最后键盘换回全键盘，横过手机（分体），打 hao，从 T 和 Y 中间的空白处往下划两行，再在空白处点一下。最后到测试页「网址」框（`url`），切到拼音打 hao，从 w 往右划过三个键。
- **预期**：划的时候画出手指走过的线，抬手后编码行末尾依次多出 一 丨 丿 丶 乛，候选跟着筛，没有打出字母，也没有滑行出词。往上划不算一笔，编码行不变。短的那三下也各是一笔（竖、点、横），不打出角标（短过灵敏度的距离是点按，见 KB-101）；点一下 q 照常打出 q。14 键、九键上一样能画（14 键上竖、九键上点）。分体时从中间空白处起笔也是一笔（竖），点一下空白处什么也不发生。网址框里也一样是一笔横（0.7.3 起只有密码框不画，见 KB-43）。
- **JVM**：`StrokeUatTest.aStrokeDrawnWhilePinyinIsTypedIsSentAsOneTheKeysNone`（26 键短的、长的五种笔画都只发笔画键，没有滑行，向上不发，点按照旧；门槛见 Rust `a_stroke_starts_12_dp_on_whatever_the_keys_width`）、`StrokeUatTest.theNineAndFourteenKeysSendAStrokeToo`（拼音九键、14 键、18 键和双拼九键各发一笔，不发别的键）、`StrokeUatTest.aStrokeStartsInTheSplitGapTooATapOrAGlideThereDoNothing`（横屏分体，从中间空白起笔发一笔，点空白不发键，开滑行输入时从空白划不滑行；空白怎么认只由这一条和下面两条查）、`aSecondFingerOnALetterWhileOneRestsInTheGapTypesIt`（一指停在空白、另一指点字母照常打字母）、`aStrokeFromTheGapCancelledSendsNothingAndLeavesNoTrail`（划到一半被取消不发、线消失）、`noOtherLayoutHasAGap` 和 `theSweepFindsTheSplitGap`（不分体的全键盘、单手、14 键、18 键、九键、注音都没有空白，分体的有）、`StrokeUatTest.anAddresssFieldDrawsStrokesAPasswordsNone`（网址、邮箱框发笔画，密码、看得见的密码框不发）；筛候选见 `StrokeFilterUatTest`；设备上不跑。
- **iOS**：KeysUatHarnessTests.testStrokesOnKeysOfSeveralLetters、testATonesLineOnFourteenKeys（14 键、18 键、双拼九键）。

### KB-144 [P1] 笔画筛选开着，键上自己设了下滑「笔画：横」：打着拼音往下滑发横，不画竖（GitHub #14）
- **前提**：B0；**通用输入** 的 **在键上划** 选「笔画/声调筛选」；**按键 → 按键字符和快捷键 → 全键盘**，点 q，**下滑** 选命令「笔画：横」，确定（q 的上滑不动）。
- **操作**：回「普通文本」框打 wo；在 q 上往下滑一行；按退格；在 w 上往下滑一行；按退格；在 q 上往上滑一行；在 q 上往右划过两个键。
- **预期**：q 下滑后编码行末尾多一个 一（横），不是 丨（竖），候选按横筛；w 下滑（没设）多一个 丨（竖）；q 上滑（没设，默认长按首选）照样当成画笔画，往上划不算一笔，编码行不变；q 往右划是画出的横。都不打出 q、w 的字母或角标。把 **在键上划** 改回「关」后 q 下滑照样发横（ST-120）。
- **JVM**：`SwipeSlotsUatTest.underStrokeFilterAKeysOwnWayWinsItsOtherWaysAndOtherKeysStillDraw`（全键盘：q 下滑发横、w 下滑画竖、q 上滑不发）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testAKeysOwnStrokeBeforeTheLineDrawn。

### KB-350 [P1] 刚上屏、刚删空马上下划：照常全选、剪切
- **前提**：笔画开；**按键 → 长按和滑动** 的 **打字时不触发编辑类滑动** 开着（默认）。测试页「普通文本」框先打几个字。
- **操作**：打 hao，在 a 上往下划一行；点空格上屏，马上（不到半秒）在 a 上往下划一行；点框里字的末尾取消全选，打 hao，按退格删空拼音，马上在 x 上往下划一行。
- **预期**：打着拼音那一划什么也不做（笔画开时是一笔竖），键盘上方不出提示。上屏后马上那一划就是全选，不用停；删空后马上在 x 上划就是剪切：没选中字，整框剪掉，框里空了（被挡时框里的字原样留着）。只在编码区有字（或刚点了第一个字母、拼音还没显示出来）时才挡。
- **JVM**：`SwipeSlotsUatTest.aSwipeThatEditsRightAfterAPickRunsAtOnce`（a 下滑：打着拼音不全选，上屏后马上全选）；Rust `key_touches/tests.rs` 的 `right_after_a_pick_a_swipe_runs`、`typing.rs` 的 `a_pick_ends_it_at_once`。
- **iOS、鸿蒙**：harness 测试查打着拼音划了不触发、上屏后马上划就运行（iOS testAnEditingSwipeWhileTypingDoesNothing，鸿蒙 KeySwipesHarness/anEditingSwipeWhileTypingDoesNothing）；删空后马上划手工照做（规则在共用的 Rust 触摸里）。鸿蒙的 **打字时不触发编辑类滑动** 在设置页的 **外观** 里。

### KB-351 [P1] 没开笔画/声调筛选、打着拼音下划 v：什么也不出，开关关掉照旧粘贴
- **前提**：B0（**在键上划** 是「关」）；剪贴板里有一段字。
- **操作**：打 hao，在 v 上往下划一行；点空格上屏，马上在 v 上往下划一行；在 **按键 → 长按和滑动** 关掉 **打字时不触发编辑类滑动**，回来打 hao，在 v 上往下划一行。
- **预期**：打着拼音那一划什么也不出：不粘贴、不打 v，编码行还是 hao，不出提示（见 KB-350）。上屏后马上划就是粘贴。关掉开关后，打着拼音下划 v 先上屏首选再粘贴（0.7.2 的做法）。
- **JVM**：`SwipeSlotsUatTest.withoutTheStrokeFilterAnEditingSwipeWhileTypingDoesNothingTheSwitchOffRunsIt`；设备上跑一遍看不出提示。
- **iOS、鸿蒙**：harness 测试到「上屏后马上划」为止（键是 g，命令是光标到开头）：iOS `ios/tools/sim-test.sh unit` 的 testAnEditingSwipeWhileTypingDoesNothing，鸿蒙 `harmony/tools/harness.sh` 的 KeySwipesHarness/anEditingSwipeWhileTypingDoesNothing；关掉开关那步手工照做（鸿蒙的开关在设置页 **外观** 里）。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### KB-352 [P1] 打字时照常的滑动：上滑「？」、空格的编辑菜单、切换输入法、英文
- **前提**：B0；**按键 → 按键字符和快捷键 → 全键盘**：q 的下滑设命令「编辑菜单」，w 的下滑设命令「光标到开头」，e 的下滑设命令「切输入法」。
- **操作**：打 hao，在 l 上往上划（长按首选「？」之类，以键角为准）；点空格上屏后马上再上划 l；打 hao，在空格上往上划；打 hao，在 q 上往下划、在 w 上往下划；在 e 上往下划；换到英文，点 h 后马上在 a 上往下划。再把 **在键上划** 选成 **笔画/声调筛选** 重做一遍。
- **预期**：两次上划都打出键角的字符（打着拼音时先上屏首选）；打着拼音时空格上滑照常弹编辑菜单；q、w 下划什么也不出（不弹菜单、光标不动；开了笔画/声调筛选时是一笔竖）；e 下划照常切到下一个输入法；英文点 h 后下划 a 照常全选（英文不开编码区）。
- **JVM**：`SwipeSlotsUatTest.whileTypingTheFirstsSwitchesAndTheSpacesSwipesStillRun`；Rust `key_touches/tests.rs`（EditMenu、FieldStart 槽打字时被挡，空格上滑照常）。
- **iOS**：FlowsUatHarnessTests.testUsualSwipesWhileTyping 测了打字时和刚按空格后 l 上滑、e 切换输入法；空格的编辑菜单、q 和 w 不动、英文的 a、开着笔画/声调筛选那一轮手工照做。
- **iOS、鸿蒙**：鸿蒙手工照做（同 KB-350）。iOS 的英文虽把正在打的词留在引擎里，也不算打字中：点 h 后马上下划 a 照常全选，和安卓一样（iOS harness testSwipeCommands 开着开关测英文的 x 后马上 s 上滑）。

### KB-353 [P1] 只从没有下滑命令的键起笔
- **前提**：笔画开；**通用输入 → 在键上划** 下面的 **只从没有下滑命令的键起笔** 打开。
- **操作**：打 hao，在 a 上往下划一行；在 s 上往下划一行；按退格；在 **按键 → 滑动方向** 里去掉 **下滑**，回来打 hao，在 a 上往下划一行。再把 **键盘** 选成「九键」，点 9 2 6 4，在 2 上往下划、在 5 上往下划。
- **预期**：a 上那一划不画笔画、也不全选（打字时被挡，见 KB-350），编码行不变；s 上是一笔竖。下滑关掉后 a 上也是一笔竖。九键 2（下滑有命令）上不起笔，5 上是一笔。
- **JVM**：`StrokeUatTest.withPlainKeysAKeyWithASwipeDownCommandStartsNoStroke`；Rust `key_touches/tests.rs` 的 plain keys。
- **iOS、鸿蒙**：手工照做（同 KB-350）。

### KB-43 [P1] 没打字、选了滑行输入、快速输入、英文和笔画键盘上划，都不是笔画
- **前提**：笔画开。
- **操作**：什么都没打时从 w 往右划过三个键；在 **通用输入** 的 **在键上划** 里选 **滑行输入**，打 hao 后同样划一次；再改选 **笔画/声调筛选**，长按「符」进快速输入打 ab 后划一次；换到英文打 hel 后划一次；换到笔画打一撇后在键上划一次。密码框、看得见的密码框（测试台 `types` 页的 `pw_text`、`pw_visible`）里放拼音键盘打 hao，从 w 往右划过三个键：设备上密码框自动换成英文（PR-03），这一步只在 JVM 上做。
- **预期**：没打字时划了不发笔画（按键照常）。选了滑行输入时这一划是滑行，不是笔画。快速输入里打的不是拼音，划了不发笔画。选了笔画/声调筛选时英文里既不滑行也不发笔画，笔画键盘上还是它自己的点按和滑动（五笔等码表 0.8.1 起能画，见 TBL-141）。密码框（含看得见的密码）里打着拼音划也不发笔画。
- **JVM**：`StrokeUatTest.withNothingTypedGlideChosenOrEnglishNoStrokeIsSent`、`StrokeUatTest.anAddresssFieldDrawsStrokesAPasswordsNone`（密码框）；设备上不跑。

### KB-101 [P1] 打着拼音点键时手指滑了一点：还是点按这个键
- **前提**：笔画开，**筛选灵敏度** 是「中」（默认）。
- **操作**：打 hao；按住 q 往右滑约 2.5mm（15dp，不到 q 键宽的一半）抬起；再打 hao，按住 q 往下滑同样一段抬起；再打 hao，按住 q 往右划到 w 上（约 5mm）再滑回 q 中间抬起；再打 hao，按住 q 往右慢慢滑大半个键高（超过中档的 0.48 个键高，约 4mm），看手指下有没有线。再打 hao，一只拇指按住 q 往下滑约 2.5mm 不抬，另一只拇指按 a，先抬 q 再抬 a（两手快打时常有）。然后在 **输入法 → 拼音** 把 **键盘** 选成「九键」，点 9 2 6 4，按住 2 往右下滑约 3mm 抬起。
- **预期**：前两次都和点一下 q 一样，编码行是 `haoq`（或候选随 q 变），编码行里没有笔画，手指下也不画线。划到 w 再滑回来的那次是一笔（横），编码行末尾多一个 `一`，没打 q：算不算笔画看手指离按下的点最远到过哪里，不看抬手的地方。慢慢滑时，过了约半个键高才开始画线。两只拇指那次编码行是 `haoqa`，q、a 都打出，没有笔画。九键上滑一点和点一下 2 一样（编码行多一个 2 键的码），不发笔画。
- **JVM**：`StrokeUatTest.aFingerThatSlidesShortOfTheLiftDistanceIsTheKeysTap`（横、竖、斜、向上向左 15–23.5dp 都和点按发的键一样；先到 30dp 再回 5dp 是一笔；线过了灵敏度才画；九键滑 18dp 和点 2 一样；14 键上从 GH 左边按下划 15dp 和点左边发的码一样，落点照算）、`CustomGestureViewTest.aSwipesTapAndAStrokeLiftedShortHaveWhereTheFingerCameDown`（这样补出的点按和上下滑没设东西时的点按都带按下的位置）、`StrokeUatTest.aShortStrokeAsAnotherFingerLandsIsItsTapAndTheOtherKeyTypedToo`（两只拇指快打：q 往下滑了 14dp 时 a 按下，q 先抬再抬 a，q、a 都打出，不发笔画）、`FieldRestartTouchUatTest.aTapWaitingForTheOtherThumbOutlivesItsFieldsRestart`（九键上两只拇指都按着时同一个框重启输入，两个键照打）；起笔 12dp 见 Rust `a_stroke_starts_12_dp_on_whatever_the_keys_width`，抬手判定见 Rust `in_key_heights_within_bounds`、`a_fast_short_stroke_waits_for_what_comes_next`；设备上不跑。

### KB-102 [P1] 点在键边上、手指滑出这个键：还是打这个键
- **前提**：笔画开，**筛选灵敏度** 是「中」。
- **操作**：打 hao；在 s 键靠左边缘的地方按下，往左滑出 s 键（滑进 a 键约 2mm）抬起。
- **预期**：打出的是 s（编码行 `haos`），不是 a，也没有笔画：打着拼音时，没划够灵敏度距离的一下按按下的那个键算。
- **JVM**：`StrokeUatTest.aTapNearTheEdgeSlidingOffTheKeyIsStillItsTap`（离 s 左边 3dp 按下，滑出键外 11dp，和点 s 发的键一样）；设备上不跑。

### KB-103 [P2] 慢慢画一竖：长按弹出来之前就是一笔
- **前提**：笔画开。
- **操作**：在 **按键** 里把 **长按延迟** 依次设成「短」「中」「长」，每次回测试页打 hao，在 e 上用约半秒慢慢往下画一竖（约 7mm）抬起。
- **预期**：三种长按延迟下都是一笔竖：编码行末尾多一个 `丨`，不弹长按的候选框，不打 e 也不打长按的字符。手指一过 12dp（约 2mm）就算开始划了，后面再慢也不会变成长按。
- **JVM**：`StrokeUatTest.aSlowStrokeIsReadBeforeAnyLongPress`（长按 200、300、450ms，40dp 竖画 480ms，都发一笔竖）；设备上不跑。

### KB-104 [P1] 真机触摸上：滑一点是点按，划过灵敏度是一笔
- **前提**：笔画开，**筛选灵敏度** 是「中」（默认）。
- **操作**：打 hao，在 q 上 0.15 秒往右滑 15dp（约 2.5mm）抬起；清空，再打 hao，在 q 上 0.15 秒往右划 80dp（约 13mm，远过中档的 0.48 个键高）抬起。
- **预期**：第一次编码行是 `haoq`，没有笔画；第二次编码行末尾多一个 `一`，没打 q。这条是 KB-101 在系统真正的触摸事件上的冒烟：判定由 JVM 测，这里看设备上的触摸（取样、触摸溢出）不改变结果。

## 网址和邮箱建议

### KB-44 [P0] 空的邮箱框，候选栏给出邮箱后缀，光标留在 @ 前面
- **前提**：B0，没打过邮箱地址（或在 **通用输入 → 网址和邮箱** 里全部清空过）。
- **操作**：点「邮箱」框，看候选栏；点「@gmail.com」。
- **预期**：候选栏依次是 @qq.com、@163.com、@gmail.com、@outlook.com、@126.com、@foxmail.com、@icloud.com；点后框里是 `@gmail.com`，光标在 @ 前面，接着打的名字在它前面。「普通文本」框里不出现这些。
- **JVM**：`AddressUatTest.anEmptyEmailFieldOffersTheSuffixesTheCursorStaysBeforeTheAt`（空邮箱框七个后缀依次排好，点后光标在 @ 前，普通框没有）；设备上不跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testAddresses（App 自己的邮箱框，`-fieldKeyboard email`；网页里的邮箱框报普通文字框，不出后缀，见 docs/platforms.md；工具栏收起时空框给 @qq.com 起头的后缀，点 @gmail.com 后打 zhang 成 zhang@gmail.com，KB-44、KB-45 一起；同一框里滑行不出词：那一笔是 h 的上滑，打出它的首选 /，同安卓）；`ffi-ios` 的 `addresses_door`、kept 的 `addresses` 单测。

### KB-45 [P0] 邮箱框打了名字，点后缀补在后面，光标到末尾
- **前提**：B0，点「邮箱」框。
- **操作**：打 zhang；点候选栏的「@163.com」。
- **预期**：框里是 `zhang@163.com`，光标在末尾；地址完整后候选栏不再给后缀。
- **JVM**：`AddressUatTest.aNameTypedGetsTheSuffixTheCursorAtTheEnd`（打 zhang 点 @163.com 成 zhang@163.com、光标在末尾，之后不再给）；设备上不跑。
- **iOS**：见 KB-44 的 testAddresses。

### KB-46 [P1] 邮箱框 @ 后面打的字母筛选后缀
- **前提**：B0，点「邮箱」框。
- **操作**：打 zhang@g，看候选栏；点给出的那一项。
- **预期**：只剩「@gmail.com」；点后框里是 `zhang@gmail.com`，光标在末尾。
- **JVM**：`AddressUatTest.afterTheAtTheLettersTypedFilter`（@g 只剩 gmail.com，点后补全）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testLettersAfterTheAt。

### KB-47 [P0] 网址框：空框给 https:// 和 www.，打了主机名给 .com 等后缀
- **前提**：B0，点「网址」框（空的）。
- **操作**：看候选栏，点「https://」；再打 www.example，看候选栏，点「.cn」。清空，打 天气，看候选栏。
- **预期**：空框给「https://」「www.」；点 https:// 后只剩「www.」；打了 www.example 给 .com、.cn、.com.cn、.net、.org；点后框里是 `https://www.example.cn`，光标在末尾，候选栏不再给后缀（主机名已经有后缀了）。左边一列的 .com 键照旧。打 天气 不给后缀（汉字当不了主机名）。
- **JVM**：`AddressUatTest.aUrlFieldGetsItsStartsThenTheSuffixes`（空框两项，https:// 后只剩 www.，主机名后五个后缀，点 .cn 补在光标处，之后不再给；天气 不给）；设备上不跑。

### KB-48 [P1] 候选栏用自己改过的后缀列表
- **前提**：B0-设置。
- **操作**：**通用输入 → 网址和邮箱 → 邮箱后缀** 只留 qq.com 并添加 work.cn，拖到最前；**网址后缀** 只留 .io（或添加 .io 拖到最前）；回测试页点「邮箱」框看候选栏；点「网址」框打 github 看候选栏。改完到 **邮箱后缀**、**网址后缀** 的菜单里「重置」恢复。
- **预期**：邮箱框是 @work.cn、@qq.com；网址框第一个是 .io。
- **JVM**：`AddressUatTest.theUsersOwnListsAreOffered`（自己的两个列表照顺序出现）；设备上不跑。

### KB-49 [P1] 打过的邮箱地址会记住，常用的后缀排前面
- **前提**：B0，「记住打过的邮箱地址」开着（默认）。
- **操作**：在「邮箱」框打 zhang.san@outlook.com，点「普通文本」框再点回「邮箱」框，清空，看候选栏；打 zh 看候选栏。
- **预期**：空框第一个是 zhang.san@outlook.com，后缀里 @outlook.com 排到最前；打 zh 时 zhang.san@outlook.com 在最前，点它整个地址替换 zh。关掉「记住打过的邮箱地址」后不再给记住的地址、打的地址也不记，但已记住的留着、后缀的次数照样记；再打开，zhang.san@outlook.com 又出现。网址框只记后缀（如 .org），不记网址本身。
- **JVM**：`AddressUatTest.addressesTypedAreRememberedAndTheirSuffixesComeFirst`（离开框后记下地址和后缀次数，按开头给出、替换已打的；关掉后不给、不记，已记的留着，打开又给；网址只记后缀）；设备上不跑。

### KB-50 [P1] 无痕框和「不用我的输入习惯」时什么都不记
- **前提**：B0，浏览器开无痕窗口（或用带 `IME_FLAG_NO_PERSONALIZED_LEARNING` 的邮箱框）。
- **操作**：在无痕的邮箱框打 secret@gmail.com，离开；回普通窗口的「邮箱」框看候选栏。再在 ⋯ 菜单里关掉「用我的输入习惯」，打 li@126.com，离开再回来。
- **预期**：无痕框里照样给后缀，但 secret@gmail.com 不出现，@gmail.com 也没有排前；关掉输入习惯后候选栏只按列表顺序给后缀、不给记住的地址，li@126.com 也没记下。
- **JVM**：`AddressUatTest.incognitoFieldsAndNoHabitsLearnNothing`（无痕框照样给、什么都不记；不用输入习惯时不显示也不记）；设备上不跑。

### KB-51 [P1] 框重新开始成别的类型，栏上不留上一个的建议
- **前提**：B0，测试页 `fields.html`。
- **操作**：点「邮箱，聚焦两秒后变成电话框」，先看到后缀，等两秒它变成电话框。
- **预期**：变成电话框时栏上的邮箱后缀立刻没了，电话框里什么也不给（换成拨号盘）；再点一次这个框（又先变回邮箱框）又给后缀。
- **JVM**：`AddressUatTest.aRestartedFieldOffersNothingOfTheOneBefore`（同一个框重新开始成电话框、普通框都清掉，改回邮箱框又给）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testAnotherKindOfFieldHasNoSuffixes。

### KB-52 [P1] 只在离开框时记，收起键盘、转屏、框重新开始都不算
- **前提**：B0，「记住打过的邮箱地址」开着，没记过地址。
- **操作**：在「邮箱」框打 zhang@qq.c，收起键盘再点回来（或转屏、或在设置里改一个会重建键盘的选项）；打完 zhang@qq.com；点「普通文本」框；回「邮箱」框清空看候选栏。
- **预期**：只记下 zhang@qq.com 一个，@qq.com 只记一次；半截的 zhang@qq.c 没有记下。
- **JVM**：`AddressUatTest.halfAnAddressIsNotLearnedTillTheFieldIsLeft`（收起再弹出、设置重建键盘、转屏、同一个框重新开始，四种都不记半截的，离开后记完整的一次）；设备上不跑。

### KB-53 [P1] 应用自己填好的地址不记，选没选中都一样
- **前提**：B0，没记过地址。
- **操作**：点测试页的「预填的邮箱」（me@qq.com，聚焦时全选），不改内容，挪一下光标，收起键盘，换到别的框；回一个空的「邮箱」框看候选栏。
- **预期**：这个框有选区时栏上不给建议；离开后没有记下 me@qq.com，@qq.com 也没有因此排得更前。
- **JVM**：`AddressUatTest.anAddressTheAppFilledInIsNotLearnedWhateverIsSelected`（预填加全选，挪光标、收起再弹出，离开后什么都没记）；设备上不跑。

### KB-54 [P1] 网址后缀打了一半，点后缀是补完不是再加一个
- **前提**：B0，点「网址」框。
- **操作**：打 baidu.c，看候选栏，点「.com」。清空，打 sina.com.c，看候选栏，点「.com.cn」。清空，打 sina.cn.c，看候选栏。
- **预期**：只给 .com、.cn、.com.cn（.net、.org 对不上）；点后框里是 `baidu.com`，不是 `baidu.c.com`，之后不再给后缀。sina.com.c 只给 .com.cn（不在 .com 后面再加 .com、.cn），点后是 `sina.com.cn`。sina.cn.c 什么都不给（打了一半的 .c 对不上能接在 .cn 后面的后缀，也不另给整段后缀）。
- **JVM**：`AddressUatTest.aSuffixHalfTypedIsFinished`（baidu.c 只给三个，点 .com 成 baidu.com；sina.com.c 只给 .com.cn，点后成 sina.com.cn；sina.cn.c 不给）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testAHalfTypedEnding。

### KB-55 [P2] 首次解锁前、超长的内容里什么都不记
- **前提**：B0；手机重启后还没解锁过（直接启动模式）。
- **操作**：锁屏界面能打字的邮箱框里打 zhang@163.com，换到别的框；解锁后在一个已有 300 多个字的邮箱框末尾打 zhang，看候选栏，打完 zhang@163.com，换到别的框。
- **预期**：解锁前打的没有记下；超长的框里不给建议，离开后也没记。
- **JVM**：`AddressUatTest.beforeTheFirstUnlockOrInALongTextNothingIsLearned`（直接启动模式下不记；光标前超过 256 个字时不给、不记）；设备上不跑。

### KB-56 [P1] 网页里共用一个名字的几个框照样分开记
- **前提**：B0，没记过地址；一个网页或 Compose 界面，两个邮箱框（第二个应用填好了 old@x.com），再一个邮箱框和一个空的邮箱框（收件人、抄送）。
- **操作**：在第一个框打 me@qq.com，点第二个框，不改，点别的框；在收件人框打 a@163.com，点抄送框不打，点主题框；回空邮箱框看候选栏。
- **预期**：记下 me@qq.com 和 a@163.com；old@x.com 没记。
- **JVM**：`AddressUatTest.fieldsThatShareANameAreToldApartByTheirText`（同一个名字、内容不同就是另一个框：预填的不记，换到空的抄送框时记下收件人的）；设备上不跑。

### KB-57 [P1] 换输入法时记下最后的框，全部清空后不再记清空前打的
- **前提**：B0，没记过地址。
- **操作**：在邮箱框打 zhang@qq.com，收起键盘，到 **通用输入 → 网址和邮箱** 点「全部清空」，回到这个框再换到别的框；然后在邮箱框打 li@163.com，切换到别的输入法；再切回来看记住的地址。
- **预期**：zhang@qq.com 没有记回来；li@163.com 记下了。
- **JVM**：`AddressUatTest.theLastFieldIsLearnedAsTheKeyboardGoesNotWhatTheSettingsForgot`（清空后回到同一个框，原来的内容不算改过；服务销毁时记下最后的框）；设备上不跑。

### KB-58 [P1] 回复全部时只记自己加的地址
- **前提**：B0，没记过地址。
- **操作**：点测试页的「预填的邮箱」（me@qq.com），把光标挪到末尾，打 `, li@163.com`，换到别的框；回一个空的「邮箱」框看候选栏。
- **预期**：记下 li@163.com，候选栏头一个是它；me@qq.com 没有记，@qq.com 也没有因此排得更前（@163.com 记了一次）。
- **JVM**：`AddressUatTest.onlyTheAddressAddedToWhatTheFieldStartedWithIsLearned`（预填 me@qq.com 再加 li@163.com，离开后只记 li@163.com，@163.com 计一次、@qq.com 不计）；设备上不跑。

### KB-59 [P1] 网址框里预填的网址不计后缀，自己打的才计
- **前提**：B0，没记过地址。
- **操作**：点测试页的「.org 的链接」（预填 https://www.python.org/doc?a=1），把光标挪到末尾，打 `&b=2`，换到别的框；点「网址」框，清空，打 github 看候选栏。清空，打 x.org，换到别的框；再回「网址」框，清空，打 github 看候选栏。
- **预期**：第一次 github 后面第一个仍是 .com（预填网址的 .org 没有计）；自己打过 x.org 之后，第一个是 .org。
- **JVM**：`AddressUatTest.aUrlFieldsStartingHostIsNotCountedAddedOnesAre`（预填 .org 网址只往后加参数，离开后 .org 不计、github 后仍是 .com 在前；自己打 x.org 离开后 .org 计一次、排到最前）；设备上不跑。

### KB-60 [P1] 打到一半从最近任务切到别的应用，回来时拼音栏和候选栏是空的
- **前提**：两个应用都开过、各有一个输入框（例如联系人的新建和搜索）。
- **操作**：在 A 的框里打 `nih`，看到候选；按最近任务键，点 B 的卡片，键盘在 B 的框里弹出。再点地球键，编码行左上角冒出输入法的字标（「拼」「En」）的那一秒里按 Home 键回桌面，过两秒回到 B，点输入框。
- **预期**：拼音栏和候选栏都是空的，没有 nih；接着打 a 只出 a 的候选。回到 B 时编码行上没有字标。
- **JVM**：`EngineCasesUatTest.anAppUnboundWithACodeTypedLeavesTheNextFieldsPanelEmpty`；2026-11-02 还在 redroid 上时手动跑过一次（没在模拟器上重跑）。
- **Rust**：`the_name_goes_as_its_field_is_left`、`an_app_unbound_after_the_next_one_bound_leaves_no_code_before_that_ones_field_opens`（cargo test）。

### KB-61 [P1] 字母下滑是快捷键，上滑是长按首选
- **前提**：B0，上滑、下滑是默认（上滑长按首选，下滑快捷键），测试页输入框里有字。
- **操作**：a 键下滑；s 键下滑；a 键上滑。密码框里 c 键下滑。
- **预期**：a 下滑全选；s 没有快捷键，打出 s；a 上滑打出键角的 @；a、c、x、v、z、y 的左上角（**滑动图标位置** 里下滑的默认）画着快捷键图标，键角的小字在右上（上滑的默认）。密码框里 c 下滑什么也不做。
- **JVM**：`BaseKeyboardTest.aLettersSwipeDownIsItsShortcutAndUpItsFirst`；设备上的冒烟见报告（真 `EditText` 里全选、复制、粘贴、撤销）。

### KB-62 [P1] 空格上滑是编辑菜单，退格上滑清除、下滑恢复
- **前提**：B0，上滑、下滑是默认，输入框里有字。
- **操作**：空格上滑不松手，左挪一格松开；框里写 `one two three`，选中 `two` 退格上滑；光标放在 `one` 后再上滑两次；退格下滑三次；打拼音 `nihao` 时退格上滑，再下滑。换到 B0-九键，打 6 4，点音节栏上第一个音节，退格上滑清除，再退格下滑。开着 TalkBack（做法同 MN-13）时空格上滑，手指在编辑菜单的格子上移动。
- **预期**：空格上滑出一排五格（全选、剪切、复制、粘贴、撤销），在键盘上方（"已复制"这类提示出现的地方，手指挡不住），粘贴对着空格；和菜单重叠的提示先收起，按键出错的提示（「词库没装上」这类）和菜单开着时新来的提示藏到菜单后、菜单收起后出现；候选栏上的提示不受影响；左挪一格松开是复制。悬浮键盘、横屏时也在键盘上方。第一次上滑删掉 `two`，接着删掉光标前的 `one`，再删掉光标后的部分，框空了；每次提示"已清除"带撤销。下滑三次按倒序放回，最后 `two` 又是选中的。打拼音时上滑只清掉拼音串，什么都不上屏；下滑拼音串回来，候选照旧。清除后打了字再下滑，提示"没有可恢复的内容"。九键在音节栏选了音节后清除的，下滑也提示"没有可恢复的内容"，拼音不回来（14、18 键的音节栏一样）。TalkBack 按格子上的字读（全选、剪切、复制、粘贴、撤销），不读 select_all 这类内部名字。
- **JVM**：`BaseKeyboardTest.theSpaceUpIsTheEditMenuAndTheBackspaceUpAndDownClearAndRestore`（弹出编辑菜单；退格上下滑发出清除、恢复）；菜单在键盘上方、提示收起、左挪一格松开复制见 `SwipePopupScreenshotTest.theEditMenuIsAboveTheKeyboardAndPicksAsBefore`，出错提示藏起再回来见 `SwipePopupScreenshotTest.aFailureIsHiddenUnderTheEditMenuAndBackAsItGoes`、`UndoChipTest.theEditMenuPutsAwayWhatWasDoneAndHidesAFailureTillItGoes`，摆放规则见 Rust `finger_menus_as_kotlin`，竖屏、紧凑、悬浮、横屏的样子见 `SwipePopupScreenshotTest` 的 `edit_menu_*` 金样；清除和恢复对输入框做什么、倒序放回、改动后不放回，只给出部分光标前文本的应用里清除只删那部分、撤销放回光标处、在光标前打了字就不放回，光标前什么都不给的应用里清除光标后的部分、撤销后放回，光标回到原处而不是开头见 Rust `edit_plan_as_kotlin`、`shortcut_commands_as_kotlin`；最后一种设备上在输入测试台的 `null_before` 框里手工看见 KB-88；光标刚挪、输入框的报告还没到就清除的，放回后光标在输入框那时报告的位置（不是清除时滞后的那个）见 `KeyShortcutsHostTest.aClearMadeBeforeTheCursorsReportIsInIsPutBackWithTheCursorWhereItIsReportedThen`；拼音串清掉不上屏见 Rust `retype_goes_to_the_engine_as_escape_and_never_to_the_app_an_escape_key_does`；TalkBack 读格子的字见 `SwipePopupScreenshotTest.theEditMenusCellsAreReadByTheirLabels`；设备上的冒烟见报告。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `CommonHarness.backspaceUpClearsAndDownPutsBack`（退格上滑清除、下滑恢复；没有选中的字）。空格的编辑菜单、选中时清除、打拼音时清除没有测试，手工看。

### KB-105 [P1] 编辑菜单看得清选了哪一格
- **前提**：B0，输入框里有字；主题依次换成 Material 浅色、Material 深色、Deep Blue（再看一个自己的 3.0 主题更好）；Android 12+ 的 Monet（动态取色）也看一眼。
- **操作**：空格上滑不松手，左右挪到全选、剪切、复制、撤销；在密码框里同样上滑，挪到复制。
- **预期**：没选的格子是长按弹出的底色、图标是长按弹出的字色，手指所在的那一格是回车键的颜色（白色或主题的回车字色图标），一眼看得出选的是哪一格，挪到哪格哪格变色；选中的格子比别的大一点、形状不变。密码框里复制、剪切是淡的，挪上去时那一格仍是回车色、只是淡下去，看得出选中了但不能用。
- **JVM**：画出来的样子见 `SwipePopupScreenshotTest` 的 `edit_menu_*` 金样（`uprightOnTheCanvas`、`compactOnTheCanvas`、`floatingOnTheCanvas`、`turnedOnTheCanvas`）和 `KeyShortcutsScreenshotTest.theEditMenuOverTheSpace`（选中「粘贴」）；每个内置主题浅色深色里选中格和其它格的底色对比不低于 1.6:1 见 Rust `the_menus_cell_in_focus_stands_out_in_every_built_in_theme`；格子的颜色、大小、不能用的淡下去见 Rust `a_menus_cell_in_focus_is_larger_and_returns_colour_one_disabled_faded`，选中的那格不能用时仍是回车色、只是淡下去见 `a_menus_cell_in_focus_that_is_disabled_keeps_returns_colour_faded`；3.0 主题换算见 Rust `look_theme.rs`（data/look-theme，不在 `uat.py jvm` 的结果里）。设备截图见报告。

### KB-113 [P1] 关掉地球键，用滑动切输入法
- **前提**：B0，输入法里启用拼音和英文；**按键 → 显示语言切换键** 关掉；**按键字符和快捷键** 里把 q 的上滑设成 **切输入法**。
- **操作**：看底排；q 上滑；再 q 上滑；打着拼音 `ni` 时 q 上滑。鸿蒙上再把 **输入法** 里只留拼音，q 上滑。再把空格的上滑也设成 **切输入法**：点 123，在数字键盘上空格上滑；再点 123、长按 **返回** 锁住，空格上滑，长按 **返回** 解开；再到数字框里空格上滑。
- **预期**：底排没有地球键，q 右上角画着地球图标（和地球键一样）；命令列表里「切键盘」后面是「切输入法」「选输入法」。第一次上滑换到英文，空格上写着英文；再上滑回到拼音，没打出 q。打着拼音时上滑和点地球键一样。只有一个输入法时（鸿蒙）弹出输入法列表，说没有输入法可供切换，带 **添加**，不是没反应。点 123 打开的数字键盘上切输入法，换到的字母键盘露出来；锁住的、数字框自带的数字键盘不动（选输入法、切键盘也是这样）。
- **JVM**：`InputMethodCommandsHostTest.aSwipeOfSwitchInputMethodIsTheGlobesTap`、`aSwipeOfSwitchInputMethodWhilePinyinIsTypedIsTheGlobesTapToo`、`aSwipeOfSwitchInputMethodOnTheNumberKeyboardShowsTheLetters`、`aPickOfChooseInputMethodOnTheNumberKeyboardShowsTheLetters`、`aSwipeOfChooseKeyboardOnTheNumberKeyboardShowsTheLetters`、`aNumberFieldKeepsItsNumbersThroughTheSwitches`（鸿蒙 `KeySwipesHarness/switchesOverTheNumberPadShowTheLetters`）；存、读、旧版本读到新命令见 ime-core `SwipeSlotsTest.theInputMethodCommandsRoundTripAndALaterVersionsCommandIsSkipped`。设备截图见报告。
- **鸿蒙、iOS**：每块字母键盘和自己的布局上没有地球键、空格变宽：`BoardsHarness/noLanguageKeyAWiderSpaceOnEveryKeyboard`、`BoardsHarnessTests/testNoLanguageKeyAWiderSpaceOnEveryKeyboard`。

### KB-114 [P1] 选输入法：滑出一排输入法选
- **前提**：B0，输入法里再添加双拼（列表是拼音、英文、双拼），现在是拼音；q 的上滑设成 **选输入法**。
- **操作**：q 上滑不松手看菜单，直接松开；切回拼音再上滑，右挪一格松开；再上滑，往下滑回 q 上松开；再上滑，一直右挪到 **更多…** 松开；切成悬浮键盘再上滑、松开。
- **预期**：菜单弹在编辑菜单的位置：拼音（灰）、英文、双拼、更多…，手指对着英文，每挪一格轻振一下；直接松开换到英文；右挪一格松开换到双拼；滑回键上松开不换、不打出 q；在灰的那格上松开不换。挪到 **更多…** 松开弹出输入法选择框（下面列着别的应用的键盘）。悬浮时菜单在键盘朝屏幕中间那侧，格数按悬浮键盘的宽（393 dp 手机上是现在的、下一个和 **更多…** 三格），直接松开换到下一个。只启用一个输入法时菜单是它（灰）和 **更多…**，手指对着 **更多…**（JVM 上断言，设备上不跑）。菜单弹不出来时（没有画菜单的地方、放不下），松开弹出输入法选择框，和长按地球键一样（JVM 上断言，设备上不跑）。
- **JVM**：`InputMethodCommandsHostTest.aSwipeOfChooseInputMethodPicksFromItsMenu`、`withOneInputMethodItsMenuIsItAndMore`、`aMenuThatCannotOpenIsTheGlobesLongPress`（菜单建不出时改成长按地球键的输入法选择框）、`aPickWhilePinyinIsTypedIsTheGlobesTapToo`、`aPickBecomesTheDefault`（选中的成为默认、存下来，和地球键一样）；`PopupComponentTest.aMenuTheEngineCannotMakeIsToldAsNotShown`（引擎画不出菜单时报没弹出，上滑才会改成长按地球键）；格子、起始格、放不下时的取法、行的左右位置见 Rust `finger_menus_as_kotlin`。设备截图见报告。

### KB-115 [P1] 下滑弹出的菜单：往下走照样选，滑回键上不选
- **前提**：B0，输入法里再添加双拼。
- **操作**：先把 q 的下滑设成 **编辑菜单**，下滑后接着往下走，看菜单；再下滑，一下滑回 q 上。再把 q 的下滑设成 **选输入法**：q 下滑不松手，直接松开；切回拼音再下滑，手指接着往下走到键盘下面再松开；切回拼音再下滑，右挪一格松开；再下滑，一下滑回 q 上松开。
- **预期**：直接松开换到英文；接着往下走菜单一直在，松开照样换到英文；右挪一格换到双拼（和上滑一样按挪了多远算）；滑回 q 上菜单还在、没有一项亮着，松开收起，不换、不打出 q。编辑菜单也一样：往下走不收起，滑回键上不选。上滑弹出的菜单照旧（KB-114）。
- **JVM**：`InputMethodCommandsHostTest.aMenuOpenedByASwipeDownCancelsBackUpOnTheKeyNotGoingOnDown`、`PopupMenuUiTest.aFixedMenuOpenedDownCancelsBackUpOnTheKeyNotGoingOnDown`。设备截图见报告。

### KB-145 [P1] 长按地球键的选择输入法框：去系统输入法设置
- **前提**：B0，输入法里启用拼音和英文。
- **操作**：长按地球键；看框下面的按钮；点 **系统输入法设置**；按返回。
- **预期**：框的标题是「选择输入法」，下面左边是 **输入法**，右边是 **系统输入法设置**（深色、浅色系统下都和 **输入法** 同一个样子；读屏念「系统输入法设置」）。点它框收起，打开系统的输入法设置页（屏幕键盘 / 管理键盘那一页，各家手机叫法不同）；按返回回到原来的 App，键盘照常能弹。没有这个设置页的手机（有的 ROM、工作资料）上点它出提示「这台手机打不开系统输入法设置」，键盘照常（手工：模拟器都有这一页，这一半只在这样的手机上看）。
- **JVM**：`InputMethodCommandsHostTest.theGlobesPickerOpensTheSystemsKeyboardSettings`（按钮在、点了发出 `Settings.ACTION_INPUT_METHOD_SETTINGS`，带 NEW_TASK，框收起）。设备截图见报告。
- **鸿蒙**：框里横线下面是系统里打开了的别的键盘，点哪个换到哪个；只有一个输入法时长按也是这个框，不是「没有输入法可供切换」。`KeyboardActs/theGlobesHoldIsTheListNotThePrompt`；别的键盘和系统设置页在模拟器上看（装一个别的键盘并打开）。

### KB-116 [P1] 快捷键「选中至文首」「选中至文尾」：从光标选到整个框的开头、结尾
- **前提**：B0，**按键字符和快捷键** 里把 Q 的 **下滑** 设成命令 **选中至文首**，W 的 **下滑** 设成 **选中至文尾**；**按键 → 长按和滑动** 里关掉 **打字时不触发编辑类滑动**（开着时打着拼音的那一步什么也不做，见 KB-351）。
- **操作**：看命令列表。在测试台「多行」框（`multiline`）里写两行 `hello`、`world`，光标放在 `wo` 后面；Q 下滑。接着（选区还在）W 下滑。光标放到末尾，打拼音 `nihao`（不选候选），Q 下滑。再到测试页（WebView）的文字框打 `hello`，光标放在 `hel` 后面，Q 下滑，接着 W 下滑，按退格。再到测试台「终端」框（`terminal`）打 `ls`，Q 下滑。
- **预期**：命令列表里「光标到结尾」后面是「选中至文首」「选中至文尾」。Q 下滑选中从开头到 `wo` 后面（跨过换行，选到整个框的开头，不只是这一行）；接着 W 下滑，原来离结尾远的那一端（开头）不动，一直选到末尾：整段都选中。打着拼音时先上屏「你好」，再从开头选到「你好」后面。框里除了上屏的「你好」没有别的变化，没打出 q、w。网页框里 Q 下滑选中 `hel`，W 下滑后整段选中，退格后框是空的。终端框里键盘上方的提示条说「这个输入框不能选中文字」，框里还是 `ls`，焦点还在终端框（什么键也没发）。
- **JVM**：`KeyShortcutsHostTest.selectToStartAndToEndFromTheMiddleOfTheWholeField`、`selectToAnEdgeKeepsTheSelectionsFarEnd`（往两个方向选的选区）、`selectToAnEdgeCommitsWhatIsTypedFirst`、`aRawKeyFieldIsSentNothingAndToldSo`（终端这类 TYPE_NULL 的框什么键也不发，只提示）（真 `KotlinHost` + 真 `EditText`；`selectToAnEdgeAtItOrInAnEmptyFieldSelectsNothing`、`selectToEndReachesALongFieldsVeryEnd` 是已在边上、空框、3 万字的框），规则见 Rust `shortcut_commands_as_kotlin`；设备上留作冒烟（真应用的输入框认不认 Shift+Ctrl+Home / End，终端框的提示条）。

### KB-63 [P2] 自己设的文字快捷键
- **前提**：B0，**按键字符和快捷键** 里把 Q 的下滑设成文字「你好」。
- **操作**：Q 键下滑（滑出键外也一样）。
- **预期**：打出「你好」；Q 的左上角是缩小的「你好」，右上角的 1 照旧。
- **JVM**：`BaseKeyboardTest.aKeysOwnTextShortcutIsWhatItsSwipeRuns`。

### KB-64 [P1] 连着按退格删掉的一段，下滑整段放回
- **前提**：B0，上滑、下滑是默认。
- **操作**：框里写 `hello world`，光标在末尾按三下退格，退格下滑；再按住退格删掉 `world` 和前面的空格，下滑；再按两下退格，打一个 `x`（英文键盘，或拼音打 x 后点候选），再按一下退格，下滑两次；最后全选，退格上滑清除，按一下退格（框里没字了，什么也没删），下滑。
- **预期**：三下退格删掉 `rld`，下滑一次整段放回，光标回到末尾；按住连删后下滑，`world` 连同空格整段回来；打了字以后只放回打字之后删掉的那一下（`x` 回来），再下滑提示"没有可恢复的内容"；最后的下滑放回清除掉的整段，仍是全选。按键字符和快捷键里这个命令叫「恢复刚删除的」。
- **JVM**：`cargo test` 的 `backspaces_one_after_another_are_put_back_together_the_cursor_where_it_was`、`cargo test` 的 `a_backspace_held_past_the_start_puts_back_all_it_took`、`cargo test` 的 `something_typed_between_starts_another_run_and_none_is_put_back_once_typed`；设备上的冒烟见 `dev/design/051-fix-bksp-report.md`。

### KB-65 [P2] 滑出快捷键时键上方小框里的字
- **前提**：B0，**按键时弹出显示字符** 开着；**按键字符和快捷键** 里把 Q 的下滑设成文字「我的邮箱是 someone@example.com」，W 的下滑设成 **快速输入**，E 的下滑设成 **恢复刚删除的**。
- **操作**：A、W、E、Q 各下滑过阈值不松手，看键上方的小框；键盘高度换成紧凑、悬浮键盘、横屏各看一次；拼音键盘换成 14 键，给 QW 键的下滑设同样的文字，按 Shift 后下滑看小框；再按住 ZX 看小框（Shift 仍是刚按的一次大写，没打字）。
- **预期**：小框里是「全选」「快速输入」「恢复刚删除的」「我的邮箱是 s…」，字比键上的字母小一号，和底排「符」「123」差不多；框最宽约五个字，没有横跨半个键盘、也不盖住工具栏；紧凑、悬浮时字跟着键上的字缩小。14 键上小框里的字照设的写（「someone@…」不变成大写）；字母键自己的小框照键面的大小写（ZX 键上是 X）。
- **JVM**：`SwipePopupScreenshotTest.theBubbleSaysTheShortcutFitted`（三个键的框里的字）；`GroupedKeyboardTest.aSwipesShortcutShowsAsItIsNamedNotInTheLettersCase`（14/18 键上快捷键的字不随字母大小写变，字母键的小框照键面的大小写）；规则见 Rust `preview_as_kotlin`；样子见 `SwipePopupScreenshotTest` 的 `select_all_*`、`quick_input_*`、`restore_*`、`text_*`、`trad_simp_en` 金样。

### KB-66 [P1] 每个方向的图标各在自己选的位置，开着的方向不能选同一处，第一次打开和改过设置后一样
- **前提**：新装（B0），第一次打开键盘，**滑动方向**、**滑动图标位置** 都是默认（上、下开，左、右关；上滑右上、下滑左上、左滑左侧、右滑右侧）。
- **操作**：看 a、z、s 和退格的键角；打开 **按键**，看 **滑动方向** 和 **滑动图标位置** 两行；点开 **滑动图标位置**，选 **下滑**，依次点左下、右下、底部、不显示，每次回来看；选 **上滑**，点左上、左下、底部、不显示，每次回来看；在上滑的放大键上看下滑占着的那一处，点它；**按键字符和快捷键** 点 **翻转上下滑** 再看；都改回默认；给 s 设一个文字快捷键再清掉；给 q 设一个文字快捷键，在 **按键字符和快捷键** 页清掉 q 的长按，回测试页看 q，再恢复 q 的长按回来看，每次收起键盘再打开对比；收起键盘再打开。键盘高度选 **紧凑**，上滑选底部再看，下滑选右上再看；下滑改回左上、上滑改回右上，再把下滑选底部看；上滑再选左上看。**滑动方向** 勾上 **右**，给 i 设右滑文字「右」，**滑动图标位置** 选 **上滑** 点 **右侧**，再选 **右滑** 看；上滑改回右上，回测试页看 i；关掉 **右** 再看 **滑动图标位置** 页。**按键字符和快捷键** 页每选一个位置也看一遍。
- **预期**：**滑动方向** 行下面写「上滑、下滑」；**滑动图标位置** 页上面只列开着的方向，下面一个放大的键，位置是「右上 / 右下 / 左上 / 左下 / 顶部 / 底部 / 左侧 / 右侧 / 不显示」，选中的描主题色。默认：a、z 的快捷键图标在左上角，@、「，」在右上角；s 只有右上角的 *；退格上滑的清除在右上、下滑的恢复在左上，空格的编辑菜单图标在右上。下滑选左下：快捷键都在左下，退格的清除在右上、恢复在左下；选右下：快捷键在右下，退格清除右上、恢复右下；选底部：快捷键在键下边中间，退格的清除在右上、恢复在下边中间；选不显示：快捷键都不画，下滑照样执行。上滑选左上、左下：小字和退格的清除在那个角；选底部：在字母下面；选不显示：不画，上滑照样打出。一个方向的键上，别的开着的方向占着的位置是灰的，写着「下滑在这里」/「上滑在这里」，点了没反应；都能选不显示。点 **翻转上下滑** 后小字和快捷键都不动（两个图标位置跟着一起交换）。数字键盘和符号面板的字符格子不画键角标记；面板上的 ⌫、空格、，。照常画（PAN-25）。每次改完，和改成这个设置后重新打开键盘一模一样；改回默认后和第一次打开时一样。设了快捷键的 s 多一个标记。q 关掉、恢复长按时，键盘不收起看到的 q 键角和收起再打开后一样。上滑选底部：小字在字母下面，退格的清除在下边中间、恢复照下滑的位置。紧凑时「底部」画在角上，按右上、右下、左上、左下取第一个另一个方向没占着的：上滑底部、下滑左上 → 小字和退格的清除右上；下滑改右上 → 小字和清除右下；下滑底部、上滑右上 → 快捷键和退格的恢复右下，上滑左上 → 快捷键和恢复右上；标记小一号，都画出来。右滑开着时上滑放到 **右侧** 后，右滑的键上 **右侧** 灰着写「上滑在这里」；上滑改回右上后 i 的右边中间画「右」，i 的小字照旧在右上；关掉 **右** 后页上只有上滑、下滑，i 上不画「右」。设置页的键跟着一起变。
- **JVM**：`KeyMarksUatTest`（`eachWhereItsSettingSays`、`onePlaceStoredInBothTheSymbolYields`、`theFirstOpenIsAsAfterAnySettingChanges`、`eitherChangedTheKeyboardIsMadeAnew`（改两项都重建键盘）、`aLongPressTurnedOffPlacesTheMarksAsAKeyboardMadeWithIt`（键盘开着时关掉 q 的长按，标记和重开键盘后一样）、`turnedTheSymbolWhereTheNewOrientationPutsIt`、`theSwipesTurnedTheMarksStay`（翻转上下滑后小字和快捷键不动））；`KeyMarkPositionSettingsTest.theWaysInOneDialogStoredAtOk`（滑动方向一个对话框、点确定才存）、`KeyMarkPositionSettingsTest.aPlaceAnotherWayOnHasIsGreyedAndSaysWhich`（放大的键、别的开着的方向的位置灰掉并写是谁的、点了存）；`AppPrefsTest.theSymbolStoredInTheShortcutsPlaceStoredWhereItReads`（这种备份下次启动时存成纠正后的位置）；ime-core `KeyMarksTest`（两个设置 7×7 × 横屏 × 紧凑 × 有无小字和快捷键的全部组合；读出时同一位置的纠正）；Rust scene `side_marks`、`key_mark_yield`（左侧右侧的画法、撞位置不画、先缩再丢）；`KeyMarksScreenshotTest`（全键盘、九键、大千每个位置的截图，全键盘紧凑）；`KeyShortcutsPageScreenshotTest.theMarksWhereTheirSettingsSay`（设置页每个位置）；设备上新装后看一遍，开右滑、把上滑放右侧再看一遍（截图）。

### KB-89 [P2] 图标位置选「顶部」：键的上边中间
- **前提**：B0-设置，上滑、下滑、两个图标位置都是默认。
- **操作**：**按键 → 滑动图标位置** 的下滑选「顶部」，回测试页看 z 和退格；再把下滑选「底部」、上滑选「顶部」，看 z、q 和退格；键盘高度选矮，在数字框里看数字键盘的退格；横屏再看一次；都改回默认。
- **预期**：下滑「顶部」：z 的撤销图标在键的上边中间，「，」还在右上；退格的恢复在上边中间、清除在右上。上滑「顶部」、下滑「底部」：z 的「，」在上边中间、字母 z 位置不变（不像「底部」那样把字母往上挪），撤销在下边中间；q 的 1 在上边中间；退格的清除在上边中间、恢复在下边中间。键盘高度矮时数字键盘的退格清除在上、恢复在下，两个都画，退格图标仍在键的正中，不被挤到一边，三个不叠。横屏键太矮：顶部的改到右上、底部的改到右下：「，」在右上，撤销在右下；退格的清除在右上、恢复在右下。再把两项对调（上滑「底部」、下滑「顶部」），横屏看 z：撤销在右上、「，」在右下，按各自的边放（和退格的规则一样）。最后上滑改回右上、下滑仍是「顶部」，横屏看 z 和退格：撤销在左上（右上有「，」，顶部按右上、左上、右下、左下挑第一个空角），退格的清除在右上、恢复在左上。没有两个标记叠在一起。
- **JVM**：`KeyMarksUatTest.theTopIsTheTopEdgesMiddle`（六行：下滑顶部、上滑顶部、一顶一底、横屏、横屏对调、横屏单独顶部）；`KeyMarkPositionSettingsTest.aPlaceAnotherWayOnHasIsGreyedAndSaysWhich`（放大的键上有「顶部」）；Rust `backspaces_icon_stays_where_it_is_between_marks_on_opposite_sides`（各键盘、各形态、矮的数字键盘：标记在上下或对角两边时退格图标不挪，按图标画出来的线条量不叠；矮的数字键盘一顶一底两个都画）；`SceneIconsTest.eachIconsInkIsItsDrawablesPaths`（每个图标的线条范围和 App 的图标文件一致）；画法见 `a_symbol_at_the_top_is_the_top_edges_middle_the_label_where_it_was`、`a_text_at_the_top_is_kept_between_the_corners_on_its_edge`（顶部的文字不碰右上的小字）、Rust `the_top_is_the_top_edges_middle_for_either_way`（含矮键上一顶一底：字母键和功能键一样各按自己的边放）。

### KB-67 [P1] 什么设置下键上的字、小字、快捷键图标都不叠在一起
- **前提**：任意。
- **操作**：**滑动图标位置** 里上滑、下滑的每种能选的组合（9×9 去掉两项相同的，都选不显示可以，共 73 种），在全键盘、九键、14 键、18 键、双拼九键 / 14 / 18、英文九键、大千、注音九键、乱序17、五笔两行字根、五笔键名、笔画（空闲和打字两种键面）、数字键盘、符号页上看，键盘高度标准和紧凑、悬浮、单手、横屏都看。
- **预期**：每个键上字（或图标）、键角小字、快捷键图标两两不叠。同一类东西整个键盘一样大；碰上时：标记在自己的角里挪（不换到别的角），再字那一类整个键盘一起缩小（最多 6%），再标记那一类一起缩小（最小到 0.875）；还碰上就不画这个标记（先省默认的，后省自己设过的；各按功能键下滑的、快捷键、键角小字的次序；自己设的文字放不下先画成一个字加「…」，再不行画两条横线的图标；只有一个字、画得像键角小字的，先画回快捷键文字的大小，见 KB-72、T9-71），滑动照常能打出它。默认设置下角标符号一个不省（KeyMarksEverywhereUatTest 打印 left out (0)，它只数角标符号；只差不到半个像素的不算碰上）；图标按画出来的线条量，不按四周的方框。默认设置下悬浮的各键盘 ⌫ 的清除、恢复都画（Rust `backspace_command_marks.rs`）；功能键的标记照上面的次序会省：下滑图标在左下时悬浮的大千、注音九键省「恢复」，大千下滑图标在底部时省快捷键图标。
- **JVM**：`KeyMarksEverywhereUatTest.noKeyDrawsTwoThingsOverEachOtherUpright`、`noKeyDrawsTwoThingsOverEachOtherTurned`（上面每种键盘的每个键 × 73 种组合 × 标准 / 紧凑 / 悬浮 / 单手 / 紧凑单手 / 横屏 / 横屏紧凑，系统字号不影响，按画出来的墨迹量，两两不相交，省掉的标记打印出来）；`KeyMarksScreenshotTest.noRoomAnotherCornerOfTheKey`（紧凑单手全键盘右下、五笔左下，悬浮大千底部的图；测试名是旧规则（换到另一个角）留下的，现在图里标记只在自己的角里挪、放不下就不画，不换角）；Rust `key_mark_yield.rs`（让的次序）。

### KB-68 [P2] 中文键盘字母大小写三档
- **前提**：拼音（全键盘）、英文都已启用。
- **操作**：**按键 → 中文键盘字母大小写** 依次选总是大写、总是小写、跟随 Shift，每次回到测试页看全键盘拼音的字母、按一下 Shift 再看、按住 q 看气泡、打一个 q；切到英文看；拼音键盘换成 14 键、九键各看一遍；开 TalkBack 摸 q、QW、2。
- **预期**：不用重开键盘就变。总是大写：拼音字母大写，Shift 关着也是，气泡 Q，打出 q；总是小写：Shift 开着字母也是小写（Shift 键自己是亮的），气泡 q，打出 Q；跟随 Shift：和以前一样。14 键、九键的字母组按设置大小写（跟随 Shift 时大写）。英文怎么选都跟着 Shift。键角小字不变。TalkBack 读法三档一样。设置页 **按键字符和快捷键** 的键、主题预览跟着变。
- **JVM**：`LetterCaseScreenshotTest`（全键盘总是大写、总是小写 + Shift 开、跟随 Shift 开；14 键、九键总是小写；英文不受影响；读屏文字不变；气泡）；keyboard-scene `LetterCaseRuleTest`、`letter_case_setting_cases_the_letter_faces_only`、`a_screen_reader_hears_the_letter_as_following_shift_shows_it`（这三个在 `:lib:keyboard-scene:check` 里跑，`uat.py jvm` 不记录）。

### KB-69 [P1] 快捷键「滑选」：滑到后左右挪按字选，松手留着
- **前提**：B0，上滑、下滑是默认，**按键字符和快捷键** 里把 Q 的 **上滑** 设成命令 **滑选**；**按键 → 长按和滑动** 里关掉 **打字时不触发编辑类滑动**（开着时打着拼音的那一步什么也不做，见 KB-351）。
- **操作**：框里写 `hello world`，光标放在 `hello` 后面；Q 上滑过阈值不松手，往左挪约 3 个字的距离（约 30 dp），再往右挪到起点右边约 2 个字，松手。再清空框，打拼音 `nihao`（不选候选），Q 上滑不松手往左挪约 2 个字，松手。框里写 `a👨‍👩‍👧`，光标在末尾，Q 上滑不松手往左挪一个字，松手。看 Q 的键角和设置页的命令列表。
- **预期**：Q 上滑过阈值轻振一下，键上方小框是「滑选」；往左挪选中 `llo`，往右挪选区缩回、越过光标后选中 ` w`（空格和 w），松手后仍选中 ` w`，框里还是 `hello world`，没有打出 q。打着拼音时先上屏「你好」，再选中「你好」。一家人的表情一次整个选中。Q 的右上角（上滑图标位置）画着滑选的图标，不再有小字 1；命令列表里「编辑菜单」后面是「滑选」。
- **JVM**：`KeyShortcutsHostTest.swipeSelectSelectsFromTheCursorAsTheFingerMovesSideways`、`KeyShortcutsHostTest.swipeSelectCommitsWhatIsTypedFirst`、`KeyShortcutsHostTest.swipeSelectStepsOverAnEmojiWhole`（真 `KotlinHost` + 真 `EditText`）；规则（已有选中时接着选、上一次的起点、读不到框时按单位、上屏前挪的步数补上）见 Rust `swipe_selection_as_kotlin`；设备上 2026-11-10 在模拟器上手动看过一遍。

### KB-70 [P1] 空格左右滑动光标后，再上下挪换行
- **前提**：B0，点「多行」框（`multiline`），写三行 `aaa`、`bbb`、`ccc`（回车换行），光标在末尾。
- **操作**：手指按住空格向左滑一点，不抬手往上挪约一个键高，再往上一点，再往下挪一点后松开。另做一次：空格直接上滑。再到「短文本」单行框里横滑后上挪。
- **预期**：横滑时光标左移；往上挪光标到上一行、再上一行，往下回一行；不打出空格。直接上滑还是弹编辑菜单，光标不动。单行框里上下挪光标不动，横滑照旧。
- **JVM**：`KeyboardUatTest.spaceSlidesUpAndDownAfterSideways`、`spaceSlidesNoLine`（快速输入和单行框）、`spaceSlidesDiagonallyMovesBothWaysInOneSample`。

### KB-71 [P1] 空格竖滑到输入框最上、最下时不跳到别的框
- **前提**：同 KB-70，「多行」框下面还有「短消息」框。
- **操作**：
  1. 空格左滑一点，不抬手一直往上挪过第一行（五六行那么远）；再一直往下挪过最后一行后松开。
  2. 光标放回第三行末尾，空格左滑一点，一下快速往上划约两行远（约 60 dp）后马上松开。手动做两行常常是分开发出的，测不到快滑（两行要在 80 ms 内发出）：这一步以脚本那遍（一次采样挪 60 dp）为准，手动通过不算数。
- **预期**：
  1. 往上挪到第一行后光标到框的最前面，再挪也停在那里；往下挪到最后停在框的最后面；焦点一直在「多行」框，不会跳到「短消息」或上面的框。
  2. 光标停在第一行上（挪了两行就走两行），不少走一行停在第二行，也不直接跳到框的最前面；再往上挪一行才到框的最前面。
- **JVM**：app `SpaceLineEdgeTest.aRushedLineGoesToTheEdgeOnlyWhileNoneLanded`（框还没动时才去框首、框尾；已走了一行的，剩下的行照发，不少走、不跳过）。

### KB-72 [P1] 自己设的长文字放不下时画短，再不行画两条横线的图标；自己设的压过默认的
- **前提**：B0；**按键字符和快捷键** 里把 j 和 k 的下滑都设成文字「现在怎么样了」；手机宽 360 dp（模拟器 `wm density 480`）。
- **操作**：**滑动图标位置** 的下滑依次选默认左上、底部，每次回测试页看 j、k；键盘高度选紧凑并开单手、悬浮各看一次；再把 a 的下滑设成文字「你好」，**滑动图标位置** 的上滑选左下、下滑选底部，看 a。
- **预期**：j、k 上都有下滑的标记：放得下画「现在…」，放不下画「现…」，再放不下画一个两条横线的图标（上长下短，和别的快捷键图标一样大）；字和别的键的快捷键字一样大，别的键的标记不跟着缩小，字母不挪位置（整个键盘的字母可能小一点，最多 6%）；连这个图标都放不下才不画。只有一个字的文字（比如「好」）画得像键角小字，放不下时先画回快捷键文字的大小，再画图标（T9-71）。a 上自己设的「你好」碰上默认的 `@` 时，省的是 `@`。滑动都照常打出全文。
- **JVM**：Rust `swipe_texts_drawn.rs`（每种键盘、每种高度、每个位置，1–3 个字，另一方向关着和开着默认标记；k 放得下时不画短；一个键画短时别的键不变）；ime-core `SwipeSlotsTest.aMarkShorterIsItsFirstCharacterAndAnEllipsis`。

### KB-73 [P0] 所有键盘的 ， 长按相同
- **前提**：B0（新装或恢复默认），中文标点。
- **操作**：依次在全键盘、14 键、18 键、注音全键盘、注音九键（底行 ， 和 ㄖㄥㄩ 右边的键）上长按 ，。再切到英文标点各长按一次。
- **预期**：每个弹窗都是 `。？！：；“‘（）～`，焦点在 `。`；英文标点时都是 `. ? ! : ; " ' ( ) ~`。
- **JVM**：app `KeysEverywhereUatTest.commaIsOneKey`。

### KB-74 [P0] 改一次 ，，所有键盘都变
- **前提**：同 KB-73。
- **操作**：**设置 → 按键 → 按键字符和快捷键 → 功能键**，点 ，：删掉 `~`，添加 `…`；回到 KB-73 的各键盘长按 ，；再回功能键里点 ， 的 **恢复此键默认**，各键盘再长按一次。
- **预期**：改后每个键盘的 ， 都没有 `～`、最后一项是 `…`；恢复后都回到 KB-73 的列表。
- **JVM**：app `KeysEverywhereUatTest.commaEditedOnceEverywhere`。

### KB-75 [P0] ，。 的"长按首选"在所有键盘都画、都打
- **前提**：同 KB-73；**上滑** 开。
- **操作**：功能键里把 ， 的上滑设成 **长按首选**；在全键盘、注音九键 ㄖㄥㄩ 右边的键上看 ， 的键角，各上滑一次 ，；切英文标点再看、再滑。
- **预期**：中文标点时键角画 `。`，上滑打出 `。`；英文标点时画 `.`、打出 `.`。
- **操作（续）**：功能键里把 ， 的首选设成 `！`，九键里给 5 添加 `/` 再把它设成首选，全键盘里把 q 的首选设成 `Q`；分别长按 ，、九键 5、全键盘 q，不动，松手。
- **预期（续）**：弹窗一打开焦点就在首选上（`！`、`/`、`Q`，首选在行上面的符号层里或键没有行也一样）；不动松手打出首选。
- **JVM**：app `KeysEverywhereUatTest.commaFirstDrawnAndTyped`（英文标点下键角 `.`、上滑打 `.`；中文标点下的 `。` 由 `DisplayIsTypedUatTest` 管）、`.heldAndLetGoTypesTheFirst`、`.heldAndLetGoTypesTheFirstOnANarrowKeyboard`（九键 5、全键盘 q 的首选；， 的首选 `！` 手工看）。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `KeysHarness.whatAHeldOrSwipedMarkShowsIsWhatItTypes`（全键盘、注音九键的 ，：上滑设成首选，中英文标点下键角、打出的字；长按不动松手打出首选）。改首选（`！`、`/`、`Q`）那几步没有测试，手工看。

### KB-76 [P0] 九键 1：按中英文标点转换，英文与拼音相同，改了共享
- **前提**：B0，拼音的键盘选九键，英文的键盘也选九键；九键 1 的长按没改过；中文标点开。
- **操作**：
  1. 拼音九键，不打字时长按 1，看弹窗，选 `。`。
  2. 点 6 4 后上滑 1。
  3. 切到英文九键，长按 1，选 `.`。
  4. 回拼音九键，在 **按键字符和快捷键 → 九键** 页把 1 的符号改成只剩 `.` 和 `@`；切英文九键长按 1。
  5. 连按：把「连按选字母」设为"中"，拼音九键不打字时快速连按 1 五下；关掉中文标点再按五下；切英文九键再按五下。
- **预期**：
  1. 弹窗是 `1 ： ； ～ …… 、 “ @ - 。`，上屏 `。`（按中英文标点转换）。
  2. 第 1 个候选上屏，后面跟着 `1`。
  3. 弹窗是同一组的英文形式 `1 ~ ; ^ : \ " @ - .`，上屏 `.`。
  4. 英文九键的 1 也只剩 `1 . @`（行里的 `1` 还在）。
  5. （1 的列表恢复默认后）中文标点下键面 `：；～`，依次打出 `：` `；` `～` `：` `；`；中文标点关和英文下键面 `:;~^`，依次是 `:` `;` `~` `^` `:`（英文不再有 `'` `-`，它们在长按里）。
- **JVM**：app `KeysEverywhereUatTest.nineKeysOneThroughThePunctuationEverywhereAndSharedOnceEdited`、`.nineKeysOnesTapCyclesThePunctuationAsItMapsInBothLanguages`。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `KeysHarness.theNinesOneByTheMarksInBothLanguages`（第 1–3 步的弹窗，上滑的首选和 `1`）。改 1 的符号、连按那两步没有测试，手工看。

### KB-497 [P0] 九键 1 显示并打出自己长按弹出从左往右的前几个；没有标点列的地方还是 ，。？！
- **前提**：B0，拼音和英文的键盘都选九键；九键 1 的长按没改过；中文标点开。
- **操作**：
  1. 拼音九键不打字，看 1 键，点一下；点 6，看 1 键；切到英文九键看 1 键。
  2. 在 **按键 → 按键字符和快捷键 → 九键** 里点 1，全部删光再添加 `~ @ \ 1`，看弹出的样子（从左往右 `1 ～ @ 、`）和图里 1 键上的字，回测试页看 1 键（键角有上滑、左右滑的图标时也看得清），点一下；切英文九键再看、再点。
  3. 把弹出的样子排成从左往右 `, . ? ! 1`（按住拖），看 1 键，点一下。
  4. 恢复此键默认；点网址框，用英文九键看 1 键；回普通框。
  5. 在 **滑动列** 的「九键」里删掉 `?`，看 1 键；恢复默认再看。
- **预期**：
  1. 键上是 `：；～`，点出 `：`；打字时是 `分词`；英文是 `:;~^`。读屏念的是键上的字。
  2. 图里的 1 键跟着变；键上和弹出从左往右的顺序一样（`1` 不算），是 `～@、`，点出 `～`；英文是 `~@\`，点出 `~`。
  3. 键上是 `，。？！`，点出 `，`。
  4. 网址框里是 `,.?!`（左列是 `/ . .com :`），点出 `,`；回普通框是 `：；～`。
  5. 删掉后键上立刻是 `，。？！`，恢复后立刻回到 `：；～`。
- **JVM**：app `KeysEverywhereUatTest.nineKeysOneShowsAndTypesTheFirstOfTheUsersListAndTheOldFourWithNoColumnOfThem`；第 2、3 步在编辑器里做一遍是 `MenuStageTest.theNineKeysOneReadsAsItsListIsEdited`；规则本身在 board `keys_everywhere.rs`（`one_shows_its_popup_left_to_right_on_every_screen`：320–430 宽的手机、横屏、单手、悬浮、左右分开，键上都和弹出的一样）、scene `nine_one.rs`（装不下、命令、长文字、主题藏字、布局没有标点列）。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `KeysHarness.theNinesOneShowsAndTypesTheFirstOfItsLongPress`、`.theNinesOneKeepsTheFourInAnAddress`。
- **iOS**：KeysUatHarnessTests.testTheNineKeysOneShowsTheUsersList、MenuStageTests.testTheNineKeysOneReadsAsItsListIsEdited（编辑器里 1 键跟着变）。

### KB-498 [P0] 九键 1 打出标点后，其余的在候选栏里换
- **前提**：B0，拼音键盘选九键；九键 1 的长按没改过；中文标点开。
- **操作**：
  1. 点 1，看候选栏；点 `～`；再点 `；`。
  2. 再点 1，点 6。
  3. 分别在点 1 之后：退格；点一下前面的字移开光标；点 **×**；从剪贴板贴一条。
  4. 点 1，按空格。
  5. 把 1 的长按改成 `（） ~`，点 1，在候选栏点 `～`；打开 **连按选字母**，快速点 1 两下。
  6. 把 1 的长按只留 `~`，连按选字母开着，快速点 1 三下。
  7. 密码框里点 1（九键英文）。
- **预期**：
  1. 打出 `：`，候选栏是 `； ～ …… 、 “ @ - 。 ， ？ ！`；点了变成 `～`，再变成 `；`，框里一直只有一个标点，候选栏里是另外那些。
  2. 又打出一个 `：`，不换掉前面的；点 6 后栏上是拼音的候选。
  3. 每次候选栏都收起来，回到工具栏。
  4. 打出空格，不选栏上的标点。
  5. 两次都只剩 `～`，没有剩下的括号。
  6. 打出三个 `～`。
  7. 候选栏里没有标点。
- **JVM**：app `NineKeysTapUatTest.afterOnesMarkTheBarOffersTheRestAndAPickTakesItsPlace`、`whatEndsTheMarksOffered`、`onesMarkGoesInAsTypedABracketPaired`；规则在 board `mark_offers.rs`、`letter_board.rs`。
- **鸿蒙**：`KeysHarness/theNinesOneOffersTheRestOfItsList`、`KeysHarness/aPairOnOneIsReplacedWhole`。**iOS**：`KeysUatHarnessTests.testTheNineKeysOneOffersTheRestOfItsList`。

### KB-77 [P1] 九键 5：符号共享，英文与拼音的长按相同
- **前提**：拼音、英文、双拼（小鹤）的键盘都选九键。
- **操作**：**按键字符和快捷键 → 九键** 页给 5 添加 `%`；分别在拼音、英文、双拼九键上长按 5。
- **预期**：拼音和英文完全相同：`J K L 5 j k l` 加上含 `%` 的符号；双拼是这个方案九键 5 的字母加同一份符号。
- **JVM**：app `KeysEverywhereUatTest.nineKeysFiveSymbolsSharedLettersByInputMethod`。

### KB-78 [P1] 注音九键 ㄖㄥㄩ 右边的键就是 ，：长按、滑动、分词
- **前提**：注音九键；功能键里 ， 的上滑是 **长按首选**，下滑是空。
- **操作**：不打字时长按这个键；上滑它；打两个注音符号后下滑它；再打两个注音符号后上滑它。
- **预期**：长按与底行 ， 是同一列表；不打字时上滑打出 `。`；打字中下滑（空槽）等于点这个键，就是分词；打字中上滑先上屏首选再打出 `。`。打字中键面显示「分词」，键角画 `。`。
- **JVM**：app `KeysEverywhereUatTest.zhuyinNinesToneAndSlot`、`.zhuyinNinesToneOff`。

### KB-79 [P1] 14 键 QW 的长按首选改了，按下气泡和键角一起变
- **前提**：拼音的键盘选 14 键。
- **操作**：**按键字符和快捷键 → 14 键** 页把 QW 的 `!` 设为首选；回键盘按住 QW 不放，看气泡；松开；上滑 QW。再在全键盘里改 q 的长按，回 14 键看 QW。
- **预期**：键角和按下气泡的角都显示 `！`（中文标点）；上滑打出 `！`。改全键盘 q 不影响 QW。
- **JVM**：app `KeysEverywhereUatTest.fourteenKeysQwFirstDrawnAndTyped`。

### KB-80 [P2] 注音全键盘的键加了长按后能打能画
- **前提**：注音全键盘，键都没改过。
- **操作**：长按 ㄅ；在 **按键字符和快捷键 → 注音全键盘** 页给 ㄅ 添加 `1`，上滑设成 **长按首选**；回键盘长按 ㄅ、上滑 ㄅ。
- **预期**：改之前长按没有弹窗、键上没有角标；改之后长按弹出 `1`，键角画 `1`，上滑打出 `1`。
- **JVM**：Rust `a_zhuyin_key_has_no_long_press_till_the_user_gives_it_one`；设备上跑。

### KB-81 [P2] `"` 显示 “，上屏由引擎交替
- **前提**：中文拼音，中文标点；功能键里 ， 的上滑是 **长按首选**，并把 `"` 设为首选。
- **操作**：长按 ， 看 `"` 那一项；上滑 ， 两次。
- **预期**：弹窗和键角都显示 `“`；两次上滑依次打出 `“`、`”`（引擎交替），第二次与键角显示的不同，这是已知的。成对符号开着（默认）时第一次上滑打出 `“”`、光标在中间，第二次的 `”` 跨过已有的 `”`，框里仍是 `“”`。
- **JVM**：暂无，设备上跑。

### KB-82 [P2] 16 项的长按都在屏幕里，能选到最后一项；第 17 项加不上
- **前提**：B0；**设置 → 按键 → 按键字符和快捷键 → 功能键**，点 ，，在它自带的 10 项后面添加 `Ａ Ｂ Ｃ Ｄ Ｅ Ｆ`，列表到 16 项（上限），再添加一个 `Ｇ`，确定（对话框不关、提示出现、输入框已清空），再点确定。， 没有手指下那一行，每行最多 5 项，16 项是 4 行。
- **操作**：1. 竖屏最窄的机型（320 dp 宽）在 ⋯ 里开单手模式（靠右），长按 ，，不松手滑到最后一项再松手。2. **横屏**同样做一次（键盘矮，最容易放不下）。
- **预期**：添加 `Ｇ` 时输入框下提示「一个键最多 16 个字符，多出的没有加上」，列表仍是 16 项。16 项全部显示，没有一项伸出屏幕（上下左右都不出屏）；松手打出最后一项。
- **JVM**：app `PanelKeysUatTest.aLayerOf16OnTheNarrowestOneHanded`、`.aLayerOf16Landscape`；加不上第 17 项 engine-binding `RustListEditorTest.addStopsAtSixteen`。

### KB-83 [P0] 显示即所打：弹窗、角标、上滑气泡显示的就是打出的字符
- **前提**：B0；上滑、下滑都开；中文拼音，中文标点。
- **操作**：
  1. 在全键盘、14 键、18 键、九键、注音全键盘、注音九键、颜文字上长按 ，（九键再长按 1），表情上长按 。，看弹窗各项和焦点项；看 ，（表情上 。）的键角；上滑它，看气泡和打出的字。数字键盘、符号面板、展开候选、表情搜索没有 ，，只看 ⌫、空格等功能键的键角标记。
  2. 键盘开着，切到英文标点（点工具栏的标点状态或 Ctrl+.），不收键盘，再看 ， 的键角、再长按 ，。在拼音九键上也切一次：看左边一列，点左列的 ？，再切回中文标点看。
  3. 切到英文输入法，在全键盘和九键上重复 1。
- **预期**：
  1. 中文标点时弹窗、焦点项、键角、上滑气泡都是全角（`。？！：；“‘（）～`，九键 1 有 `…… ： ； ～ 。 、 “`），选哪项、滑出来的就是显示的那个字。
  2. 切换后不用收键盘，键角立刻变成 `.`，弹窗变成半角 `. ? ! : ; " ' ( ) ~`。
  3. 英文下全是半角，和打出的一致。
  - 例外：符号面板格子自己的长按（如 `$` 的 `¥ € £`）原样显示、原样上屏，不随标点变。设置里的编辑器显示存的形式（`.`），不按当前标点转换。
    `"` 显示 “，打出由引擎交替 “/”，第二次可能是 ”：允许的例外（KB-81）。
  - 另外：九键 1 键面中文标点时 `：；～`，切到英文标点后立刻变成 `:;~^`；点按打出的和键面一致（KB-76）。九键左列切英文标点时不用收键盘，立刻从 `，。？！…、：～@` 变成 `, . ? ! … 、 : ~ @`，点 ？ 打出 `?`；切回中文标点又变回全角。
- **JVM**：app `DisplayIsTypedUatTest.everyKeyShowsWhatItTypes`、`.toggledWithTheKeyboardUp`；九键左列 `NineSceneGesturesTest.pinyinsOneAndColumnTypeAsThePunctuationMapsThem`。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `KeysHarness.whatAHeldOrSwipedMarkShowsIsWhatItTypes`（全键盘、九键 1、注音九键：不收键盘切标点，焦点项、键角和打出的字一致）。14、18 键、注音全键盘、颜文字、表情、九键左列和英文下没有测试，手工看。

### KB-84 [P1] 18 键 L 的列表一份通用：只有 `:` 跟着双拼方案
- **前提**：B0-设置，**输入法 → 拼音** 和 **输入法 → 双拼**（微软）的 **键盘** 都选「18 键」；18 键的长按都没改过。
- **操作**：**按键 → 按键字符和快捷键 → 18 键**，点 L，删掉 `}`，把 `:` 左移一格，确定。回测试页：微软双拼下长按 L；切到拼音长按 L，选 `;`。再回编辑器点 L，删掉 `;`，确定；拼音下打 `l`（点 L）看候选。
- **预期**：编辑器里 L 的列表带 `:`（说明里写着它只在微软双拼的 18 键上出现）。微软双拼长按 L：弹出和编辑器里一样（没有 `}`，`:` 在挪过的位置）。拼音长按 L：同一份，只少 `:`，`;` 还在，选了打出 `;`。删掉 `;` 后点 L 照旧打这一组（出 l 开头的候选，双拼下出 ing 的）。
- **JVM**：Rust `the_eighteen_keys_l_shows_its_colon_only_on_a_scheme_that_types_the_semicolon`；弹出和点按设备上看。

### KB-85 [P1] 快捷键「滑选」：左右挪过以后上下挪，按屏幕上的行选到上一行、下一行
- **前提**：B0，**按键字符和快捷键** 里把 q 的 **上滑** 设成命令 **滑选**。输入测试台（`types` 页）的「多行」框（`multiline`）里打一段不带换行、在框里自动折成五行以上的长文字（脚本打 24 段 `abcdefghij`，每段回车上屏字母），用空格滑动把光标放到中间一行的中间。
- **操作**：q 上滑过阈值不松手，往左挪一个字（约 10 dp），再往上挪三行（每行约 28 dp），然后往下挪回五行（越过起点），再往左挪一个字，松手。再到测试台的「普通文本」单行框里写 `hello`，q 上滑不松手往左挪一个字，再往上挪一个键高，松手。
- **预期**：往左挪选中一个字；往上每挪一行，选区跟着手指的一端到屏幕上的上一行（折出来的行也算一行，不是跳到整段开头），差不多同一列，三行后选中跨四行的一段，起点一直不动；往下挪回时选区缩回、越过起点后往下选到起点下面两行；再往左挪从那一端接着缩一个字。松手后选区留着，框里内容不变，没有打出 q。单行框里只选中 `o`，上挪不做事。不认 Shift 加上下键的输入框里上下挪不做事：选区不竖着动，也不改成按换行符挪。
- **JVM**：`SwipeSelectLinesHostTest.swipeSelectMovesItsFreeEndALineUpAndDown`（真 `KotlinHost` + 真 `EditText`：按键次序 Shift↓、↑、↑、Shift↑，起点不动，之后横挪从输入框报的那一端接着）；同一个类里还有：`swipeSelectLineAtTheFieldsFirstOrLastLineGoesToItsEdge`（第一行上挪选到开头、最后一行下挪选到结尾）、`swipeSelectLinesAfterAStepStaySelectedAtTheLift`（越过起点的一行松手后仍选着；一次连发两行）、`swipeSelectLineIgnoredGivesTheStepsBackAfterTheWait`（不认 Shift 加上下键：300 ms 后横挪从原处接着）、`swipeSelectLineNeverReportedIsNoLongerWaitedForAfterTheTouch`（松手或换框后不再等那一行，之后输入框自己的选区不被改）、`swipeSelectStepAndLineDownInOneSampleGoOnFromTheLine`（同一次里横挪加下挪），上下挪从第一次横挪起算见 Rust `swipe_selection_as_kotlin`。折行的屏幕行和单行框设备上跑；不认 Shift 加上下键的输入框只在 JVM 上查（测试台的框都认）。

### KB-87 [P2] 长按首选太长时键角画前两个字加「…」，不伸出键外
- **前提**：B0-设置；**按键 → 按键字符和快捷键 → 全键盘**，点 q，添加 `13895801474` 并设为首选，确定。
- **操作**：看页面上的 q；回测试页看 q 的键角，上滑 q。
- **预期**：页面上和键盘上 q 的键角都画「13…」，在自己的键面里，不伸到旁边的键上；上滑 q 打出整串 `13895801474`。
- **JVM**：画出来比键面宽的角标不画由 Rust `mark_places.rs` 查（不在 `uat.py jvm` 的结果里）；设备上看键角、打出整串。

### KB-88 [P2] 光标前读不到的应用里退格上滑清除、下滑恢复
- **前提**：B0；装了输入测试台（uat/TESTBED.md），打开它的 `behavior`（模拟应用行为）页，点 `null_before` 框（应用不给光标前的字：`getTextBeforeCursor` 这些都返回 null）。
- **操作**：切到英文，在框里打 `hello world`（不打 `abc` 这类不是单词的字母：英文按空格时会把它改成词库里的写法 `ABC`），把光标点到 `hello` 后面（`o` 和空格之间）；退格上滑；再退格下滑。
- **预期**：上滑清掉光标后的 ` world`，框里剩 `hello`，提示"已清除"带撤销；下滑放回，框里是 `hello world`，光标仍在 `hello` 后（不跳到开头或末尾）。
- **JVM**：`KeyShortcutsHostTest.whereOneSideOfTheCursorIsNotGivenTheOtherIsClearedAndPutBackAtTheCursor`（真键盘、输入框的 `getTextBeforeCursor` 返回 null：上滑清掉光标后的、提示"已清除"，下滑放回、光标在原处；反过来，光标后读不到的应用：清掉光标前的、放回）、`KeyShortcutsHostTest.whereNothingBeforeTheCursorIsGivenAFieldWithNothingAfterItIsNotTakenForAnEmptyOne`（光标后也没字时不清除，复制不当成空框）、`KeyShortcutsHostTest.whereNothingBeforeTheCursorIsGivenWhatIsTypedIsPutBackUnlessSomethingWasCommittedSince`（清掉正在打的拼音能放回；之后上屏过字就不放回，提示"没有可恢复的内容"）；清掉哪些、放回哪里的规则见 Rust `edit_plan_as_kotlin`（也记在 KB-62）。这一条还没写进脚本，在模拟器上手工跑。

### KB-90 [P1] 九键点 123：数字键盘和九键是同一副格子，键都在原位
- **前提**：B0-九键。
- **操作**：记下九键上 1–9、⌫、回车、**符**、**123** 的位置；点 **123**；再点 **返回**。
- **预期**：数字键盘上 1–9、⌫（右上角）、回车、**符**（底排第一格，灰底、字同九键）都和九键上同一个位置、同样大小；九键左边那一列的位置，数字键盘上也是一列（运算符，上下滑），同样宽；**返回** 从刚才 **123** 的左边起，占 1 4 7 那一列（0.6.1，用户 2026-11-14，dev/design/061-layout-survey.md Q1-A、Q3-1；0.6.3 底排和数字对齐，用户 2026-11-23）；0 在 8 正下方、. 在 9 正下方，同宽。点 **返回** 回到九键，各键位置不变。
- **JVM**：`T9UatTest.going123FromTheNineKeysMovesNoKey`（九键的 1–9、⌫、回车、符 和数字键盘的同名键位置相同，返回从 123 的左边起、宽到和 1 的右边齐（盖住 123，占 1 4 7 那一列），键上写「符」和「返回」，返回后九键不变）；Rust `every_pad_sits_on_the_nine_keys_frame`（七种数字键盘 × 各种形态都和九键同格子，返回在 1、0 在 8 正下方，. 在 9 正下方（电话键盘那一格是空的）；不在 `uat.py jvm` 的结果里）；设备上比较两块键盘的键位，并查返回、0、. 和上面的 1、8、9 左右对齐。
- **iOS**：FlowsUatHarnessTests.testTheNumberPadsKeysWhereTheNineKeysAre。

### KB-91 [P1] 符号面板底排：返回、123、锁
- **前提**：B0。
- **操作**：点 **符**，看底排；点底排第二格的 **123**；在数字键盘上点 **符**；再点符号面板的 **返回**。
- **预期**：符号面板底排从左到右是 **返回**、**123**、锁、空格、⌫、回车：**返回** 在字母键盘 **符** 的那一格，**123** 是第二格，写「123」、灰底，和字母键盘上的 **123** 一样（0.6.1，Q4-a）。点 **123** 打开数字键盘；数字键盘上点 **符** 又是符号面板，点 **返回** 回到数字键盘（回到来的那块键盘）。
- **JVM**：`KeyboardUatTest.theSymbolPanelsRowIsBackThen123ThenTheLock`（底排次序、返回 和 123 的字、123 打开数字键盘）；Rust `the_symbol_panels_bottom_row_is_back_then_123_then_the_lock`（各种形态的次序，123 的字、键类和读屏同字母键盘；不在 `uat.py jvm` 的结果里）；设备上看底排、走一遍。
- **iOS**：FlowsUatHarnessTests.testTheSymbolsBottomRow。

### KB-92 [P1] 返回键都写「返回」
- **前提**：B0，测试页的「电话」框（`tel`）。
- **操作**：看弹出的数字键盘底排第二格；点它；点工具栏的表情，看面板底排第一格；点 `:-)` 进颜文字，再看底排第一格。
- **预期**：电话框的数字键盘、表情面板、颜文字面板上回到字母键盘的键都写「返回」，不再写 ABC（和符号面板一样，0.6.1，Q2）；读屏也念「返回」。点电话框数字键盘的 **返回** 回到字母键盘。
- **JVM**：`PanelUatTest.everyWayBackSaysBack`（数字框、电话框、123 进的数字键盘、表情、颜文字、符号面板的返回键都是 `picker_back`，没有 ABC）；Rust `every_way_back_says_返回`、`keys_are_read_as_they_were`（读屏念「返回」）；设备上看一遍。

### KB-93 [P1] 长按列表里「使用变量」的一项显示并打出今天的日期
- **前提**：B0-设置；**按键 → 按键字符和快捷键 → 全键盘**，点 q，勾输入框旁的 **使用变量**，点 **插入变量**，选 `${weekday_cn}`（框里是 `${weekday_cn}`，下面写「现在打出：」和今天星期几），点 **添加**，确定。
- **操作**：看页面上 q 键帽上的「变量」小标记；回测试页长按 q，看弹出；选那一项。
- **预期**：键帽下边写「变量」，读屏念「…，变量」；弹出里那一项是今天的值（如「六」），不是 `${weekday_cn}`；选了打出今天的值（061-text-variables §2.3）。值太长时弹出里先缩小字号，到最小还放不下就截断加「…」，读屏念整段；键角是前两个字加「…」。
- **JVM**：`TextVariablesUatTest.anItemOfVariablesShowsAndTypesToday`（`$month月$day日`：键角「前两个字…」，弹出今天的值，选了打出）、`TextVariablesUatTest.aLongValueIsCutInItsCellAndSaidWhole`（长的值截断加「…」、读屏念整段）、Rust `a_label_too_wide_is_shrunk_then_cut_and_said_whole`（不在 `uat.py jvm` 的结果里）；设备上走设置页和长按。

### KB-94 [P1] 上下滑的文字槽「使用变量」：滑出那一刻的时间
- **前提**：B0-设置；**按键 → 按键字符和快捷键 → 全键盘**，点 w，**下滑** 选 **文字**，填 `${fullhour}:${minute}`，勾它下面的 **使用变量**（下面写「现在打出：」和现在的时间），确定；**上下滑** 开着。
- **操作**：回测试页看 w 的键角；在 w 上向下滑。
- **预期**：键角和滑动气泡是现在的时间（如 `23:16`）；滑出打出 **滑的那一刻** 的时间。文字是 `$zodiac_cn年$lunar_month_cn$lunar_day_cn` 时打出今天的农历（如 `马年冬月初八`）。不勾 **使用变量** 时原样打出 `${fullhour}:${minute}`。
- **JVM**：`TextVariablesUatTest.aSwipesTextOfVariablesTypesTheTimeItIsSwiped`、ime-core `SwipeSlotVariablesTest`（存法 `vtext:`、勾不勾两样、键角和气泡是现在的值、填出空的槽当作点按）；设备上手工滑一次。
- **iOS**：BoardsUatHarnessTests.testATextWithTheTimeInIt。

### KB-95 [P2] 不勾「使用变量」原样打出；带变量的项不变大写、不转中文标点
- **前提**：B0；q 的长按列表里有不勾的 `$year` 和勾了 **使用变量** 的 `x$month.$day`；拼音、中文标点开着。
- **操作**：长按 q 选 `$year`；清空；按 Shift，长按 Q，看弹出，选 `x…` 那一项。
- **预期**：`$year` 原样打出；Shift 下 `$year` 变成 `$YEAR`，带变量的那项还是 `x11.14` 这样（小写 x，`.` 不转成 `。`），选了原样打出。
- **JVM**：`TextVariablesUatTest.withoutTheMarkAsWrittenWithItAsFilledIn`。

### KB-96 [P2] 键盘开着过了一分钟再选：打出的是新时间
- **前提**：KB-94 的 w，或长按列表里勾了 **使用变量** 的 `${minute}`。
- **操作**：打开键盘，等到下一分钟，不收起键盘长按选它（或滑 w）。
- **预期**：打出的是选的那一刻的分钟；键角到整分自己换成新的（KB-541）。
- **JVM**：app `TextVariablesUatTest.rowsCountedInANewMinuteLeaveTheCatchUpToDrawIt`（过了一分钟时先量键盘行高，键角照样按新的一分钟重画）；设备上等一分钟手工看。

### KB-97 [P2] 长按首选设到带变量的项：上滑打出填好的值
- **前提**：q 的长按列表里有勾了 **使用变量** 的 `$month月$day日`，设为首选；**上下滑** 开着。
- **操作**：在 q 上向上滑。
- **预期**：打出今天的日期（如 `11月14日`），不是 `$month月$day日`。
- **JVM**：`TextVariablesUatTest.anItemOfVariablesFirstIsTypedBySwipingUp`。

### KB-98 [P1] 「不转中文标点」的 `.`：中文标点下长按打出 `.`
- **前提**：B0-设置；**按键 → 按键字符和快捷键 → 功能键**，点 **，键**，选列表里的 `.`，点按钮排的 **不转中文标点**（读屏念「不转中文标点，已开」），确定。
- **操作**：回测试页（拼音、中文标点开着），长按，键，看弹出；选 `.`。
- **预期**：页面上 `.` 的键帽下边写「原样」；弹出里那一项画 `.`（别的项照旧画 `，` `？` 这些）；选了打出 `.`，不是 `。`（061-no-cn-punct）。
- **JVM**：`AsIsPunctuationTypedTest.aMarkedDotIsTypedAsItIsUnderChinesePunctuation`（真引擎、中文标点表：弹出画 `.`，打出 `.`）；设备上走设置页和长按。

### KB-99 [P1] 打着拼音时选「不转中文标点」的 `.`：先上屏候选再打 `.`
- **前提**：KB-98 的 `.`。
- **操作**：打 `ni`，长按，键选 `.`；清空；把 `.` 设为首选，打 `ni`，在，键上向上滑。
- **预期**：两次都是先上屏第一个候选，再打出 `.`（如 `你.`）。
- **JVM**：`AsIsPunctuationTypedTest.whilePinyinIsTypedTheCandidateGoesFirst`、`AsIsPunctuationTypedTest.aMarkedFirstIsTypedBySwipingUp`；设备上打一次长按的。

### KB-100 [P2] 没开的项照旧转中文标点；英文下开不开一样
- **前提**：KB-98 的 `.`；，键列表里的 `?` 没开。
- **操作**：拼音下长按，键选 `?`；切到英文，打 `hello`，长按，键选 `.`；把 `.` 的 **不转中文标点** 关掉再做一次。
- **预期**：拼音下 `?` 打出 `？`；英文下开不开都一样（刚打完一个词时也一样，比如句号后照旧自动加的空格），这个开关只在中文标点会转的时候起作用（061-no-cn-punct S4）。
- **JVM**：`AsIsPunctuationTypedTest.notMarkedItIsChinesePunctuationAsEver`、`AsIsPunctuationTypedTest.englishTypesTheSameMarkedOrNot`（英文、刚打完 `hello` 和没打字两种，开不开打出的完全一样）。

### KB-110 [P1] 「不转中文标点」的 `(`：成对，先上屏候选
- **前提**：B0-设置；**按键 → 按键字符和快捷键 → 功能键**，点 **，键**，在列表里加 `(` 并点按钮排的 **不转中文标点**，确定。
- **操作**：回测试页（拼音），打 n i，长按，键选 `(`；再点 ⌫。
- **预期**：框里是「你()」，光标在两个括号中间（先上屏首选，再成对打出半角括号，和打出的括号一样）；⌫ 把 `()` 一起删掉，剩「你」。
- **JVM**：`AsIsPunctuationTypedTest.aMarkedBracketGoesInPairedAfterTheCandidate`（真引擎：「你(|)」，⌫ 后「你|」）；设备上不跑。

### KB-111 [P2] 英文下长按选的括号成对，开不开「不转中文标点」都一样
- **前提**：KB-110 的 `(`。
- **操作**：切到英文，长按，键选 `(`；把 `(` 的 **不转中文标点** 关掉再做一次。
- **预期**：两次框里都是 `()`，光标在中间。
- **JVM**：`AsIsPunctuationTypedTest.englishPairsTheBracketMarkedOrNot`；设备上不跑。

### KB-117 [P1] 长按滑动列里的一项：弹出菜单，松手后点选，删除和移到最前能撤销
- **前提**：B0-九键。
- **操作**：
  1. 长按九键左列的 `?`，松开手指，看菜单；点 **移到最前**；在键盘上方的提示条上点 **撤销**；
  2. 再长按 `?` 点 **移到最前**；长按（已在第一个的）`?`，松开，点键盘上菜单外面的地方（3 6 9 那一列）；再长按 `?`，松开，点输入框（App 那边）；
  3. 长按 `～`，不松手往上挪约 27 dp、往右挪约 21 dp 再松开；然后点菜单里的 **删除「～」**，再点提示条的 **撤销**；
  4. 到网址框，长按左列的 `.com`，删掉它；回到普通框看九键左列；
  5. 长按左列任一项，选 **编辑这一列…**；在编辑框里点 **加命令…**，加「复制」，点 **确定**，回到普通框；
  6. 上下滑左列，滑到一半停住手指不动；
  7. 长按左列一项，松开，按返回；
  8. 再长按一项，松开，按 Home 回桌面（键盘跟着收起）；回到测试页点框；
  9. 长按左列的复制（第 5 步加的），点菜单里的 **删除「复制」**，等 4 秒不点。
- **预期**：
  1. 菜单在 `?` 旁边弹出（系统菜单的样子），三项都有图标和字：**移到最前**、**编辑这一列…**、**删除「？」**；`?` 显示按下的底色；松开后菜单还在，没打出字；点了 `?` 马上在第一个，提示条写「已移到最前」带 **撤销**，撤销后 `?` 回到原来的第三个；
  2. 已经在第一个时菜单里没有 **移到最前**；点键盘上菜单外面，菜单关掉，这一下只关菜单：没打出字、没出编码和候选，左列不变；点输入框，菜单关掉，这一下照样点到框上（键盘还在，框里没多字）；
  3. 松开时什么都没选，菜单还开着；删除后 `～` 马上没了，提示条写「已删除「～」」，撤销后 `～` 回到原来的位置；
  4. 网址框里删的是网址那一类，九键平常的左列不变；
  5. 打开 **按键 → 按键字符和快捷键** 的 **滑动列**，直接是「九键」的编辑框；确定后九键左列最后多了复制的图标；
  6. 只滚动，不弹菜单；
  7. 只关菜单，键盘还在（还是九键），没打出字，左列不变；
  8. 回桌面后屏幕上没有菜单；回来点框，键盘弹出，没有菜单；
  9. 菜单里写命令名：**删除「复制」**；删后提示条写「已删除「复制」」带 **撤销**，3 秒后提示条连同撤销一起没了，复制不回来。
  - 一类只剩一项时菜单里没有删除；拼音音节不能长按；菜单开着时这一列被别处改了或换了输入框，菜单关掉，点它的项也什么都不做；撤销前这一列又被改过就不撤；菜单开着时转屏，菜单关掉（这几点只在 JVM 上查）。
- **JVM**：`ScrollColumnMenuTest.aHeldItemsMenuStaysAfterTheLiftAndMovesToTheFrontUndone`、`.aFingerDriftingAfterTheMenuOpensPicksNothing`、`.removingSaysWhatAndIsUndoneWhereItWas`、`.anUndoAfterTheListChangedElsewhereLeavesIt`、`.aListChangedUnderAnOpenMenuClosesItAndItsPickDoesNothing`、`.theOnlyItemHasNoRemove`、`.anAddressFieldsListIsTheOneChanged`、`.editOpensTheListsCard`、`.aDragHeldStillShowsNoMenu`、`.syllablesAreNotHeld`、`.beforeTheFirstUnlockTheListsAreNotChanged`（重启后第一次解锁前，锁屏上长按一项，菜单三项都在但是灰的；设备上不跑这一点）、`.theMenuClosesWhen`（点键盘上菜单外面不打字、返回只关菜单不收键盘、换输入框、收起键盘、转屏，各一行）；设备上照跑。
- **iOS**：ColumnListsHarnessTests.testAHeldItemsMenu、testAnItemRemoved、testAnAddressColumnsMenu、testWhatHasNoMenu、testTheColumnStaysWhereItWas、testTwoFingersOnTheColumn（进程内，手指由测试给）。「编辑这一列…」只说在 App 的哪一页改；没有返回键；点 App 那边，键盘不知道，菜单等换输入框或收起键盘才关。

### KB-118 [P1] 滑动列里的「选中至文首」：点一下从光标选到框的开头
- **前提**：B0，**按键字符和快捷键 → 滑动列** 里给「数字键盘」那一类 **加命令…** 加上 **选中至文首**。
- **操作**：在测试台「多行」框（`multiline`）里写两行 `hello`、`world`，光标放在 `wo` 后面；点 **123**，在左列里点选中至文首的图标。再到测试台「终端」框（`terminal`）打 `ls`，点 **123**，点同一项。
- **预期**：多行框里选中从开头到 `wo` 后面（选区 0–8，跨过换行），框里的字不变，没打出别的；终端框里键盘上方的提示条说「这个输入框不能选中文字」，框里还是 `ls`，什么键也没发。
- **JVM**：`NumberColumnTest.aCommandInTheColumnRunsOnATap`（数字键盘的列）、`ScrollColumnMenuTest.aCommandInTheNineKeysColumnRunsOnATap`（拼音九键的左列），都是选区 0–5、没打出字；命令本身是 KB-116 的 `KeyShortcutsHostTest`；设备上跑（真的多行框、终端框的提示条）。

## 展开候选的 ⌫

### KB-132 [P1] 九键时展开候选的 ⌫ 在右上，点它照常删
- **前提**：B0-九键。
- **操作**：点 6 4（ni），点候选栏右边的 ⌄ 展开候选；看右边一列；点这一列最上面的键。再把 **输入法 → 拼音 → 键盘** 换成注音九键，打一个音展开候选看右边一列。
- **预期**：九键时右边一列从上到下是 ⌫、↑（上页）、↓（下页）、⏎，⌫ 和九键上的 ⌫ 一样在右上角；点最上面的键删一个字母（发的是退格）。注音九键（它的 ⌫ 也在最上一行）一样是 ⌫ 在最上。笔画键盘的 ⌫ 也在最上一行，同样是 ⌫ 在最上（KB-137）。
- **JVM**：`ExpandedBackspaceUatTest.overTheNineKeysTheColumnHasBackspaceOnTopAndItDeletes`；哪些键盘的 ⌫ 在最上一行是 `the_boards_of_backspace_on_top_are_the_nine_keys_the_strokes_and_the_numbers_in_every_form`（九键、注音九键、笔画、数字；乱序17 不是），一列的顺序是 `the_column_has_backspace_first_over_such_a_board_the_others_in_their_order_below`；设备上看 KB-136。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `BoardsHarness.sideFollowsTheKeyboardsBackspace`（九键、注音九键、笔画、数字键盘；一列键由 `KeyboardActs.sideEnv` 建，页面用的也是它）；真窗口里的样子和点它删字手工看。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 `NineColumnHarnessTests.testTheSideFollowsTheKeyboardsBackspace`（真的点 ⌄）。

### KB-133 [P1] 26 键、14 键、18 键、注音全键盘、乱序17：展开候选右边一列照旧
- **前提**：B0，在 **输入法** 里添加双拼。
- **操作**：**键盘** 依次选 26 键、14 键、18 键、注音全键盘，各打一个音展开候选看右边一列；再在 **输入法 → 双拼** 里把 **方案** 选成乱序17、换到双拼 打一个音展开看一次；最后换回九键再展开一次。
- **预期**：这五种键盘的 ⌫ 不在最上一行，右边一列照旧是 ↑、↓、⌫、⏎；换回九键后 ⌫ 又在最上面（每次展开都按当时的键盘排）。
- **JVM**：`ExpandedBackspaceUatTest.overTheOtherKeyboardsTheColumnIsAsBefore`，同一次打开里换键盘再展开是 `ExpandedBackspaceUatTest.eachOpeningFollowsTheKeyboardShownThen`（九键 → 英文 26 键 → 九键 → 拼音设成 26 键）、Rust `the_boards_of_backspace_on_top_are_the_nine_keys_the_strokes_and_the_numbers_in_every_form`（⌫ 在最上的只有九键、注音九键、笔画和数字，乱序17 不在里面）；设备上 26 键看 TB-51。
- **鸿蒙**：同 KB-132 的测试（九键 → 英文 26 键 → 九键 → 数字键盘在同一次打开里换）。
- **iOS**：同 KB-132 的测试。

### KB-134 [P1] 横屏、悬浮、单手、分体：展开候选的 ⌫ 一样跟着键盘
- **前提**：B0-九键。
- **操作**：分别在横屏、悬浮键盘、单手模式、分体键盘下，九键打 ni 展开候选看右边一列；再换成 26 键各看一次。
- **预期**：九键时都是 ⌫ 在最上，26 键时都是 ↑、↓、⌫、⏎。
- **JVM**：`ExpandedBackspaceUatTest.floatingAndOneHandedAlike`、`ExpandedBackspaceUatTest.turnedAlike`（851 dp 横屏、不分体）、`ExpandedBackspaceUatTest.splitAlike`（横屏分体）；设备上横屏看 KB-136。
- **鸿蒙**：`BoardsHarness.sideAlikeInEveryStyle`（单手的宽度、横屏、分体、悬浮的键盘各建一次）；页面里的样子手工看。
- **iOS**：`NineColumnHarnessTests.testTheSideOneHanded`；iPhone 没有悬浮，横屏、分体手工看。

### KB-135 [P2] 自己做的布局：看它的 ⌫ 在哪一行
- **前提**：B0；导入一个从九键改的布局，把 ⌫ 和 0 换了位置（⌫ 到第三行），设成拼音的键盘。
- **操作**：打一个音，展开候选，看右边一列。
- **预期**：这块键盘的 ⌫ 不在最上一行，右边一列照旧是 ↑、↓、⌫、⏎（反过来，自己做的 26 键把 ⌫ 放到第一行，展开候选的 ⌫ 也到最上）。
- **JVM**：`ExpandedBackspaceUatTest.anOwnLayoutIsFollowedWhereItsBackspaceIs`，反过来的是 `ExpandedBackspaceUatTest.anOwnTwentySixKeysWithBackspaceOnTopHasTheColumnsOnTop`（⌫ 和 q 换位）；布局文件里的条件 `backspace-top`（0.7.0 起认）见 `the_features_table_is_the_readers`，自己的键盘布局写了它只给警告、照样能存见 `backspace_top_on_a_board_of_its_own_is_told_not_checked_as_on`；设备上不跑。
- **鸿蒙**：`BoardsHarness.sideFollowsAnOwnLayout`（两个方向）。
- **iOS**：`NineColumnHarnessTests.testTheSideFollowsAnOwnLayout`（两个方向）。

### KB-136 [P1] 九键展开候选的右边一列（设备，竖屏和横屏）
- **前提**：B0-九键。
- **操作**：点 6 4，展开候选，截图；收起，清空，转成横屏（九键靠右，左边是数字侧区），再点九键的 MNO、GHI 展开候选，截图。
- **预期**：两张图上右边一列都是 ⌫ 在最上，下面依次 ↑、↓、⏎，⌫ 和收起前九键上的 ⌫ 在同一边、同一高度一带。
- **JVM**：KB-132、KB-134 的测试；设备上看真窗口里的样子。

### KB-137 [P1] 笔画键盘展开候选的 ⌫ 在右上
- **前提**：B0-笔画（见 10-tables.md 的笔画一节）。
- **操作**：点 丨 乛 一，点候选栏右边的 ⌄ 展开候选，截图。
- **预期**：右边一列从上到下是 ⌫、↑（上页）、↓（下页）、⏎，⌫ 和笔画键盘上的 ⌫ 在同一边（笔画键盘的 ⌫ 在最上一行，和九键一样）。展开前的笔画键盘上，乛 丶 和 一 丨 丿 一样在键的上下正中（不偏在键的上半截）。
- **JVM**：`the_boards_of_backspace_on_top_are_the_nine_keys_the_strokes_and_the_numbers_in_every_form`（笔画在 ⌫ 在最上的键盘里）；设备上看真窗口里的样子。

## 首选加底色

### KB-127 [P1] 打字时空格会上屏的那个候选垫着一块浅底色，深浅色、各内置主题上看得出，字照样看得清
- **前提**：B0（主题 Material 浅色），到 **外观 → 大小与样式** 打开 **首选加底色**（默认关），测完关回去。
- **操作**：点 n i h a o，看候选栏（截图）；点 ⌄ 展开候选，看表格，收起。到 **外观** 把主题换成 Material 深色、Pixel、动态取色、墨灰、液态玻璃、霓虹赛博、国风·天青（后三个是图片背景的主题包），各打一次 `nihao` 截图。
- **预期**：第一个候选（「你好」）后面垫着一块圆角的浅底色，上下各留一点边，别的候选没有；颜色是主题色（Material 是青绿、Pixel 是蓝、Monet 跟系统取色）调淡，字照样看得清；墨灰的主题色和黑底太近，改成白色调淡的一块，也看得出；字在这块底上照样看得清，不比没垫时差多少；液态玻璃、霓虹赛博、国风·天青的候选栏后面是图片，底色垫在图片上也看得出。展开候选时第一个候选还在上面的候选栏里带着底色，表格里的候选都没有底色。按下第一个候选时底色上再盖按下的颜色。
- **JVM**：keyboard-scene `BarLookTest.theFirstHasABlockWhereTheThemeSetsItNone`、`.theBlockIsTheTextsTintWhereTheAccentIsNotSeen`、`.theBuiltInThemesBlocksAreSeen`（7 个内置主题、浅深两版、Monet 的回退色）；app `BarThemeTest.theBuiltInPacksBlocksAreSeenAndTheirWordsRead`（12 个内置主题包、19 个版本，简蓝用自己的白色块；首选的字在底上和底色对比不低于 3:1，在栏上本来就不到的不比原来低，做不到的不垫：橙风浅色、清心浅色、机械键帽浅色、奶油这 4 个版本不垫）、`.theFirstCandidateHasTheBlock`（候选栏的像素、表格里不画）、`.aThemeOfNoneOfItIsTheBarOfBefore`；设备上看样子（截图）。

### KB-128 [P1] 没在打字时（上屏后的联想）不画底色；开着空格上屏联想词时画在空格会上屏的那个
- **前提**：B0，打开 **首选加底色**（同 KB-127），测完关回去。
- **操作**：点 n i h a o，点空格，看联想（截图）。到 **通用输入** 打开 **空格上屏联想词**，回到空框再打 `nihao` 点空格，等 1 秒看联想（截图）。
- **预期**：关着时联想词都没有底色（这时空格打空格）；开着时第一个联想词有底色（这时空格上屏它），联想刚出来的 0.3 秒里还没有（这一下空格还是空格）。快速输入这类临时模式里还没打字时也不画（空格打空格，JVM）。
- **JVM**：app `BarThemeTest.theBarDrawsAsFirstTheOneItIsToldLeads`（含等 0.3 秒才画）；设备上跑。
- **iOS**：BarUatHarnessTests.testThePredictionSpaceCommitsIsMarked。

### KB-129 [P2] 「首选加底色」默认关着，新装时不画；打开才画；主题自己给第一个候选设的底色照画
- **前提**：B0（新装，没动过这个开关）。
- **操作**：打 `nihao` 看候选栏；到 **外观 → 大小与样式** 看 **首选加底色**，打开它，回来打 `nihao`；再关掉它，回来打 `nihao`。
- **预期**：新装时第一个候选和别的一样没有底色；开关默认关着，说明是「打字时，按空格会上屏的那个候选垫一块浅底色」；打开后第一个候选有底色，关掉后又没有。主题给 `candidate:first` 设了 `fill` 时开关关着也照主题画，写 `fill="transparent"` 的不画（JVM）。网页主题制作的预览照默认不垫（JVM）。
- **JVM**：keyboard-scene `BarLookTest.aThemesOwnFirstFillIsKeptAndTransparentIsNone`、`snapshots.rs`（`bar-default` 没有底色）；app `BarThemeTest.theSwitchIsOffTillTurnedOn`；设备上看开关和新装、打开、关掉的样子。

### KB-130 [P2] 主题给候选设了圆角和内缩时，底色跟主题的形状
- **前提**：JVM。
- **操作**：主题的 `candidate` 写 `radius="50%" inset="6dp 2dp"`，`candidate:first` 不写 `fill`。
- **预期**：开着 **首选加底色** 时，第一个候选的底色是主题的胶囊形状、内缩 6dp 2dp，不是 App 自己的 8dp 圆角。画法和网页主题制作的候选栏预览（Rust 的 `bar_sample.rs`）由快照对齐（预览照默认不垫这块底）。
- **JVM**：keyboard-scene `BarLookTest.theBlockTakesTheCandidatesOwnShape`、Rust `the_sample_bar_draws_the_block`。

### KB-131 [P2] 实体键盘的浮动候选窗：高亮的就是空格会上屏的那个，不另画底色
- **前提**：B0，接上实体键盘（模拟器上用电脑键盘）。
- **操作**：按 n i h a o，看光标旁的小窗。
- **预期**：第一个候选高亮（就是空格上屏的那个），别的候选都没有底色，也没有另一块浅底。每个候选前面都有序号（第一个是 1），翻页箭头不被右下角的键盘图标盖住。快速输入这类临时模式里按 Tab 把高亮移到第二个时，第一个就和别的一样（JVM）。
- **JVM**：app `PagedCandidatesUiTest.theWindowsFirstIsItsCursors`、`HardwareKeyUatTest.aRowNearlyAsWideAsTheWindowKeepsItsNumberAndLeavesTheButton`；设备上跑。

## 点按滑出键边

### KB-140 [P1] 全键盘点按滑出键边：不到一个键远照样打出按下的字母
- **前提**：B0。
- **操作**：打 a；在 g 键正中按下，快快地往右滑到 h 上松手（离按下处 0.9 个键，抬手处出了 g 的右边）。清空，打 a；在 g 上往右滑过 1.2 个键（到 j 上）松手。清空，打 a；在回车键正中按下，往左滑一个键宽松手（出了回车的左边半个键）。
- **预期**：第一次拼音行和「打 ag」一样，不是 ah；第二次什么也不打，拼音行还是 `a`；回车那次不上屏、不换行，拼音行还是 `a`、框里是空的。上滑、下滑都关掉时，字母键这样滑出不到一个键远也照样打出按下的字母（ST-15 里滑出超过一个键远才是取消）。
- **JVM**：`BaseKeyboardTest.aLetterRolledOffItsKeyTypesItTillAKeyAway`（g 往右 0.9 个键打出 g，1.2 个键什么也不打，回车滑出半个键什么也不发；抬手处之前有没有移动事件都一样，和设备上的 `input motionevent` 一样只发抬手的也测）、`BaseKeyboardTest.aFunctionKeyLiftedJustPastItsEdgeStillTaps`（回车抬手在键边外 4 dp 以内照样算点）、`BaseKeyboardTest.aLetterLooksPressedTillAKeyAway`（上下滑开着关着，0.9 个键还显示按下，1.2 个键不再按下、气泡收起）、`FastTypingTest.fourteenKeysAFingerRolledOffWhileTheOtherIsDownIsMeasuredFromItsOwnDown`（14 键 UI 两指叠按，先按的滑出时按它自己的落点量）、`BaseKeyboardTest.withSwipingOffALetterRolledOffItsKeyStillTypesIt`（上下滑都关掉时也一样）、`NeighbourTouchTest.aTapRolledOffItsKeyGoesWithWhereItCameDown`（全键盘 g、14 键按在右边 0.3 处滑出键，落点还是按下的 0.3，14 键照样按半边纠错）；设备上跑（真的触屏事件，`input motionevent`）。
- **iOS**：FlowsUatHarnessTests.testATapThatSlidesOffItsKey。

## 快捷键显示成文字

### KB-119 [P1] 快捷键勾「显示成文字」：键上画命令的短名，不画图标
- **前提**：B0；**按键 → 按键字符和快捷键** 里点 c，**下滑** 卡片（命令：复制）勾上 **显示成文字**，确定；同样给 v（粘贴）、z（撤销）、x（剪切）、a（全选）的下滑勾上；**九键** 卡片里 2（复制）、8（粘贴）的下滑也勾上。
- **操作**：回测试页看全键盘；换成九键看 2、8、9；**外观 → 大小与样式** 的 **键盘高度** 选「紧凑」再看全键盘。
- **预期**：c、v、z、x、a 的左上角（**滑动图标位置** 里下滑的默认）画「复制」「粘贴」「撤销」「剪切」「全选」，颜色、字体和别的快捷键一样，不再画图标；九键 2、8 画「复制」「粘贴」；没勾的键（全键盘的 y、九键的 9）照旧画图标。字清楚，不和字母、右上的小字叠在一起；紧凑时字小一号，放不下的画回图标。下滑照样复制、粘贴。
- **JVM**：`CommandTextMarksUatTest.aCommandSetAsTextDrawsItsNameTheOthersTheirIcons`（c 画「复制」没有图标、q 设了粘贴画「粘贴」、没设的 v 照旧画图标）；Rust `a_commands_name_is_drawn_where_its_icon_was`；设备上 `uat.py run KB-119` 截全键盘、九键、紧凑三张图看字清不清楚、叠没叠。

### KB-120 [P2] 短名放不下：画回这个命令的图标
- **前提**：B0；q 的下滑设成 **选输入法**、勾 **显示成文字**；**键盘高度** 紧凑，**滑动图标位置** 的下滑选底部，键盘样式单手。
- **操作**：回测试页看 q；再到 **按键字符和快捷键** 点 q 看下滑卡片最下面。
- **预期**：画不下「输入法」时画选输入法的图标（不是「短文字」的两条线），不挪到别的角；卡片下面写「画不下，键上显示为图标」。短名要压到不足原宽 65% 时也画图标：悬浮键盘上的「输入法」、界面英文时单手键盘上的「Paste」（标准键盘上这两个照样画字）。
- **JVM**：Rust `a_name_with_no_room_is_the_commands_icon`（放不下的名字画成命令自己的图标，fate 是 Sign）、`a_name_squeezed_past_reading_is_the_commands_icon`；app `CommandTextMarksUatTest.aNameSqueezedPastReadingIsTheCommandsIcon`、`CommandTextMarksUatTest.aChineseNameSqueezedPastReadingIsTheIconToo`（Roboto 量）；设备上不跑。

### KB-121 [P1] 所有命令都显示成文字：哪个键盘、哪种位置都不叠
- **前提**：B0；所有键（字母键的快捷键、退格的清除和恢复、空格的编辑菜单）的命令槽都勾 **显示成文字**，q、w 的下滑再设成 **选输入法**、**选中至文首** 并勾上。
- **操作**：两个图标位置走遍所有能选的组合，每种键盘（全键盘、九键、14/18 键、双拼九键、乱序17、英文九键、大千、注音九键、五笔、数字键盘、符号页）在标准、紧凑、悬浮、单手、紧凑单手、横屏、横屏紧凑下看。
- **预期**：没有一个键上两样东西叠在一起（字母、小字、短名、图标）；放不下时键角小字让给短名（你设的先画，和设成文字的槽一样），能放下时不让；竖屏让出的不超过当时量的处数，横屏一处不让。
- **JVM**：`KeyMarksEverywhereUatTest.commandsDrawnAsTextOverNothingUpright`、`KeyMarksEverywhereUatTest.commandsDrawnAsTextOverNothingTurned`（和 KB-67 同一套量法）；设备上不跑。

### KB-122 [P2] 功能键也能显示成文字
- **前提**：B0；**按键字符和快捷键 → 功能键** 点退格，**上滑**（清除）勾 **显示成文字**。
- **操作**：回测试页看退格键。
- **预期**：退格右上画「清除」，左上照旧是恢复的图标（没勾）；上滑照样清除。
- **JVM**：`CommandTextMarksUatTest.aFunctionKeysCommandAsTextToo`；设备上不跑。

### KB-123 [P2] 九键的命令也能显示成文字
- **前提**：B0-九键；**按键字符和快捷键 → 九键** 点 2，**下滑**（复制）勾 **显示成文字**。
- **操作**：回测试页看 2。
- **预期**：2 上画「复制」，没有复制的图标。
- **JVM**：`CommandTextMarksUatTest.theNineKeysDrawTheNameToo`；设备上的样子见 KB-119。

### KB-141 [P1] 别名（显示为）像自带短名一样画：命令的、文字的
- **前提**：B0；**按键字符和快捷键** 里 c 的 **下滑**（复制）勾 **显示成文字**，**显示为** 写「copy」；x 的下滑（剪切）勾上、写「剪下来」；v 的下滑（粘贴）勾上、写「打开剪贴板」；m 的下滑选 **文字**，写「电子邮件」，**显示为** 写「邮箱」；z 的下滑（撤销）勾上、不写。
- **操作**：回测试页看 c、x、v、m、z；按住 c 往下滑过阈值别松手看气泡，松手；按住 m 往下滑看气泡，松手；开着读屏时摸 c、m。
- **预期**：c 左上画整个「copy」，x 画整个「剪下来」（地方不够时压窄一点，不截），v 画「打开…」（太长：前两个字加「…」），m 画「邮箱」（不是「电子…」），z 画自带的「撤销」；都没有图标；颜色、字体和快捷键一样，不和字母、右上的小字叠。滑 c 时气泡写「复制」，下滑照样复制；滑 m 时气泡是整段文字，打出「电子邮件」；读屏念「复制」和整段文字，不念别名。功能键、九键上的别名也照这样画。
- **JVM**：`CommandTextMarksUatTest.aUsersOwnLabelIsDrawnOnEveryBoard`（全键盘 c、x、v、m，退格的清除，九键 2）；Rust `a_users_alias_is_drawn_as_a_name_then_cut_then_its_sign`（三个字画全，太长的截成两个字加「…」，窄键盘上画命令自己的图标或文字的两条横线）；设备上 `uat.py run KB-141` 截键盘和两个气泡看。

## 乱序17 的键

### KB-142 [P1] 乱序17 的键有自己的长按、滑动和角标
- **前提**：B0-双拼，**方案** 选"乱序17"。
- **操作**：**按键 → 按键字符和快捷键** 的全键盘页把 H 的长按改成 `H ! h`、上滑改成文字 okay；回测试页看乱序17 的 HP 键，长按它；再在乱序17 页把 HP 的长按改成 `P ? p`，换到全键盘（方案换回小鹤）看 H；回到乱序17 页看 D 的列表，删掉 U，保存，回测试页长按 D；再在 D 上点 **恢复此键默认**。
- **预期**：改全键盘的 H 不影响 HP 键（角标、长按、上滑照旧），改 HP 也不影响全键盘的 H；乱序17 页里 D 的列表是 `+ D ð U`，带框的是 `+`；删了 U 存下后长按 D 没有 U（这块键盘就没有拆字入口），恢复默认后 U 回来。全键盘的 D 一直是 `+ D ð`。JVM 上还有：主题包里自带的旧 `luan17.xml`（键名写的是 `full/*`）读入时当成 `luan17/*`，照样替换内置的；用户自己的布局不能用 `luan17` 这个名字。
- **JVM**：Rust `an_old_packs_luan17_is_read_with_its_keys_own_names`、`built_in_layout_lint.rs`；app `PopupOverridesLayoutTabTest.luan17HasATabOfItsOwnKeysWhileShuangpinIsOnWithIt`（乱序17 页只在双拼开着、方案是乱序17 时有，D 的列表带 U）；设备上手工跑（还没写成脚本：乱序17 页改键、删 U、恢复默认）。
- **iOS**：KeysUatHarnessTests.testLuan17sKeysHaveTheirOwnSettings（全键盘 H 的上滑不到 HP 键，D 的列表带 U）。

### KB-143 [P1] 升级时把全键盘改过的设置复制到乱序17 一次
- **前提**：0.6.3（或 0.7.0 测试包）里在全键盘上改过 H 的长按和上滑、把 D 的长按改成 `+ D`；覆盖装这一版（或恢复那时的备份）。
- **操作**：打开键盘，**方案** 选乱序17，看 HP、D；在全键盘上再改一次 H 的长按，重启输入法，看 HP。
- **预期**：HP 的长按、上滑是全键盘改过的样子；D 的长按是 `+ D`，没有 U（照原样复制，不补）；之后在全键盘上再改 H，HP 不跟着变（只复制一次）。乱序17 上已经改过的键不被覆盖。新装的也写上「已复制」的标记，以后全键盘的改动不会被当成旧设置复制过去。降回 0.6.x 时全键盘的设置一个不丢；在 0.6.x 存过一次再升上来，乱序17 上还没改过的键会再复制一次，改过的不动。
- **JVM**：engine-binding `RenamedKeysTest.theOneTimeCopiesKeepTheUsersOwnAndAreMadeOnce`（复制一次、不盖掉你设过的）、`.aMarkLostTo060sSaveCopiesOnlyTheKeysStillUnset`（0.6.x 保存过后再复制只补没设的）、`.aNewInstallIsMarkedSoTheFullKeyboardsLaterSettingsAreNotCopied`、`.theMarkOutlivesEveryChangeAndARenamedPack`；app `KeyListsUpgradeTest.aNewInstallHasTheEmptyLists`、`.aBackupImportedIsMigratedAtTheStartAfterOr0_6sKept`、`.directBootReadsTheOldOnesMigratedInMemory`；设备上不跑（发版时从 0.6.3 覆盖装手工看一次）。

## 鸿蒙的按键手势

### KB-146 [P1] 鸿蒙：空格左右滑移光标，上滑出编辑菜单
- **前提**：B0，鸿蒙。
- **操作**：打「你好」「我们」，空格向左滑约一个半键宽，打「中」；空格向右滑到底；空格上滑后向左移到 **全选** 松手，再打「好」。
- **预期**：「中」插在滑到的地方，滑动不打空格；菜单从左到右是全选、剪切、复制、粘贴，手指起在粘贴上；全选后打的字换掉整段。
- **鸿蒙**：`harmony/tools/harness.sh` 的 SwipesHarness.spaceSlideMovesTheCursorAndSelects。

### KB-147 [P1] 鸿蒙：⌫ 点、按住、左滑
- **前提**：B0，鸿蒙。
- **操作**：打「你好」「我们」，点一下 ⌫；⌫ 向左滑约一个键宽；再打 nihao，⌫ 向左滑；打「你好」「我们」，按住 ⌫ 约 1 秒。
- **预期**：点一下删一个字；左滑选中一段，松手删掉；正在打字时左滑丢掉没打完的拼音，框里的字不动；按住连着删，删空为止。
- **鸿蒙**：`harmony/tools/harness.sh` 的 SwipesHarness.backspaceTapSlideAndHold。

### KB-346 [P1] 鸿蒙：网页不认输入法的选区时，⌫ 左滑不删，说滑不了
- **前提**：B0，鸿蒙，UAT 包（`--ps uat web` 打开一个只有普通网页输入框的页；ArkWeb 不理会输入法做的选区）。
- **操作**：在网页框里打「你好」「我们」；⌫ 向左滑约一个键宽，松手；再点一下 ⌫。
- **预期**：松手后框里还是「你好我们」，一个字也没删，键盘上方提示「这个页面不能滑动选字」；再点 ⌫ 只删「们」。App 自己的输入框里照 KB-147 选中删掉。

### KB-347 [P1] iOS：Safari 地址栏当网址框
- **前提**：B0，iOS 模拟器。
- **操作**：打开 Safari，点地址栏，看候选栏；在英文键盘上滑行 h-e-l-l-o；清掉后打 github，看候选栏；再回到 App 的「普通文本」框滑行 h-e-l-l-o。
- **预期**：地址栏的栏上给 `https://`、`www.`；打完主机名后给 `.com` 等后缀；有网址用的标点那一列；滑行不出整词，也没有单词提示；首字母不大写。回到普通文本框后滑行照常出词。
- **iOS**：XCUITest testSafarisAddressBar（模拟器的 Safari，先开一个网址：点地址栏后网址是选中的，栏上不给，清掉后给；再新开标签页，点空的地址栏，栏上有 `https://`、`www.`，换到英文打 github 后有 `.com`，首字母不大写）；滑行、标点列和回到普通文本框手工照做；地址栏（`.webSearch`）算网址框由单测 FieldTests `testAFieldIsAsItSays` 断言。

### KB-472 [P1] iOS：要数字和标点的框先出数字键盘，能换到字母打中文
- **前提**：B0，iOS；网页里的数字框（`<input type=number>`，键盘类型是 `numbersAndPunctuation`）。
- **操作**：键盘收着时点这个框，点 5；点 **返回**，打 n i 空格；再点一个普通文本框。
- **预期**：先出数字键盘，5 打进框里；返回后是拼音键盘，候选里有「你」，空格上屏；普通文本框出字母键盘。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testNumbersAndPunctuation；网页里的框：testWebNumberField；哪些框先出数字键盘：FieldTests。

### KB-148 [P1] 鸿蒙：字母键上滑、下滑、长按，一串快按不丢键
- **前提**：B0，鸿蒙。
- **操作**：打 nihao 不按空格，a 下滑，删空；e 上滑；打「你好」，上屏后马上 a 下滑，再打「我们」；按住 q 约 0.6 秒松手；一次注入里连着点 nihaonihao；两根手指同时按 n 和 a，三次。
- **预期**：打字时 a 下滑什么也不做，拼音行还是 nihao（**打字时不触发编辑类滑动** 默认开，见 KB-350）；e 上滑打出 3；上屏后马上 a 下滑全选，「我们」换掉整段；q 长按打出 1；快按的十个键都在拼音行里；两指按的六个字母也都在。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeySwipesHarness.letterSwipesHoldAndQuickTaps。

### KB-149 [P1] 鸿蒙：滑行输入默认关，打开后划出词
- **前提**：B0，鸿蒙。
- **操作**：从 w 划到 o；设置里打开 **滑行输入**，回到框里再从 w 划到 o，看候选，空格上屏；点 n、i 两键。
- **预期**：关着时什么都不打；打开后划的时候有一条线，松手线消失，候选有「我」；点按照常打字。

### KB-150 [P1] 鸿蒙：⌫ 上滑清除，下滑恢复
- **前提**：B0，鸿蒙。
- **操作**：打「你好」「我们」，⌫ 上滑，⌫ 下滑；点两下 ⌫，⌫ 下滑；打 zhong，⌫ 上滑，⌫ 下滑。
- **预期**：上滑清掉光标前的字，提示 **已清除** 带 **撤销**，下滑放回来；点掉的两个字下滑也放回来；正在打字时上滑只丢掉拼音，下滑拼音回来，框里的字不动。
- **鸿蒙**：`harmony/tools/harness.sh` 的 SwipesHarness.backspaceUpClearsDownRestores。

### KB-151 [P1] 鸿蒙：打拼音时滑空格移拼音里的光标
- **前提**：B0，鸿蒙。
- **操作**：打 niao，空格左滑不到一个键宽；再左滑到头，右滑到底。
- **预期**：拼音行里出现光标，字母不变；滑到头不跑进框里，滑到底光标回到末尾。
- **鸿蒙**：`harmony/tools/harness.sh` 的 SwipesHarness.spaceSlideMovesInThePreedit。

### KB-160 [P1] 鸿蒙：备份带来的自定义滑动：滑选、手指选输入法、文字
- **前提**：B0，鸿蒙；`key_swipes` 把 g 下滑设成滑选、s 下滑设成选输入法、d 上滑设成「好的」、h 上滑设成剪贴板；设置 → **按键** 里关掉 **打字时不触发编辑类滑动**（开着时打着拼音划的那几下什么也不做，见 KB-350）。
- **操作**：打「你好我们」，g 下滑约一个键高再往左滑，松手，点 ⌫（开始往左拉以后别再往下带：往左拉起来之后每往下约 28dp，选区的活动端就挪一行，只有一行字时它跳到末尾，选区就没了；往下滑出滑选的那一段不算）；d 上滑；s 下滑后直接松手，打 ok；h 上滑。
- **预期**：滑的时候选区跟着手指变长，⌫ 删掉选中的四个字；d 打出「好的」；s 下滑出一排输入法，松手换到英文，打出 ok；h 打开剪贴板。

### KB-161 [P1] 鸿蒙：笔画筛选
- **前提**：B0，鸿蒙；**在键上划** 选 **笔画/声调筛选**。
- **操作**：打 shi，在键上往右划两个键宽；点 ⌫；从 f 往右划约 0.3 个行距（短于 **筛选灵敏度** 默认「中」的 0.48 个键高；按键宽量不准：展开的折叠屏键宽、键矮，0.4 个键宽就过了）。
- **预期**：划的时候有一条线；候选只剩横起笔的（有「十」，没有「是」）；⌫ 后「是」回来；短划是点 f。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeySwipesHarness.strokeFilterOnTheLetters。

### KB-162 [P1] 鸿蒙：按着 ⌫ 时键盘收起，不再接着删
- **前提**：B0，鸿蒙；框里有 300 个字。
- **操作**：按住 ⌫ 约 1 秒，不松手，用返回收起键盘；过 1.5 秒看框里的字，再松手。
- **预期**：收起后框里的字不再减少。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeySwipesHarness.hiddenWhileBackspaceHeldStopsDeleting。

### KB-163 [P1] 鸿蒙：滑选往上选一行
- **前提**：B0，鸿蒙；`key_swipes` 把 g 上滑设成滑选；设置 → **按键** 里关掉 **打字时不触发编辑类滑动**（开着时打着拼音划的那几下什么也不做，见 KB-350）。
- **操作**：打「你好」，回车，打「我们」；g 往上滑三个键宽、同时往左一个键宽，松手，点 ⌫。
- **预期**：选区从光标往上伸到第一行，⌫ 删掉选中的，换行也删掉。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeySwipesHarness.swipeSelectUpALine。

### KB-169 [P1] 鸿蒙：14 键、18 键、注音九键打拼音
- **前提**：B0，鸿蒙。
- **操作**：设置里 **拼音键盘** 依次选 14 键、18 键、注音九键，每次回到框里按「你好」的键，点候选「你好」。
- **预期**：键盘换成选的那种；前五个候选里有「你好」，点了上屏。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness.pinyinOnFourteenEighteenAndZhuyinNine。

### KB-170 [P1] 鸿蒙：九键英文猜词
- **前提**：B0-英文，鸿蒙。
- **操作**：设置里 **英文键盘** 选九键，按 4663，看候选；再按 7、空格；一次注入里连着点 4663 空格。清空，按 4663，记下第二个候选，点 **123**，点 2。
- **预期**：候选有 good 和 home；按 7 后首选是 46637 拼得出的词，空格上屏的就是它；快按打出 good 或 home。数字键盘上点 2 是选第二个候选：框里是它，没有数字 2，也没有还在打的字。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness.englishNinePredicts、aDigitOfThePadPicksOnTheEnglishNine（数字键盘选词）。

### KB-171 [P1] 鸿蒙：括号成对输入
- **前提**：B0，鸿蒙。
- **操作**：k 上滑打（；打「你好」；l 上滑打）；打「我们」；k 上滑再按 ⌫；k 上滑后不等马上按 ⌫；k 上滑后不等马上打 nihao 空格。
- **预期**：打（时补上），光标在中间；打）跳过已有的；空的一对按一次 ⌫ 一起删掉，前面的字都在；马上打的字也进括号里。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeySwipesHarness.bracketsInPairs。

### KB-172 [P1] 鸿蒙：14 键、18 键、九键打双拼
- **前提**：B0-双拼（小鹤），鸿蒙。
- **操作**：设置里 **双拼键盘** 依次选 14 键、18 键、九键，每次回到框里按 n i h c 的键，点候选「你好」。
- **预期**：键盘换成选的那种；候选里有「你好」，点了上屏。

### KB-173 [P1] 鸿蒙：注音全键盘，九键连按选字母
- **前提**：B0，鸿蒙。
- **操作**：**拼音键盘** 选注音全键盘，打 ㄋㄧˇㄏㄠˇ，点「你好」；再选九键，**连按选字母** 选慢，快速按 66 44。
- **预期**：前三个候选里有「你好」；连按后拼音行是 n h。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness.zhuyinFullThenNineMultiTap。

### KB-174 [P1] 鸿蒙：英文九键连按
- **前提**：B0-英文，鸿蒙。
- **操作**：**英文键盘** 选九键，打字方式选连按，快速按 44 33。
- **预期**：框里是 he（句首大写也算）。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness.englishNineMultiTap。

### KB-175 [P1] 鸿蒙：导入自己分组的布局打拼音
- **前提**：B0，鸿蒙。
- **操作**：设置 → 外观 → 布局，导入 web/theme-maker/examples/layouts/k17.layout，用在拼音上；回到框里按 BN、IO、HJK、A、IO，点「你好」。
- **预期**：确认页写着能用在拼音、双拼和各码表的键盘；键盘是导入的 17 键，前五个候选里有「你好」，点了上屏。双拼用它见 SP-112。

### KB-301 [P1] 鸿蒙：滑动命令光标到开头/结尾、选中至文首/文尾
- **前提**：B0，鸿蒙；`key_swipes` 把 d 上滑设成「好」、f 下滑设成光标到开头、g 下滑设成光标到结尾、j 下滑设成选中至文尾、k 下滑设成选中至文首；设置 → **按键** 里关掉 **打字时不触发编辑类滑动**（开着时打着拼音划的那几下什么也不做，见 KB-350）。
- **操作**：打「你好我们」；f 下滑、d 上滑；g 下滑、d 上滑；f 下滑、d 上滑、j 下滑、点 ⌫；打「你好」，k 下滑、点 ⌫。
- **预期**：「好」先加在最前，再加在最后，再加在最前（「好好你好我们好」）；选中至文尾后 ⌫ 只剩「好」；末尾打「你好」后选中至文首，⌫ 删光。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeySwipesHarness.swipeCommandsToTheEnds。

### KB-302 [P1] 鸿蒙：大小与样式的键盘高度、左右边距、底部边距
- **前提**：B0，鸿蒙；大小与样式全部跟随主题。
- **操作**：量键盘画布的宽高；把键盘高度设成「很高」（`keyboard_height_percent` 38）、左右边距设成「宽」（24 dp）、底部边距选「自己调」、竖屏拖到 65，再量；打「nihao」。
- **预期**：键盘变高，左右各缩进约 24 dp，画布底边离屏幕底边约 65 dp（系统那一行 45 dp，多出约 20 dp），横屏那条不动，横过来键盘还在原处；选回「跟随主题」键盘回到原处；列表里没有「贴底」（从安卓备份来的显示成「自己调」最低一格）；照常出「你好」。

### KB-303 [P2] 鸿蒙：字母大写显示、无边框大圆角
- **前提**：B0，鸿蒙。
- **操作**：设 `letter_case` Upper、按键边框「无边框」、按键圆角「大圆角」、`popup_on_key_press` 关；截键盘；打「nihao」。
- **预期**：字母键显示大写，键没有底色和边框；照常出「你好」（大小写只管显示，不改打出的字）。按键气泡关掉后按键不冒气泡（hdc 按下即抬起，截不到，只看代码门）。

### KB-311 [P1] 鸿蒙：候选字号
- **前提**：B0，鸿蒙。
- **操作**：打「nihao」，量第一个候选字的高；把候选字号设成 28（`candidate_text_size`），再打「nihao」量。
- **预期**：候选字变大，候选栏跟着变高（每 1 sp 高 2 dp）；照常出「你好」。

### KB-312 [P1] 鸿蒙：候选词注音（拼音、注音符号）
- **前提**：B0，鸿蒙。
- **操作**：候选词注音设「拼音」（`engine/CandidateReading` Pinyin），打「nihao」，截候选栏；再设「注音符号」，打「nihao」，截候选栏。
- **预期**：拼音时每个字上方标出带声调的读音（「你好」上是 nǐ hǎo），候选栏变高，一个词的拼音连成一行、音节间隔一样，字一个挨一个、不被拼音拉开（见 PY-346）；注音符号时读音竖排在每个字右边，候选栏不变高；两种都照常能点选「你好」。

### KB-313 [P2] 鸿蒙：首选词加底色
- **前提**：B0，鸿蒙，像素主题（第一个候选没有底色）。
- **操作**：打开「首选词加底色」（`candidate_first_block`），打「nihao」，截候选栏。
- **预期**：第一个候选有一块强调色的浅底，其余候选不变。

### KB-314 [P1] 鸿蒙：编码行嵌在键盘里
- **前提**：B0，鸿蒙，全键盘。
- **操作**：编码行设「嵌在键盘里」（`code_row_style` Embedded），打「nihao」，截键盘；删完再看。
- **预期**：拼音显示在候选栏上方键盘自己的一行里（全键盘约 18 dp 高），不浮在应用上；删完那一行还在、只是空的，键盘不跳；照常出「你好」。

### KB-315 [P1] 鸿蒙：滑动列上长按的菜单
- **前提**：B0，鸿蒙，普通文本框。
- **操作**：切数字键盘，长按右边那一列的第二项「-」，点 **移到最前**，再点上方提示的 **撤销**；长按第一项「+」，点 **删除「+」**，再撤销；长按「+」点 **编辑这一列…**。
- **预期**：第二项的菜单有「移到最前」「编辑这一列…」「删除「-」」，第一项的没有「移到最前」；移到最前后列首是「-」，键盘上方写「已移到最前」带撤销，撤销后列首回到「+」；删除后「+」不在列里，提示「已删除「+」」，撤销后回来；编辑这一列打开应用的滑动列编辑页（写「共 N 项」）。同安卓 ScrollColumn 的菜单；键盘自己写 scroll_lists，应用页随后读到同一份。


### KB-316 [P1] 鸿蒙：编码进输入框（编码行「输入框里」）
- **前提**：B0，鸿蒙，普通文本框，全键盘。
- **操作**：编码行设「输入框里」（`code_row_style` InField），打「nihao」，看输入框和键盘上方；点候选「你好」；再打「zai」，按三下 ⌫。
- **预期**：拼音作为预上屏文字显示在输入框里光标处（带下划线），键盘上方不再浮编码；点「你好」后框里是「你好」，拼音不留；再打「zai」又进框，删完框里只剩「你好」。同安卓「编码行 输入框里」（预上屏文字的光标总在末尾，见 xplat.md §8）。
### KB-317 [P1] 鸿蒙：九键按键字母（t9_letters）
- **前提**：B0-英文，鸿蒙。
- **操作**：九键的按键字母设成 4 键为「xyz」（`t9_letters` = `abc,def,xyz,jkl,mno,pqrs,tuv,wxyz`），英文键盘选九键、打法选连按，连按两下 4，截键盘。
- **预期**：4 键上写的是 XYZ，连按两下打出「y」；同安卓按 `t9_letters` 画键、打字（拼音九键和快速输入的键也照它）。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness.nineLettersOfAKey。

### KB-344 [P1] 鸿蒙：⋯ 的面板和展开的候选盖住九键左边那一列
- **前提**：B0-九键，鸿蒙，普通文本框。
- **操作**：看九键左边的符号列；点栏左边的 ⋯；关上，打「42」（hai），点候选栏右边的 ⌄ 展开候选；收起。
- **预期**：⋯ 打开的面板（快速输入、主题、输入法设置……）上没有左边那一列的符号，面板的第一列点得到；展开的候选第一列是候选字，上面没有叠着拼音（hai、gai……）；关上面板、收起候选后左边那一列照旧，打字时是拼音。同安卓：ScrollColumn 是键盘的一部分，面板盖住键盘时它也不在。

### KB-176 [P1] iOS：14 键、注音全键盘、英文九键连按
- **前提**：B0，iOS。
- **操作**：**拼音键盘** 选 14 键，按 BN、UI、GH、AS、OP，点「你好」；再选注音全键盘，打 ㄋㄧˇ，点「你」；**英文键盘** 选九键、打字方式选连按、**连按选字母** 选慢，在英文里快按两下 4，停一会儿再按一下 4。
- **预期**：键盘换成选的那种；14 键的候选里有「你好」、注音的有「你」，点了上屏；英文九键快按两下框里只有 h（句首大写也算），停过之后再按是新的 g。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testGrouped14、testZhuyin、testEnglishNine。

### KB-177 [P1] iOS：按键滑动设成光标到开头、到结尾、切键盘、表情
- **前提**：B0-英文，iOS；按键滑动里 a 上滑 **光标到开头**、s 上滑 **光标到结尾**、d 上滑 **切键盘**、f 上滑 **表情**；**打字时不触发编辑类滑动** 开着（默认）：英文打的 x 不算打字中，和安卓一样（见 KB-352）。
- **操作**：打 ok 空格；a 上滑，打 x；s 上滑，打 y；d 上滑，点 **取消**；f 上滑。
- **预期**：x 打在最前面，y 打在最后；d 上滑出「键盘」选择，取消后回到键盘；f 上滑打开表情面板。键上画着这些滑动的字（开头、结尾、键盘、表情）。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testSwipeCommands。

### KB-345 [P1] iOS：拼音 18 键、双拼九键
- **前提**：B0，iOS；**输入法** 里加上双拼，方案小鹤。
- **操作**：**拼音键盘** 选 18 键，在拼音里按「你好」的键，点候选「你好」；再 **双拼键盘** 选九键，换到双拼，按 n i h c 的键，点候选「你好」。
- **预期**：键盘换成选的那种；18 键前五个候选里有「你好」，双拼九键候选里有「你好」，点了都上屏（同鸿蒙 KB-169、KB-172）。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testPinyin18AndShuangpinNineType（ManualCasesHarnessTests：18 键按 n i h a o 所在的键，前五个候选有「你好」；双拼九键按 6442 出「你好」，点了都上屏）。

### KB-340 [P1] iOS：键盘高度、两侧和底部边距
- **前提**：B0，iOS；外观 → 大小与样式。
- **操作**：键盘高度选 **很高**（不跟随主题）；再选 **紧凑**；再把两侧边距设 24、底部边距设 20（都不跟随主题）。每次回到输入框看键盘。
- **预期**：很高时键比 **标准** 高，紧凑时矮、键上不画角标；有边距时键离屏幕左右各 24 pt、离底部 20 pt，边距里是键盘的底色。横屏用 `_landscape` 那一组（横屏按行高，不按屏高的百分比）。跟随主题时用主题给的，主题没给用设置里的数。
- **iOS**：`ios/tools/sim-test.sh` 的 testSizes。

### KB-341 [P1] iOS：候选字号、候选词注音、首选加底色、编码行嵌入、按键样式
- **前提**：B0，iOS。
- **操作**：候选字号设 28、候选词注音选 **拼音**，打 nihao；再改成候选词注音 **注音**、打开 **首选加底色**、编码行选 **嵌在键盘里**、按键边框 **无边框**、横向间距 **宽松**、圆角 **大圆角**，打 nihao，选「你好」。
- **预期**：拼音时候选栏变高，每个字上面一行小字拼音（nǐ hǎo），一个词的拼音连成一行、音节间隔一样，字一个挨一个、不被拼音拉开（见 PY-346）；注音时注音竖排在每个字右边，栏不变高；首选「你好」下面一块底色；编码行单独一行在候选上面（选 **矮一点** 时是候选栏上沿那一小行，选 **高一点** 时再高一点）；键没有边框、键之间更宽、圆角更大。「你好」上屏。
- **iOS**：`ios/tools/sim-test.sh` 的 testCandidateLooks；`ios/tools/sim-test.sh unit` 的 harness 测试 LooksHarnessTests 的 testTheFirstBlockIsUnderTheFirstCandidate（首选底色只在 cand-0 下）、testTheKeyStyleReachesTheScene（无边框、宽松、大圆角各自改了 q 键）、testZhuyinKeepsTheBarsHeight（注音时栏高同不注音，拼音时更高）、testAnEmbeddedCodeRowIsALineOfItsOwn（嵌在键盘里时编码行更高、单独一行在候选上面）。

### KB-342 [P1] iOS：单手模式
- **前提**：B0，iOS。
- **操作**：⋯ → **单手模式**；点键旁边的 ←；打 nihao 选「你好」；点 ⤢。
- **预期**：打开后键缩到右边（宽约八成，最宽 420 pt），左边空出的地方有 ← 和 ⤢ 两个按钮；点 ← 键移到左边，按钮到右边；单手时照常打字；点 ⤢ 回到整个宽度、按钮消失。竖屏横屏各记各的（`keyboard_style_portrait`/`_landscape`），换边记在 `one_handed_side`，和安卓同名。工具栏加了「单手模式」按钮时点它也一样。表情、剪贴板等面板仍是整个宽度。
- **iOS**：`ios/tools/sim-test.sh` 的 testOneHanded。

### KB-343 [P2] iOS：按键振动时长
- **前提**：iOS 真机，按键时振动 **启用**，振动时长（按下）设 60 ms。
- **操作**：点几个键；再把时长设回 0（系统默认），点几个键；再把 **按键时振动** 关掉，点几个键。按键时振动启用和关掉时各长按一次候选词。
- **预期**：60 ms 时每键一下明显更长的振动（Core Haptics 连续振动，强度按振动强度）；0 时是系统的轻触；关掉后不振。启用时长按候选振一下，和长按键一样；关掉后长按候选也不振。模拟器没有振动，读设置的部分见单测 BuzzLengthTests。

### KB-370 [P1] 长按回车换行，不发送
- **前提**：B0；用调试包的测试宿主 `TypingHostActivity` 的多行「聊天」框（回车是「发送」），或测试页的「聊天」框；还有测试台 `ime` 页的「回车是 send」框 `ime_send`（只报一行、回车是发送，和开着「回车发送」的 QQ 聊天框报的一样）。鸿蒙用 UAT 包 `aa start … --ps uat fields` 打开的页（「聊天：回车发送」`uat-chat`、「一行：回车发送」`uat-send-line`、「搜索：回车搜索」`uat-search`、多行框 `uat-lines`、邮箱框 `uat-email`，发送和搜索记在 hilog）。
- **操作**：打几个字，长按回车键，看弹出的格子，不挪手指松开；再长按回车，滑到左边一格松开；在 `ime_send` 框打几个字，长按回车不挪松开，再点一下回车；回到 B0 点「搜索」框，长按回车不挪松开；打 ni 不上屏，长按回车不挪松开。浏览器（Chrome）打开一个有多行文本框（textarea）的网页和一个回车发送、Shift+回车换行的网页聊天框，各打一个字后长按回车不挪松开，再打 ni 不上屏长按回车不挪松开。
- **预期**：弹出两格，换行（回车箭头）在手指上面，表情在它左边；第一次松开框里多一个换行，没有发送；第二次打开表情面板；`ime_send` 框里长按也多一个换行、没有发送（事件记录里没有 send），点回车照样发送；「搜索」框（只能写一行）里长按松开和点回车一样，执行了搜索；打着 ni 时在多行框里先上屏「你」再换行，在「搜索」框里和点回车一样把 ni 原样上屏。网页的多行框里多一个换行；网页聊天框里也只换行、不发送（安卓发的是 Shift+回车；打着 ni 时先上屏「你」再换行）。鸿蒙版、iPhone 版弹出「换行」「表情」两格文字，松开换行（iPhone 上回车是「发送」的聊天框、回车就发送的网页里也只换行、不发送，打着 ni 时先上屏「你」再换行；回车是搜索、前往、下一项、完成的框和邮箱、网址、数字、密码框里和点回车一样；鸿蒙上回车是「发送」的框插入 `\n`、不发送，一行的发送框也一样（鸿蒙分不出一行和几行，框里留着换行符），打着 ni 时先上屏「你」再换行；报多行（MULTILINE）的框里回车是完成、前往时也换行（见 KB-377）；「搜索」框和回车是完成、前往这类的别的框（邮箱、网址、数字）里和点回车一样，打着 ni 时 ni 原样上屏；回车本来就换行的框照回车换行；网页里回车是「发送」的多行框收不到插入的换行）。
- **真机才能测**：微信、QQ、Telegram 的聊天框（模拟器上没装，也装不上它们的账号）：长按回车松开只换行、不发送。2026-12-13 在模拟器（Android 16）上测过：Chrome 的 textarea、contenteditable、回车发送的网页聊天框，Google 信息的输入框，原生多行框，都只换行；这三个应用还没测。
  - 2026-12-13 6T（a57144e22 arm64 调试包，全新数据、导入文字包 v2；截图 dev/uat-out/20261213-keys-6t/，不入库）：Chrome 本地测试页（回车发送、Shift+回车换行）的 textarea 和 contenteditable：空框长按回车、打着拼音长按回车（先上屏首选再换行）、剪贴板锁定后点 ⏎ 两下，都只换行、没有发送（页面收到的都是 Shift+Enter，发送计数 0）。微信、QQ 已退出登录（要用户重新登录），Telegram 没装，三个仍没测。之前记的「Chrome 里长按回车只有表情一格」不是这个包的问题：当时默认输入法是正式版 0.6.3（io.github.sraw.youmo），调试包没启用过（数据目录是空的）。
  - 2026-12-15 6T（fix/073-enter-newline 的 arm64 调试包；QQ 开着「回车发送」）：QQ 聊天框报 inputType=0x80001（没有多行标志）、imeOptions=0x4000004（发送），修之前（0.7.2-83 调试包）长按回车松开走了回车自己的「发送」，打的字直接发出去了。修好后：长按回车松开框里是「测试换行\n」、没有发送；接着打「第二行」点一下回车，发出一条两行的消息；打 ni 不上屏长按松开是「你\n」。另试过 Shift+回车和直接上屏 `\n` 在这个框里都只换行。
  - 2026-12-15 模拟器（youmo29，Android 10，同一个调试包，测试台）：`ime_send`、`short_message` 长按松开是「啊\n」、没有动作，点回车是发送（actionId 4）；`multiline` 长按、点回车都换行；`ime_search` 长按和点回车一样搜索（actionId 3）、没有换行；`text`（回车是下一项）长按和点回车一样。
- **JVM**：`KeyboardUatTest.holdingReturnBreaksTheLineWithoutSending`、`KeyboardUatTest.holdingReturnInAFieldOfOneLine`（只报一行的框：回车是发送的换行，搜索、完成这些照回车）、youmo-board `field::tests::newline_is_text_only_where_the_field_takes_lines`；设备上看一遍弹窗（冒烟）。
- **iOS**：`BoardsUatHarnessTests.testHoldingReturnNeverSends`，应用里 `TypingUITests.testHeldReturnInAChat`。
  - 2026-12-24 iPhone 模拟器（探测用的包）：回车是「发送」的 UITextView（`shouldChangeTextIn` 里见 `\n` 就发）、SwiftUI 的 `TextField(axis: .vertical)`（`onSubmit`）和 `TextEditor`、网页里回车就发的 textarea 和 contenteditable：都只多一个换行、没有发送。在 `textViewDidChange`、`onChange` 里找 `\n` 的照样发送。一行的 UITextField、SwiftUI `TextField` 多一个空格，网页的 input 没有反应。
  - 2026-12-13 鸿蒙模拟器（Pura 90，dev/0.7.3 @ 2497432ec 的 UAT 调试 HAP；截图 dev/uat-out/20261213-hm-emu/，不入库）：多行框（回车换行）空框长按 ⏎ 弹「换行」「表情」，松开框里是 `\n`；打 ni 长按松开是「你\n」：通过。**ArkUI 的发送框（TextArea，enterKeyType Send，测试页临时加的）不通过**：空框长按选「换行」直接发送了（onSubmit 触发）；打着 ni 长按选「换行」框里是「ni」，没有换行、没上屏「你」。原因：TextArea 报的 inputPattern 是 -1（不是 MULTILINE），回车类型是发送时 `Typing.multiLine()` 也是假，`newline()` 走了 `Typing.key('enter')`。浏览器里的网页聊天框没测成：模拟器的浏览器页面一片白（页面取到了，没画出来）。
  - 2026-12-13 鸿蒙模拟器（Pura 90，feat/073-hm-fix 的 UAT 调试 HAP，首页的「聊天：回车发送」框 `uat-chat`、「一行：回车发送」框 `uat-send-line` 和「UAT 清空」按钮只在 UAT 调试 HAP 里有；截图 dev/uat-out/20261213-hm-fix/，不入库）：修好后再跑：发送框（TextArea，回车是发送）空框长按松开框里是 `\n`、没有发送（`uat chat SENT` 没出现）；打 ni 长按松开是「你\n」；多行框照旧 `\n`、「你\n」。鸿蒙给键盘的输入属性分不出一行和几行（TextArea 和 TextInput 都报 inputPattern -1），所以一行的发送框（TextInput）里长按「换行」也插 `\n`、不发送（框里留着换行符）；邮箱、网址、数字框照点回车。回车是搜索的框（`uat-search`，TextInput，enterKeyType Search）长按松开和点回车一样执行搜索（`uat search SEARCHED`），框里没有换行；打着 ni 时 ni 原样上屏。只在回车是「发送」的框插换行（12-13 用户定），搜索、完成、前往这类框照回车自己的动作。**自动**：youmo-engine-ohos `newline::tests::a_chat_box_breaks_the_line_and_never_sends`。

### KB-371 [P1] 连按两下空格打出标点
- **前提**：B0，拼音；设置 → 通用输入 → 中文输入法 → **连按两下空格打出** 选「。」。
- **操作**：在空框里打 nihao，按空格上屏「你好」，马上再按一下空格；再快速连按两下空格；再按一下空格、停一秒再按一下；⋯ 里切到英文标点，快速连按两下空格，再切回中文标点；在「网址」框里快速连按两下空格；在「密码」框里切到中文（能切时）、和「数字」「电话」框里（键盘上有空格时）快速连按两下空格；把设置改回「关」，快速连按两下空格；切到英文，快速连按两下空格。
- **预期**：第一次框里是「你好。」（接在候选后面）；连按两下是「。」（第一下的空格换成句号）；中间停了一秒的是两个空格；英文标点时打出半角的「.」；网址框里是两个空格；密码、数字、电话框里也是两个空格；设置关时是两个空格；英文是英文自己的连按两下打出句号（「. 」），不管这一项。鸿蒙版、iPhone 版一样（设置在各自的通用输入里；手工照做。鸿蒙的 harness 有 TypingHarness 的 twoSpacesAfterPinyinTypeTheMark、twoSpacesReplaceTheFirstAndAThirdIsASpace、twoSlowSpacesAreSpaces、twoSpacesInAPasswordAreSpaces、aSecondSpaceStillTypingUsesThePairUp；iOS 有 harness 的 testDoubleSpace、testDoubleSpaceAfterACandidate、testDoubleSpaceSlow、testDoubleSpaceStillTypingAfterTheFirst、testDoubleSpaceInAPassword 和 UnitTests 的 FieldTests.testAPasswordANumberOrAPhoneIsTypedAsIs）。
- **JVM**：`DoubleSpaceUatTest.aQuickSecondSpaceTypesTheChosenMarkInPlaceOfTheFirst`、`EditorTraitsTest.aTerminalAPasswordANumberAPhoneOrADateIsTypedAsIs`（密码、数字、电话、日期、终端的框不管）、`DoubleSpaceUatTest.inAPasswordOrPhoneFieldTwoQuickSpacesStayTwo`（密码框、电话框里经键盘连按两下仍是两个空格）、`DoubleSpaceUatTest.offOrSlowTwoSpacesStayTwoSpaces`、`DoubleSpacePinyinUatTest.afterACandidateTheMarkFollowsIt`、`DoubleSpaceUatTest.stillTypingAfterTheFirstTheSecondIsASpace`、`DoubleSpacePinyinUatTest.aKeyStraightAfterTheSecondComesAfterTheMark`、`DoubleSpacePinyinUatTest.underEnglishPunctuationTheMarkIsHalfWidth`；设备上手工冒烟一遍（两下要在 0.3 秒内，adb 每次点按都要起一个进程，不一定赶得上，脚本不跑）。

### KB-372 [P1] 键上滑的文字整段画出，「显示为」也换变量
- **前提**：B0，全键盘；**按键 → 按键字符和快捷键** 里把 q 的下滑设成文字「你好」，j 的下滑设成文字「现在怎么样了」，k 的下滑设成文字「早上好」、勾 **使用变量**、**显示为** 写 `${fullhour}:${minute}`。
- **操作**：回到键盘看 q、j、k 的键角；在 k 上下滑；把键盘高度改成紧凑再看 j。
- **预期**：q 上画「你好」整个两个字（以前也是两个字）；j 上整段画出「现在怎么样了」，放不下时先压窄，压到不到 65% 才画「现在…」，再放不下画「现…」（和 0.7.2 一样），最后才画图标（窄屏、紧凑、横屏时）；k 上画现在的时间（如「09:05」），过一分钟跟着变，滑出打出「早上好」；按键字符和快捷键页 k 的卡片收起时写「文字：早上好（显示为「${fullhour}:${minute}」）」。鸿蒙版、iPhone 版的键角一样（同一套画法；手工看）。
- **JVM**：`SwipeSlotVariablesTest.aLabelOfVariablesIsDrawnFilledIn`、`SwipeSlotVariablesTest.typedAndDrawnFilledIn`、`PopupOverridesFragmentTest$Dialog.eachWaysNoteIsWhatTheKeyboardMakesOfIt`；Rust `slot_marks::tests`；设备上截图看一遍。
- **iOS**：BoardsUatHarnessTests.testATextWithTheTimeInIt。

### KB-373 [P1] 开右滑：给 i 设的右滑文字右滑打出，左滑（关着）打 i
- **前提**：B0，拼音全键盘；**按键 → 滑动方向** 勾上 **右**；**按键字符和快捷键** 里 i 的 **右滑** 设成文字「右」。
- **操作**：回测试页看 i；在 i 上往右滑一个多键宽，松手；再往左滑一个多键宽；把 **右** 关掉回来再往右滑。
- **预期**：i 右边中间画着「右」（右滑默认右侧），小字照旧在右上。右滑打出「右」；左滑（左关着）当点了 i，拼音行出现 i；右关掉后键上不画「右」，往右滑出键是取消（和以前一样）。
- **JVM**：`SwipeSlotsUatTest.aRightSwipeOnTypesItsTextItsMarkAtTheRightSide`、`SwipeSlotsUatTest.sidesOffNoMarkAndTheMoveAsBefore`；Rust `key_touches`（左滑打文字、横竖占优、滑回取消）；设备上跑一遍截图。
- **三个平台**：安卓、iOS、鸿蒙都跑（同一份 Rust 触摸规则）：设置在 iOS 经 App 的 `-engineOptions`，在鸿蒙经 UAT 包的 `uat set`；滑动在 iOS 是 XCUITest 的拖动，在鸿蒙是 `uinput`。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### KB-374 [P1] 在键上划选了滑行输入：左右滑灰掉，右滑不打设的文字
- **前提**：同 KB-373（右开、i 右滑「右」）；**通用输入 → 在键上划** 选 **滑行输入**。
- **操作**：打开 **按键**，看 **滑动方向** 行，点开看；回测试页看 i，在 i 上往右滑一个多键宽；**在键上划** 改回 **关**，再看 i、再往右滑。
- **预期**：**滑动方向** 行下面写「上滑、下滑、右滑」和「在键上划选了滑行输入时不能左右滑」，对话框里左、右灰掉，右仍勾着；i 上不画「右」，右滑不打「右」（是滑行或点键）；改回关后不用重开键盘，i 上画「右」，右滑打出「右」。
- **JVM**：`SwipeSlotsUatTest.withGlideTypingPickedNoRightSwipeNorMarkTillItIsOff`、`KeyMarkPositionSettingsTest.withGlideLeftAndRightGreyedAndKept`；设备上跑一遍：设备脚本只做到在 i 上往右滑和看 **滑动方向** 行与对话框，「改回关后不用重开键盘」只在 JVM 上断言。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### KB-375 [P1] 只开右滑、关掉上下：空格移光标、退格左滑删除、功能键点按照旧，字符键右滑照打
- **前提**：B0，拼音全键盘；**滑动方向** 只勾 **右**；i 的 **右滑** 设成文字「右」。
- **操作**：在框里打 nihao 上屏「你好」，再打 women 上屏；按 ⌫ 往左滑一段松手；清空，在 i 上往右滑一个半键宽；清空，在 q 上往上滑；清空，再打「你好我们」，在空格上往左滑一小段，点 ⌫。
- **预期**：⌫ 左滑选中光标前的字，松手删掉；q 上滑当点了 q（上关着）；i 右滑滑出键宽也一直有气泡，松手打出「右」（上下关着不等于这个键没有滑动）；空格左滑光标往左走，点 ⌫ 删掉光标前的一个字（不是最后一个字）。
- **JVM**：`SceneTouchTest.onlyRightOnTheSpaceAndBackspaceSwipesAndTapsAsEver`、`SwipeSlotsUatTest.rightAloneOnASwipeRightPastAKeysWidthStaysAndTypes`；Rust `key_touches::tests::right_alone_on_keeps_the_bubble_past_a_keys_width`；设备上跑一遍。
- **三个平台**：安卓、iOS、鸿蒙都跑，做法同 KB-373。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### KB-376 [P1] 笔画筛选：设了右滑命令的键右滑走命令，没设的横划是「横」；只从没有下滑命令的键起笔也算右滑
- **前提**：B0，拼音全键盘；**在键上划** 选 **笔画/声调筛选**；**滑动方向** 勾上 **右**；i 的右滑设成命令 **笔画：竖**。
- **操作**：打 shi，在 o 上往右划一笔；再在 i 上往右划；打开 **只从没有下滑命令的键起笔**，在 **按键字符和快捷键** 里点 i 看右滑卡片；关掉 **右** 再看。
- **预期**：o 上横划筛「横」（o 的右滑是空的）；i 上右划是它自己的命令，筛「竖」，不是「横」；没打出字母。**只从没有下滑命令的键起笔** 开着时，i 的右滑卡片底下写「这个键以后不能起笔画」，右关掉后不写；设置说明写「设了下滑、左滑或右滑命令的键」。
- **JVM**：`SwipeSlotsUatTest.underStrokeFilterAKeysOwnRightSwipeWinsAndOtherKeysStillDrawAcross`、`PopupOverridesFragmentTest$Dialog.aRightCommandUnderPlainKeysSaysTheKeyStartsNoStroke`；Rust `a_strokes_own_ways_and_the_guard_go_four_ways`；设备上跑一遍：设备脚本只做打 shi、o 横划、i 右划这几步，「只从没有下滑命令的键起笔」的卡片说明只在 JVM 上断言。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### KB-390 [P1] 快捷命令：符号面板、数字键盘，工具栏上有的命令和按钮同名同图标
- **前提**：B0，拼音全键盘；q 的上滑设成 **符号面板**，w 的上滑设成 **数字键盘**。
- **操作**：打 ni，上滑 q；返回字母键盘，上滑 w；在 **按键字符和快捷键** 里点 q 打开命令列表看一遍。
- **预期**：上滑 q 先上屏首选，再打开符号面板；上滑 w 到数字键盘。命令列表里 **符号面板**、**数字键盘**、**拆字** 接在「面板」组的 **语音输入** 后面，**全角**、**中英文标点**、**候选词注音**、**手写** 接在「开关」组的 **切简繁** 后面，**悬浮键盘** 是「键盘」组的第一个；和工具栏按钮同名的，键角画的也是按钮的图标。
- **JVM**：`ToolbarCommandsHostTest.aCommandOfTheToolbarsHasItsButtonsNameAndIcon`、`theSymbolPanelAndTheNumberPadOpen`、`theSymbolPanelIsRememberedAsItsKeysIs`、`theNumberPadOpens`。

### KB-391 [P1] 快捷命令：拆字
- **前提**：B0，拼音全键盘；空格的下滑设成 **拆字**。
- **操作**：下滑空格，打 niuniuniu；清空，下滑空格后马上按 n；清空，打 ni 后下滑空格；拼音换成九键，下滑空格再按 648648648；换成五笔，下滑空格；**通用输入** 里关掉 **拆字** 再在拼音上滑一次。
- **预期**：全键盘编码行出 `u`，接着打出「犇」；马上按的 n 排在 u 后面（`un`）；打着 ni 时先上屏首选再出 `u`；九键编码行出 `U`，出「犇」；五笔上、关掉拆字后什么都不打，打着的也不上屏，键盘上方提示「这里不能拆字」。网址、邮箱框里拼音下照样出 `u`（鸿蒙 App 自己的邮箱框先用英文，切回拼音后一样）；在这两种框里打着 baidu 时下滑空格，先上屏的是字母 `baidu`，不是「百度」，快速输入、剪贴板、全选、移光标这些命令也一样（鸿蒙 0.7.3 上屏的是「百度」）。
- **JVM**：`ToolbarCommandsHostTest.chaiziTypesUOnFullPinyinWhatIsTypedInFirst`、`chaiziSaysWhereNothingOpensIt`、`chaiziOffInTheSettingsIsSaid`、`aKeyPressedStraightAfterChaiziComesAfterItsLetter`、`chaiziRightAfterASwitchIsTheNewInputMethods`（刚切到五笔就滑：按五笔算，说不能拆字）、`chaiziWorksInAnEmailField`；Rust `the_chaizi_command_types_what_opens_it_on_each_keyboard`。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeySwipesHarness.chaiziInAnAddressNotInANumber、addressesKeepTheLettersUnderCommands（网址、邮箱框里打着 baidu，十二种命令逐个做，框里都是 `baidu`；普通框是「百度」）。

### KB-392 [P1] 快捷命令：候选词注音、手写、悬浮键盘、全角、中英文标点
- **前提**：B0，拼音全键盘；q、e、r、t 的上滑依次设成候选词注音、悬浮键盘、全角、中英文标点，w 的上滑和逗号键的上滑都设成手写；候选词注音设成 **注音符号**。
- **操作**：上滑 q 两次，各打 ni 看候选；上滑 e 两次；上滑 r 看工具栏的 **全角**；上滑 t 点逗号；上滑 w，再上滑逗号键；切到英文再上滑 w；回到拼音，打着 hao 时把这五个各滑一次；把数字键盘 1 的上滑设成候选词注音，在数字键盘上滑一次。
- **预期**：q 第一次关掉注音、第二次回到注音符号，键盘上方各说一次现在是哪种；w 开手写（这时在字母键上滑是写字），上滑逗号键关掉；e 键盘浮起来、再回到底部；r 后是全角，t 后逗号打英文的；英文里上滑 w 提示「这里不能手写」；打着 hao 时先上屏「好」再执行，不丢字；在数字键盘上滑 1 后还是数字键盘。
- **JVM**：`ToolbarCommandsHostTest.candidateReadingGoesOffAndBackToItsStyle`、`handwritingFlipsAndIsSaidWhereItDoesNotWrite`、`floatingFloats`、`fullWidthAndPunctuationFlipTheEnginesToggles`。
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeySwipesHarness.toggleCommandsCommitFirst、candidateReadingComesBackInItsStyle。

### KB-393 [P1] 快捷命令：不认识的命令和这个平台没有的命令都留着
- **前提**：滑动设置里有一个这一版不认识的命令（从更新的版本恢复）。
- **操作**：打开 **按键字符和快捷键** 改另一个键，再看设置里存的内容；再在那个键的对话框里什么都不改点 **确定**，只改另一个方向点 **确定**；点 **多选** 选中那个键，点 **翻转**，看存的内容，再点一次 **翻转**；点两次 **翻转上下滑**，每次看存的内容；然后改那个键的那个方向。
- **预期**：改别的键、改这个键的别的方向时那一行都原样留着，键照默认画、照默认滑，这个键的对话框有 **恢复此键默认**；翻转、翻转上下滑一次，那条命令连同它的样子和标签到了相反的方向，再来一次回到原样，内容和没翻过时一样；改了它自己的那个方向才换掉。iPhone 上没有手写、悬浮键盘两个命令：列表里不出现（全选、撤销、语音输入这些做不到的也不出现），恢复来的留着、对话框里照样显示、滑了当作空。鸿蒙上撤销、重做做不到：滑动、滑动列「加命令…」和宠物的列表里都没有；恢复来的在滑动的命令列表里照样显示（下面注「鸿蒙上用不了，滑了当点按」），在宠物的列表里注「鸿蒙上用不了，不做什么」，在滑动列那一行里照样画着、滑了不做什么；语音输入有：滑了开麦克风，没有语音包时提示，不打字母。
- **JVM**：`ToolbarCommandsHostTest.aCommandOfALaterVersionIsThePresetAndKept`；ime-core `SwipeSlotsTest.aLaterVersionsCommandIsKeptTillItsWayIsSet`、Rust 同名的一条；翻转的 engine-binding `RustKeyPageTest.aLaterVersionsCommandGoesWithItsSlotWhenFlipped`、Rust `a_later_versions_command_flips_with_its_way`； `every_command_is_read_back_as_stored`；`PopupOverridesFragmentTest.Dialog.theDialogsOkWritesTheWaysChangedAlone`、Rust `a_dialogs_ok_writes_the_ways_changed_alone`、`only_what_is_done_here_is_offered_and_one_stored_stays_shown`（iOS 和鸿蒙各一条）；鸿蒙的 harness `KeySwipesHarness/voiceCommandRunsVoice`；改名的键带着走：`RenamedKeysTest.aLaterVersionsCommandGoesAlongToTheNewName`。


### KB-394 [P1] 选命令时一组一个标签页：三个平台同一份分组
- **前提**：B0。
- **操作**：在 **按键字符和快捷键** 里点 a，下滑点 **换**，逐个点标签看一遍，再左右滑换页，选「笔画声调」里的「四声」；再点 **换**；换到别的标签看哪个标签有圆点；再到滑动列里点一行，点 **加命令…** 看一遍；**手势** 页点 **两指上滑**，换几个标签，点 **无**。安卓上横屏、字体最大、深色下各看一次。iPhone、鸿蒙上同样看。
- **预期**：命令分在六个标签页里，依次是「编辑」（复制、剪切、粘贴、撤销、重做、清除、恢复刚删除的、重复上屏、编辑菜单）、「光标」（全选、光标左移、光标右移、光标上移、光标下移、光标到开头、光标到结尾、选中至文首、选中至文尾、滑选）、「面板」（打开 ⋯ 面板、剪贴板、快速输入、表情、语音输入、符号面板、数字键盘、拆字）、「键盘」（悬浮键盘、切键盘、切输入法、选输入法、收起键盘、展开/收起工具栏）、「开关」（切简繁、全角、中英文标点、候选词注音、手写）、「笔画声调」（横竖撇点折、切换笔画/声调筛选、全/单、一声、二声、三声、四声）；每行有图标和名字。第一次打开停在「光标」，「全选」打着勾；第二次停在「笔画声调」，「四声」打着勾、看得见，换到别的标签时「笔画声调」上还有圆点。换页时对话框的高度、标签和按钮都不动。加命令… 一样分标签，没有滑选和「笔画声调」这一页，没有打勾的，停在第一页。**无** 在标签上面（安卓横屏时在 **取消** 那一行），换到哪一页都看得见，点了就选中。安卓界面是英文、繁体时标签跟着换（iPhone 版和鸿蒙版界面只有简体中文）。iPhone 和鸿蒙上只列做得到的，空的组没有标签。宠物的手势（**轻点**、**双击**、**划一下**）也一样分标签，标签上面是 **不做什么**；「光标」里没有滑选，「笔画声调」里只有切换笔画/声调筛选。
- **JVM**：`KeyShortcutsPageScreenshotTest.theDialogsAKeyOpens`（图 `dialog_commands`）、`PopupOverridesFragmentTest` 的加命令…、`GestureSettingsFragmentTest`（停在哪一页、各页的命令、高度不变、**无**、读屏念的、横屏最大字体）；binding `RustCommandGroupsTest`；Rust `the_commands_are_listed_under_six_groups_each_in_the_tables_order`、`the_pickers_commands_come_under_their_groups`（iOS）、`swipe_page_tests`（鸿蒙）；设备上看一遍。
- **iOS**：手工照做（点 **命令** 一行、「加命令…」、手势页的一行，进去是标签和列表）。
- **鸿蒙**：手工照做（标签 id `swipes-group-<组>`、`gestures-group-<组>`）。
### KB-377 [P1] 鸿蒙：多行框的回车是「完成」时，长按回车照样换行
- **前提**：鸿蒙；一个报多行（inputPattern MULTILINE）、回车是「完成」的框。ArkUI 的 TextArea、TextInput 都报 inputPattern -1（见 KB-370 的记录），只有自己用 `inputMethod.getController().attach` 叫键盘的框能报 MULTILINE：把 `harmony-testbed` 里 custom 页的 `terminal` 临时改成 `TextInputType.MULTILINE`、`EnterKeyType.DONE` 编一份（不提交）照做。
- **操作**：打几个字，长按回车，不挪手指松开；打 ni 不上屏，再长按回车不挪松开。
- **预期**：框里多一个换行，键盘不收起、不执行「完成」；打着 ni 时先上屏「你」再换行。
- **鸿蒙**：youmo-engine-ohos `newline` 的测试（`by(1, false, false) == "text"`）；设备上手工照做（2026-12-19 在 Pura 90 上通过，见 `runs/hm-0.7.3-release.md`）。

### KB-378 [P0] 打字时点过字母后，还没碰过的键照样能滑
- **前提**：B0，拼音全键盘；**打字时不触发编辑类滑动** 开着（默认）；**按键 → 按键字符和快捷键 → 全键盘**：j 的下滑设文字「好的」。键盘重新打开（切走输入法再切回，或重开应用）。
- **操作**：打 nihao 空格（上屏「你好」），马上在 j 上往下划；在 a 上往下划（全选）、在 x 上往下划（剪切）；在 v 上往下划（粘贴）。
- **预期**：j 下划打出「好的」；全选、剪切后框是空的；粘贴后又是「你好好的」。打字时点字母，键盘会看一遍所有的键，这时第一次用到的键也要接上滑动，不能从此一滑就没反应（上滑首选、下滑、左右滑、空格和 ⌫ 的滑动都一样）。
- **JVM**：`SwipesAfterTypingUatTest.everySwipeRunsOnKeysFirstAskedForWhileTyping`（从 0.7.2 带过来的设置：翻转上下滑、复制的布局、自定下滑；每种滑动打字前后各跑一遍，上屏后不停马上划）；`RustKeySwipesTest.aKeyAttachedInsideATouchTakesItsSwipes`；设备上脚本跑。
- **iOS、鸿蒙**：不涉及：键的滑动在 Rust 的 `KeyTouches` 里一次做好，没有安卓这种用到才做键、在滑动的调用里接上的路子。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### KB-379 [P1] 左滑文字太长：留在键左边中间，截成一个字，不挪到角上
- **前提**：B0，拼音九键；**按键 → 滑动方向** 勾上 **左**；**滑动图标位置** 里下滑选 **底部**；**按键字符和快捷键 → 九键** 里 9（WXYZ）的 **下滑** 设成文字「10时01分」，**左滑** 设成文字「可以左右滑」。
- **操作**：回测试页看 9 键；键盘高度改成紧凑、悬浮、横屏各看一次。
- **预期**：「可以左右滑」放不下时画在 9 键左边的中间，先压窄，再画「可…」，再只画「可」，最后这一个字再缩小；不画在左上角，不竖着排，不换成图标，不压着 WXYZ、右上的 9 和底部的「10时01分」。横屏键宽时整段画出，也在左边中间。图标的左右滑（如右滑设成粘贴）放不下时只缩小，留在那一边的中间。鸿蒙版、iPhone 版一样（同一套画法；手工看）。
- **JVM**：Rust `side_marks`（`a_long_left_text_on_a_narrow_nine_key_stays_at_the_left_middle_cut_short`、`a_side_mark_with_no_room_at_its_middle_shrinks_there`、`landscape_and_compact_keep_the_sides_at_their_middles`）；设备脚本只截默认高度竖屏那一张，紧凑、悬浮、横屏手工看。
- **注**：脚本在 debug 包上跑（`uat.py release` 的后一段）：要的设置直接写进 App 的设置文件（`run-as`，正式包不让）。

### KB-380 [P1] 新开的键盘打着拼音在没碰过的 v 上下划：气泡不闪「粘贴」
- **前提**：笔画开；**打字时不触发编辑类滑动** 开着（默认）；剪贴板里有一段字；**按键** 里的 **按键时弹出显示字符** 开着（默认）。切到别的输入法再切回来（键盘重新做一遍），切回后不碰 v。
- **操作**：打 han 不上屏，马上在 v 上慢慢往下划一行，划的时候看 v 上方的气泡（录屏逐帧看），抬手。
- **预期**：气泡先显示 v，过了起笔的距离后变成笔画（丨），从头到尾不出现「粘贴」，一帧也没有；抬手后编码行是 `han丨`，候选按竖筛，框里没粘贴进东西。（0.7.3 测试包在 6T 上这一下会先闪两帧「粘贴」：键是在打 n 时才做出来的，按下那一刻没问过「打字时不触发」。）
- **JVM**：`RustKeySwipesTest` 的 `a move whose down never came asks the guard, the bubble showing no command it blocks`（键在别的触摸里做出来、按下没传到时，第一次气泡自己去问，气泡和抬手答得一样）。
- **设备**：手工（闪只有两帧，要录屏看）。
- **iOS、鸿蒙**：不涉及（同 KB-378：键的滑动在 `KeyTouches` 里一次做好，按下总会传到）。

### KB-381 [P1] 鸿蒙：设置里「滑动方向」四个都看得到，下面没有一大片空白
- **前提**：鸿蒙；窄的屏（折叠屏外屏，或系统 **字体大小** 调到最大）再做一遍。
- **操作**：打开 **设置 → 按键**，翻到 **滑动方向**，勾上 **右滑**，接着往下翻。
- **预期**：**上滑**、**下滑**、**左滑**、**右滑** 四个都完整看得到，一行放不下时换到第二行，不切掉；这一行下面紧接着就是下一项，没有空白；勾上后照样能点掉。

### KB-450 [P1] 筛选方式选声调：在键上划的是声调
- **前提**：B0，拼音全键盘；**在键上划** 选 **笔画/声调筛选**；展开候选底栏点 **调/笔** 换到声调（或 0.8.0 起两指左右滑）。
- **操作**：打 zhong，在键上依次平着划一下、往右上划一下、往右下划一下、竖直往下划一下；点 **×** 清掉，再各从另一头划：从右往左平着划、从右上往左下划、从右下往左上划、从右边起笔画一个 ˇ；再把筛选方式换回笔画，竖直往下划一下。开着读屏时在候选栏从左往右扫一遍。
- **预期**：编码行依次多出 ˉ、ˊ、ˋ，候选跟着按声调筛；竖直往下那一下什么也不发生（不算声调，也不打字母）；从另一头划的依次是 ˉ、ˊ、ˋ、ˇ，和前面的一样；划的时候线是按键文字的颜色，候选栏和按笔画筛选时一样，没有小字「调」，候选不往右挪。换回笔画后竖直往下是「丨」，线回到强调色。读屏在第一个候选前念「在键上划声调筛选」，换回笔画后不念。
- **JVM**：`ToneFilterUatTest.withTonesChosenALineDrawnIsATone`、`theBarSaysTonesToAScreenReaderAndShowsNothingOfThem`；Rust `tone_shape`、`filter_kind`、`key_touches::tests::a_line_drawn_is_a_tone_where_the_filter_is_by_tones`。
- **iOS**：`TypingHarnessTests.testToneFilterOnTheKeys`。**鸿蒙**：`KeySwipesHarness/withTonesChosenALineDrawnIsATone`。

### KB-451 [P1] 两指左滑切到声调筛选，再划出的是声调
- **前提**：B0，拼音全键盘；**在键上划** 选 **笔画/声调筛选**；筛选方式是笔画（0.8.0 起的默认）；**按键 → 手势** 是默认的。
- **操作**：打 zhong；两指按在 s、k 上一起往左滑过两三个键；再往右上划一下 x；再两指一起往右滑；再两指一起往下滑，点返回。
- **预期**：左滑后提示条说「声调筛选」，编码行还是 zhong（「中」没有先上屏），s、k 都没打出来；往右上划出的是 ˊ，候选按二声筛；右滑后提示条说「笔画筛选」，筛选方式回到笔画；下滑打开 **⋯** 面板，点返回后编码行还在，什么都没上屏。
- **JVM**：`TwoFingerUatTest.twoFingersLeftFlipToTonesAndALineIsATone`；Rust `two_finger` 的各方向和阈值、`board_touch::tests::two_fingers_swiped_on_the_letters_cancel_their_keys_and_take_the_touch`、`key_touches::tests::two_fingers_swiped_together_run_their_command_and_type_nothing`。
- **iOS**：`TypingHarnessTests.testTwoFingerSwipes`。**鸿蒙**：`KeySwipesHarness/twoFingersLeftFlipToTonesAndALineIsATone`。

### KB-452 [P1] 两指下滑打开 ⋯ 面板；上滑默认不做事，设成「收起键盘」后收起
- **前提**：B0，点「普通」框，没在打字。
- **操作**：两指按在 s、k 上一起往下滑；点返回；两指往上滑；在 **按键 → 手势** 看 **两指下滑** 那一行，设成 **无**，往下滑；设成 **展开/收起工具栏**，往下滑两次；把 **两指上滑** 设成 **收起键盘**，往上滑；再把 **两指手势** 关掉，往上滑。
- **预期**：下滑打开 **⋯** 面板（工具栏那些按钮带名字的一页，右上角有齿轮），不是工具栏的第二行；默认的上滑什么都不做；那一行写「打开 ⋯ 面板」；设成无后往下滑什么都不变；设成展开/收起工具栏后第一次展开、第二次收起，离开设置再进来还是它；上滑设成收起键盘后键盘收起；关掉后不收。每次都什么也没打出。
- **JVM**：`TwoFingerUatTest.twoFingersDownOpenThePanelTillSetToNoneAndUpHidesWhenSetSo`、`GestureSettingsFragmentTest.aWaysCommandIsPickedFromItsGroupsTabOrSetToNone`（命令和按键滑动一样分标签页，**无** 在标签上面）；Rust `two_finger::tests` 的存取（测试包存下的旧默认当作没改过：`the_test_packages_default_is_the_new_one_and_a_choice_since_is_kept`）、各平台门的 `…offered_under_the_key_swipes_groups…`。
- **iOS**：`TypingHarnessTests.testTwoFingerSwipes`（下滑出 ⋯ 面板、上滑设成收起键盘那一半）。
- **鸿蒙**：手工照做；两指滑的认法和 KB-451 的 `KeySwipesHarness/twoFingersLeftFlipToTonesAndALineIsATone` 是同一段代码。

### KB-473 [P2] 两指手势的设置在开机第一次解锁前就生效
- **前提**：B0；**按键 → 手势** 里把 **两指上滑** 设成 **收起键盘**，返回离开这一页；手机设一个字母密码（不是 PIN：PIN 键盘不用输入法）作锁屏，按 ST-103 的做法。
- **操作**：重启，不解锁，在锁屏的密码框打开键盘，两指按在 s、k 上一起往上滑。
- **预期**：键盘收起（默认的上滑什么都不做）；什么也没打出。锁屏上弹不出我们的键盘时记阻塞。
- **JVM**：没有查效果的（`GestureSettingsFragmentTest` 查离开页面时设置复制到设备加密存储）；设备上手工跑。

### KB-474 [P1] 快捷命令「打开 ⋯ 面板」：栏上是什么都能开，打着的字留着
- **前提**：B0，拼音全键盘；q 的上滑设成 **打开 ⋯ 面板**，宠物的 **轻点** 也设成它；**显示展开按钮** 关。
- **操作**：没打字时上滑 q，点返回；打 ni，上滑 q，点返回，再点空格；点宠物，点返回。再把设置备份恢复到 0.7.3 上，看别的键的滑动。
- **预期**：每次都打开 **⋯** 面板；打着 ni 时不上屏，返回后编码行还是 ni，空格上屏「你」；点宠物也打开面板，返回后回到字母键。0.7.3 上 q 的上滑回到默认，别的键的滑动照常在。
- **JVM**：`ToolbarPinUatTest.thePanelCommandOpensThePanelWhateverTheBarShows`、`ToolbarCommandsHostTest.thePanelOpensOverWhatIsTyped`、`ToolbarPinUatTest.clearingRecentPutsWhatIsTypedInFirst`；备份在 0.7.3 上手工照做。
- **iOS**：`TypingHarnessTests.testPanelCommand`、`testPanelButtonsOverTypedText`（面板里点简繁、全角、标点、用我的输入习惯，每次接着打完上屏「你好」，⌫ 不删框里的字）、`testClearAndWordHintOverTypedText`；换键盘见 LC-68。**鸿蒙**：`KeySwipesHarness/thePanelOpensOverWhatIsTypedAndShutsAgain`、`thePanelsButtonsLeaveWhatIsTyped`、`clearingPutsInWhatIsTyped`、`thePanelPutsTheQuickListAway`；打着字切换习惯（选了一半、九键、笔画、快速输入）在 youmo-typist 的 `flipped_habits`；画出来的看 KB-485。

### KB-485 [P1] 鸿蒙：⋯ 面板盖在打着的字上，栏上是返回那一行
- **前提**：B0，拼音全键盘；q 的上滑设成 **打开 ⋯ 面板**。
- **操作**：打 ni，上滑 q；点 **繁体**，再点回来；点 **不用我的输入习惯**，再点回来；点栏最左边的返回；打 hao，按空格。
- **预期**：面板画出来，栏上只有返回那一行，看不到候选；点 **繁体** 后它亮起来、名字不变，面板还开着；返回后候选还在，编码行还是 ni，接着打 hao，空格上屏「你好」。

### KB-486 [P1] 快捷命令「全/单」：不展开也只列单字，和展开后的底栏是同一个开关
- **前提**：B0，拼音全键盘；q 的上滑设成 **全/单（只列单字）**（在 **笔画声调** 那一页）。
- **操作**：没打字时上滑 q；打 changcheng，上滑 q；点 ⌄ 展开看底栏，点底栏的 **单**，收起；再上滑 q，点第一个候选；再打 changcheng 上滑 q，按 ⌫ 删完，再打一次。换英文打 hel，上滑 q，再打 lo。打 changcheng 后开读屏双击命令。
- **预期**：没打字时什么也没有；上滑后不展开，候选栏只列「长」「常」「场」这些 chang 的单字，编码行不变；展开后底栏是 **单**，点了变 **全**，收起后候选栏又是「长城」；点了单字、后面的音节还在时仍是单字，整串上屏后下一次是 **全**；删完再打也是 **全**。英文里 hel 还在，接着打成 hello。读屏读「只列单字」「列全部」。
- **JVM**：`FilterBarUatTest.theCommandIsTheBarsKeyFoldedOrNot`；只列哪些、什么时候回到 **全** 是 PY-145 那些测试。
- **iOS**：`TypingHarnessTests.testSinglesCommand`。**鸿蒙**：`KeySwipesHarness/singlesIsTheExpandedBarsKey`。

### KB-487 [P2] 一个框里的前引号没闭合，换到别的框还是从前引号开始
- **前提**：B0，中文标点；**通用输入** 里的 **括号和引号成对输入，光标停在中间** 关掉。
- **操作**：在「普通文本」框打一个双引号；点「句子」框，再打一个双引号。回「普通文本」框清空，打一个双引号，收起键盘再点同一个框，再打一个。
- **预期**：两个框里各是「“」；同一个框里收起再打开后接着打的是「”」，框里是「“”」。
- **JVM**：`QuotesAcrossFieldsTest.anotherBoxStartsWithAnOpeningOne`、`QuotesAcrossFieldsTest.theSameBoxHiddenAndShownAgainClosesIt`、`QuotesAcrossFieldsTest.aBoxEmptiedByItsAppStartsAnew`；设备上不跑。

### KB-488 [P2] 数字键盘上的地球键：点、长按都先回到字母键盘
- **前提**：B0，拼音和英文；导入 `uat/fixtures/layouts/uat-number-globe.layout`（数字键盘，「返回」右边是地球键），在 **外观 → 布局** 里选成数字键盘。
- **操作**：在「普通文本」框点 **123**，点地球键；再点 **123**，长按地球键，点列表的 **取消**（安卓的列表没有这一项，按返回）。再点 **123**，长按 **返回** 锁住，点地球键。
- **预期**：点一下换到另一个输入法，露出来的是字母键盘；长按弹出选输入法的列表，取消后也是字母键盘，不是数字键盘。锁住的数字键盘不动，输入法照样换。
- **iOS**：`StickyPadHarnessTests.testTheSwitchesShowTheLettersOverNumbersOpenedByHand`（🌐 点、长按两行，数字框里不动）。
- **鸿蒙**：`KeySwipesHarness/switchesOverTheNumberPadShowTheLetters`（`act(lang)`、`heldLong` 两步）；布局导入那一步手工。

### KB-489 [P0] 打字时滑、长按出的字母和数字：先上屏首选，再打出它自己
- **前提**：B0（全拼，全键盘）。
- **操作**：打 `woyou`，上滑 E（3）；打 `woyou`，长按 E 选 `3`；打 `woyou`，长按 A 选 `B`；打 `xi`，上滑 Z（`'`）。换到 14 键、九键各打 `woyou`，上滑角标是数字的键。打 `woyou`，点 **123**，点 3。英文下打 `he`，上滑 E。
- **预期**：依次是「我有3」「我有3」「我有B」；上滑 Z 是首选后面跟着 `'`（分词用「分词」键）。14 键、九键也是首选加数字，不再选候选。123 上点的 3 照旧选第三个候选。英文是 `he3`。
- **JVM**：`PressAndRepeatHostTest.aDigitSwipedOrPickedGoesInAfterTheFirstCandidate`（真宿主）；14 键、九键 `GroupedKeyboardUatTest.aSwipeUpIsSentAsPicked`、`NineKeysHostUatTest.aSwipedDigitGoesInAfterTheFirst`；每种输入法 youmo-typist 的 `what_a_swipe_or_a_long_press_picks_is_no_code_of_any_methods`；滑出标点后的词照点按的排 `a_word_after_a_picked_mark_ranks_as_after_one_tapped`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testASwipeAsAnothersTapAndOneOfADigit`。**鸿蒙**：`KeySwipesHarness/aSwipeAsAnothersTapAndOneOfADigit`。

### KB-490 [P1] [共用] 乱序17：长按 i、n 直接打出，长按 U 进拆字
- **前提**：B0，双拼的方案选乱序17。
- **操作**：没在打字时、打了一半时各长按带 `i`、`n` 的键选出它们；没在打字时长按选 `U`。
- **预期**：`i`、`n` 直接上屏（打了一半时首选先上屏）；`U` 照旧进拆字。
- **JVM**：youmo-typist 的 `what_a_swipe_or_a_long_press_picks_is_no_code_of_any_methods`（乱序17那几行）；设备上不跑。

### KB-491 [P0] 「按键 z」：滑动、长按等于点一下那个键
- **前提**：B0，添加五笔（在 **设置 → 输入法 → 五笔** 开着 z 反查），用五笔。
- **操作**：打 `g`，上滑 X。清空，在 **设置 → 按键 → 按键字符和快捷键** 点 X，**上滑** 选 **按键**，更改里选 `z`，确定；回到输入框上滑 X，再打 `ni`。清空，拼音下打 `woyou`，把 Q 的长按列表加一格「按键 n」，长按 Q 选它。看九键那一页 2 键的上滑有没有「按键」。再把 `uat/fixtures/layouts/uat-wubi3.layout` 用在五笔上，看它那一页 X 键的上滑有没有「按键」。
- **预期**：没设时上滑 X 是首选加 `z`。设好以后上滑 X 进反查，`zni` 出「你」的编码。拼音的编码行变成 `wo you n`，框里没上屏。X 角上是小的 z。九键没有「按键」这一项，导入的字母布局有。
- **JVM**：`PressAndRepeatHostTest.aSwipeAsAnothersTapGoesOnWithWhatIsTyped`、`PressAndRepeatHostTest.aSwipeAsZLooksUpByPinyinInWubi`、`PopupOverridesLayoutTabTest.aLettersLayoutsOwnKeysMayBeAnothersTap`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testASwipeAsAnothersTapAndOneOfADigit`。**鸿蒙**：`KeySwipesHarness/aSwipeAsAnothersTapAndOneOfADigit`。

### KB-492 [P1] 重复上屏：再上屏一遍刚上屏的
- **前提**：B0；在 **按键字符和快捷键** 里把 Q 的下滑设成 **重复上屏**。
- **操作**：打 `womenquchifan` 分两段选完，点空格，Q 下滑。点一个表情，Q 下滑。用剪贴板贴一条，Q 下滑。用语音说一句，Q 下滑。打 `ni` 不选，Q 下滑。到密码框打 `abc`，再到普通框 Q 下滑。收起键盘再打开，Q 下滑。复制两行 `cd /`、`ls` 贴进普通框，不收键盘切到终端框，Q 下滑。
- **预期**：分两段选的整句一起重复，点的空格不算；表情、贴的（鸿蒙要先给剪贴板权限）、说的都重复一遍。打着 `ni` 时没有反应，编码还在。密码框里打的不记，普通框里重复的还是之前那一条。收起过键盘以后提示没有可以重复的内容。终端框、无痕时也不记。两行的到了终端什么都没打，键盘上方说「多行内容请用终端自己的粘贴（长按）」（鸿蒙、iPhone 认不出终端，照贴的办法打）。
- **JVM**：`PressAndRepeatHostTest.theLastWordIsTypedAgainAndNothingWhileTyping`、`PressAndRepeatHostTest.whatIsHiddenIsNotRepeatedAndPuttingAwayForgets`、`PressAndRepeatHostTest.aPasteIsRepeatedButNotAClipShownAsDots`、`PressAndRepeatHostTest.aTalkIsRepeatedWhole`、`PressAndRepeatHostTest.linesAreNotRepeatedIntoATerminal`；设备上不跑。；`.aPasteReadsTheClipboardOnlyWhereItIsKept`（密码框、无痕框里粘贴不另读剪贴板）
- **iOS**：`BoardsUatHarnessTests.testTheLastWordAgain`。**鸿蒙**：`KeySwipesHarness/theLastWordAgain`。

### KB-493 [P1] 光标上移、下移、左移、右移
- **前提**：B0；把 Q W E R 的下滑设成光标的左、右、上、下移。
- **操作**：在多行框打两行，各滑一次；在终端框再各滑一次；到有两个输入框的页面，在第二个框的最前滑左移、最后滑右移，工具栏和编辑面板的方向键也点；打 `ni` 不选，滑左移。
- **预期**：每滑一次光标走一格（上下走一行），到头不再动，焦点也不跳到另一个框（从不说自己有什么字的编辑框照发方向键）；终端里等于按方向键。打着字时先按输入法的规矩收好编码再移。
- **JVM**：`PressAndRepeatHostTest.theCursorMovesOneStepAndTheFirstCandidateGoesInBeforeItUnguarded`、`PressAndRepeatHostTest.atTheFieldsEdgeTheCursorsKeyIsNotSent`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testTheCursorAStepASwipe`；上移、下移按真正的换行走，自动折成的几行算一行。**鸿蒙**：`KeySwipesHarness/theCursorAStepASwipe`。

### KB-495 [P1] [共用] 布局缺码表要的键：检查和「用在…」说缺哪个键
- **前提**：B0，添加五笔、仓颉、二笔。
- **操作**：把 `uat/fixtures/layouts/uat-wubi3.layout` 的 `;`、`*` 两个键删掉再导入；点它 → **用在…** 勾 **五笔**、**仓颉**、**二笔**；用五笔、仓颉、二笔各打几个字。再把 C 键也删掉重新导入，看确认框和「用在…」。再给 Q 写上 `swipe-up="shortcut:press_u003b"` 重新导入一次原来那份。
- **预期**：第一次的确认框写着「缺 ;、,、. 键，二笔不能用」（这份没有逗号、句号键），不提 `*`；五笔、仓颉画这块布局、能打字（仓颉只是点不出万能键），「用在…」里「二笔」是灰的，写着缺哪几个键，二笔还是全键盘。删了 C 的写着「缺 C 键，码表不能用」，「用在…」里五个码表都是灰的，写着缺 C 键，勾不上。写在滑动上的不算有键。
- **JVM**：youmo-scene 的 `a_letters_board_is_told_which_key_of_which_table_it_lacks`、youmo-board 的 `a_layout_without_a_letter_of_every_table_lists_the_tables_greyed_with_why`、`CustomLayoutChoicesTest.aTableIsTypedOnALayoutWithEveryKeyOfItsCodes`；iPhone、鸿蒙的页面读同一份，由两边的 Rust 单元测试断言；设备上不跑。

### KB-496 [P1] [共用] 新的设置恢复到 0.8.0 再回来还在
- **前提**：0.8.0 和这一版各一台（或先后装）。
- **操作**：这一版里把 X 上滑设成「按键 z」、Q 下滑设成 **重复上屏**，导出备份；在 0.8.0 恢复，看 X、Q，再导出备份；回到这一版恢复。
- **预期**：0.8.0 里 X、Q 的这两个方向是默认的，别的键照旧；回到这一版后两项都在。在 0.8.0 里改过那个方向的，以那次改的为准。
- **JVM**：youmo-board 的 `a_version_that_knows_neither_gives_both_back_whole`（不认识的命令原样留着、写回去）；设备上不跑。

### KB-508 [P1] 选第二个候选、选第三个候选
- **前提**：B0；把 Q、W 的下滑设成 **选第二个候选**、**选第三个候选**，关掉 **打字时不触发编辑类滑动** 或不关各一次。
- **操作**：打 `ni`，Q 下滑；再打 `ni`，W 下滑。清空后 Q 下滑。选「你」出联想后 Q 下滑。用五笔打只剩一个候选的编码，Q 下滑。切英文打 `hel`，Q 下滑。英文下开快速输入，打一条的缩写，Q 下滑。
- **预期**：前两次上屏的是栏上第二、三个，快速输入也是第二个。其余都没有反应：什么也不上屏，编码、联想还在。开不开那个开关都一样。
- **JVM**：`ShortcutCommandsHostTest.theSecondAndThirdOfWhatIsTypedAlone`，youmo-board 的 `the_second_and_third_are_picked_of_what_is_typed_alone`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testCandidatesAndMethodsByCommand`。**鸿蒙**：`KeySwipesHarness/candidatesAndMethodsByCommand`。

### KB-509 [P1] 中英切换
- **前提**：B0，输入法里有拼音、五笔、英文；Q 下滑设成 **中英切换**。
- **操作**：切到五笔，Q 下滑两次。打 `gg` 不选，Q 下滑。在英文时强行停止再打开键盘，Q 下滑。去掉英文，Q 下滑。
- **预期**：到英文、再回到五笔（不是拼音），重开以后也是。打着字时和点 🌐 换过去一样处理。没有英文时不换，提示「没有添加英文，不能切换」。
- **JVM**：`ShortcutCommandsHostTest.englishAndBackToTheChineseOneLeft`、`openedAgainInEnglishTheOneLastUsed`，`RustHardwareKeysTest.openedAgainInEnglishTheChineseOneLastUsed`，youmo-typist 的 `chinese_and_english_switch_back_to_the_chinese_one_left`、`opened_again_chinese_is_the_one_last_used`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testCandidatesAndMethodsByCommand`。**鸿蒙**：`KeySwipesHarness/candidatesAndMethodsByCommand`。

### KB-510 [P1] 切到指定的输入法
- **前提**：B0，只有拼音、英文；Q 下滑设成 **切到五笔**，W 下滑设成 **切到英文**。
- **操作**：Q 下滑。添加五笔，Q 下滑两次。W 下滑。删掉五笔，Q 下滑。
- **预期**：没添加时不换，键盘上方提示「还没添加五笔，在设置的「输入法」里添加」。添加后换到五笔，第二次没有反应。删掉后又是那句提示，设置里那一格还是 **切到五笔**。
- **JVM**：`ShortcutCommandsHostTest.aNamedInputMethodAndOneNotAdded`，youmo-typist 的 `a_command_goes_to_each_input_method_there_is`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testCandidatesAndMethodsByCommand`。**鸿蒙**：`KeySwipesHarness/candidatesAndMethodsByCommand`。

### KB-511 [P1] 删除前一个词
- **前提**：B0；Q 下滑设成 **删除前一个词**，关掉 **打字时不触发编辑类滑动**。
- **操作**：依次在「我们去吃饭」「hello world 」「你好，」「好😀」「用iPhone」「a user_name」「me@site.com」后面 Q 下滑；再滑到框空，再滑一次。选中两个字，Q 下滑。打 `ni` 不选，Q 下滑。切英文打 `hel`，Q 下滑再恢复。表情搜索、剪贴板搜索里打几个字母，用 ⌫ 的滑动或宠物删、恢复。密码框、终端框里 Q 下滑。删过后滑 **恢复刚删除的**。
- **预期**：去掉「吃饭」、`world ` 连空格、「，」、「😀」、`iPhone`、`user_name`、`site.com`；空框里没有反应。选中的只删选中的。打着字时只清掉编码，框里不动；英文的 `hel` 删掉、恢复又回来。搜索里删和恢复的是搜索的字母，框里不动。密码框、终端里只删一个字符。恢复把删的放回来。
- **JVM**：`ShortcutCommandsHostTest.theWordBeforeGoesAndComesBack`、`anEnglishWordBeingTypedComesBack`、`aFieldThatTellsNoTextHasOneCharacterDeleted`，`PanelKeysUatTest.theWordBeforeInTheSearchIsItsQuery`，`ClipboardSearchUatTest.theWordBeforeInTheSearchIsItsQuery`，youmo-board 的 `a_chinese_word_goes_as_the_model_has_it_and_a_character_without_one`、`a_latin_word_a_number_a_mark_and_an_emoji_go_whole`、`a_line_break_goes_alone_and_the_start_of_the_field_gives_nothing`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testNewLineAndTheWordBefore`、`testTheWordBeforeInASearch`，`EditingHarnessTests.testAPasswordsDeletionsAreNotPutBack`。**鸿蒙**：`KeySwipesHarness/newLineAndTheWordBefore`、`KeySwipesHarness/theWordBeforeInASearch`、`KeySwipesHarness/aPasswordsDeletionsAreNotPutBack`。

### KB-512 [P0] 换行：从不发送
- **前提**：B0；Q 下滑设成 **换行**。
- **操作**：多行框里 Q 下滑；打 `ni` 不选再滑（关掉 **打字时不触发编辑类滑动**）。到回车是发送的聊天框、单行的搜索框、邮箱框各滑一次。表情搜索和剪贴板搜索里打几个字母，用宠物或 ⌫ 的滑动各换行一次。浏览器里开一个按回车就发送的网页聊天框（回车键上不写「发送」），打几个字，Q 下滑，再点回车；网页里单行的输入框、应用里单行的框也各滑一次。
- **预期**：多行框换一行；打着字时先上屏第一个候选再换行。聊天框里换行、不发送；单行框、邮箱框里不换、不搜索，提示「这个框不能换行」。两种搜索里什么也不发生：搜索的字母还在，输入框没有变。网页聊天框里也只换行，点回车才发送；网页的单行框里最多没有反应，不提交。安卓上发的是 Shift+回车：不分 Shift 的网页仍会发送，这是已知的。iPhone 上文字改变以后再找换行符来发送的 App 仍会发送，只写一行的发送框里多一个空格，也是已知的。
- **JVM**：`ShortcutCommandsHostTest.aNewLineIsNeverTheFieldsReturn`、`PanelKeysUatTest.aNewLineInTheSearchIsNobodys`、`ClipboardSearchUatTest.aNewLineInTheSearchIsNobodys`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testNewLineAndTheWordBefore`、`testHoldingReturnNeverSends`、`testTheWordBeforeInASearch`，网页里 `TypingUITests.testNewLineOnAPageThatSends`，应用里 `TypingUITests.testHeldReturnInAChat`。**鸿蒙**：`KeySwipesHarness/newLineAndTheWordBefore`、`KeySwipesHarness/theWordBeforeInASearch`。

### KB-513 [P1] 颜文字、剪贴板收藏
- **前提**：B0；Q、W 下滑设成 **颜文字**、**剪贴板收藏**。
- **操作**：Q 下滑；返回，W 下滑；关掉剪贴板再从工具栏打开。关掉 **剪贴板历史**，W 下滑。密码框里各滑一次。
- **预期**：表情面板停在颜文字；剪贴板停在 **收藏**。历史关掉时收藏照样能看。密码框里和工具栏的表情、剪贴板按钮一样。
- **JVM**：`ShortcutCommandsHostTest.kaomojiOpens`、`theFavoritesOpenWithAFreshCopyToo`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testPanelsAndSwitchesByCommand`、`testFavoritesByCommand`。**鸿蒙**：`KeySwipesHarness/panelsAndSwitchesByCommand`。

### KB-514 [P1] 单手模式、按键音、振动
- **前提**：B0；Q、W、E 下滑设成 **单手模式**、**按键音**、**振动**，按键音、振动是 **跟随系统**。
- **操作**：Q 下滑两次；分体时、悬浮时各滑一次 Q。W、E 各滑两次。
- **预期**：变成单手、再变回原来的（分体回到分体）；悬浮时不变，提示「悬浮键盘没有单手模式」。声音、振动从现在的样子换过去，提示现在是开还是关，设置里变成固定的开或关。
- **JVM**：`ShortcutCommandsHostTest.oneHandedAndTheFeedbacksAreTheBarsButtons`；设备上不跑。
- **iOS**：`BoardsUatHarnessTests.testPanelsAndSwitchesByCommand`。**鸿蒙**：`KeySwipesHarness/panelsAndSwitchesByCommand`。

### KB-515 [P0] [共用] 0.8.1 的命令到了 0.8.0
- **前提**：0.8.0 和这一版各一台（或先后装）。
- **操作**：这一版里给 Q、宠物的点一下、滚动列各设一个 KB-508 到 KB-514 的命令，导出；0.8.0 里恢复、滑 Q、点宠物，再导出；回到这一版恢复。再把 0.8.0 的备份恢复到这一版。
- **预期**：0.8.0 里不崩溃，也不当成别的命令：没有反应。回到这一版后都在。0.8.0 的备份照常恢复。
- **JVM**：youmo-board 的 `a_command_not_known_does_nothing_and_goes_back_whole`；设备上不跑。

### KB-481 [P0] iOS、鸿蒙：打到一半放进别的字，先上屏第一个候选
- **前提**：B0，iOS 或鸿蒙；拼音全键盘，点「普通」框。
- **操作**：打 ni，点 **符**，在「图形」里点「★」；打 ni，打开表情面板点一个表情，再打 ni 点一个颜文字；打 ni，用剪贴板面板贴一条，再打 ni 点 **粘贴**；打 ni，点 **123**，点左边一列的「+」；打 ni，点 **123**，点 2。拼音九键、双拼、五笔、仓颉、笔画各打一点再点「★」。切到英文打 th，点「★」；清空，再打 th，点 **123**，点 2。换到邮箱框打 baidu，点「★」；再打 zhang，点 **123**，点 1，回到字母点 `_`。英文下打开快速输入，打一条的缩写，点「★」。
- **预期**：每次都是第一个候选先上屏，符号、表情、贴的字接在它后面（「你★」），栏上不留打的字；123 上点 2 是选第二个候选。英文是「th★」，接着那次是「th2」（英文全键盘打的词，数字不选候选）；邮箱框里是「baidu★」，不是「百度★」，接着是「zhang1_」，1 不选候选。快速输入的是那一条内容接「★」。
- **iOS**：`PendingInputHarnessTests`（各输入法的符号、表情、颜文字、数字键盘、键上的文字、粘贴和剪贴板、快速输入打到一半（中英文下）、邮箱框（数字和符号原样、分隔号还是分隔号）、光标移开以后）；英文 th 后点 **123**、2 见其中的 testTheNumberPadWithAWordHalfTyped。
- **鸿蒙**：harness/Boards.test.ets 的 aDigitOnThePadPicksWithAWordHalfTyped（数字选词、符号接在首选后面、邮箱框里数字原样打出、英文 th 后的 2）；其余在设备上走一遍。

### KB-482 [P1] iOS：滑动列里的命令、带冒号的几个字和原样的标点
- **前提**：B0，iOS；**按键字符和快捷键 → 滑动列** 里，九键改成 `.`、`!`（标 **不转中文标点**）、`https://`、命令 **粘贴**；数字键盘改成 `%`、命令 **粘贴**、`https://`、命令 **剪切**、命令 **打开 ⋯ 面板**；复制好一段字。
- **操作**：拼音九键没打字时，从上到下点左边一列；点 **123**，再从上到下点。旁白读一遍命令那几项。换到密码框（用显示密码的，键盘还是我们的），选中字，点 **剪切**。
- **预期**：九键打出「。」「!」（半角）「https://」和复制的字；数字键盘打出 `%`、复制的字、`https://`，命令画成图标、旁白读命令名；⋯ 面板打开。密码框里 **剪切** 什么都不做。
- **iOS**：`ColumnListsHarnessTests`；命令的图标看图、旁白手工。

### KB-518 [P1] iOS、鸿蒙：打着拼音时滑「收起键盘」「切键盘」，先上屏首选
- **前提**：iPhone 或鸿蒙，拼音 26 键；w 的上滑设成 **收起键盘**，q 的上滑设成 **切键盘**，两指上滑设成 **收起键盘**。
- **操作**：打 ni，上滑 w；点框，两指上滑；点框，打 ni，上滑 q，点 **九键**；换回 **全键盘**，打 ni，上滑 q，点 **取消**。
- **预期**：上滑 w：「你」上屏，键盘收起，再打开时编码行是空的；没打字时两指上滑只收起键盘。上滑 q：先上屏「你」，再出键盘列表，选了、取消了都不多不少。
- **iOS**：TypingHarnessTests.testHideKeyboardOverTypedText、testChooseKeyboardSwipeOverTypedText；XCUITest testTheWordIsInBeforeTheKeyboardGoes（字真的进了 App 的框）。
- **鸿蒙**：`KeyboardActs/goingAwayPutsTheFirstCandidateIn`。

### KB-453 [P0] 两个拇指快打不误认成两指手势，也不吞键
- **前提**：B0，点「普通」框；**在键上划** 分别选关、笔画筛选、滑行输入各试一轮。
- **操作**：两个拇指交替快打（前一个还没抬，后一个已经落下），打一段英文和一段拼音。
- **预期**：每个键都按顺序打出，没有一次收起键盘、切筛选方式或开 ⋯ 面板；打字不变慢。
- **JVM**：`TwoFingerUatTest.twoThumbsTypingTypeBothKeysInTurn`；Rust `board/tests/two_finger_typing.rs`（ime-eval 英文和拼音聊天文本模拟两拇指快打、乱打，各 15 万多键，三种 **在键上划**，0 次误认）、`replay` 的 `no_two_finger_swipe_is_read_in_the_board_scripts`（parity 录下的 632 次第二指落下，0 次误认）。
- **iOS**：`TypingHarnessTests.testOverlappingTaps`。**鸿蒙**：`KeySwipesHarness/twoThumbsTypingTypeBothKeysInTurn`。

### KB-454 [P2] 键上滑动的快捷命令：一声…四声、切换笔画/声调筛选
- **前提**：B0，拼音全键盘；**按键字符和快捷键** 里 q 的下滑设成 **二声**（键上画 ˊ），p 的下滑设成 **切换笔画/声调筛选**；**在键上划** 关。
- **操作**：打 zhong；下滑 q；下滑 p。
- **预期**：下滑 q 编码行多出 ˊ，候选按二声筛；下滑 p 提示条说「声调筛选」，筛选方式换成声调（展开候选底栏的 **调/笔** 跟着变）。
- **JVM**：`TwoFingerUatTest.aKeysSwipeFiltersByAToneOrFlipsTheFilter`。

### KB-470 [P1] 回车键直接发送：回车本来换行的聊天框里点回车发送，长按换行
- **前提**：B0，安卓或鸿蒙；设置 → 通用输入 → **回车键直接发送** 打开；鸿蒙的测试页没有报成微信、QQ 的框，看下面的自动测试和真机。安卓用测试台 `chat` 页的 `chat_lines_send`（声明了发送、回车换行，像系统短信）和 `chat_lines_key`（没声明动作，只认实体键盘的回车发送），`types` 页的 `multiline`（普通多行框）。
- **操作**：在 `chat_lines_send` 打「你好」，看回车键，点回车；再打几个字，长按回车不挪松开；打 ni 不上屏，点回车，再点回车。到 `chat_lines_key` 照做一遍。到 `multiline` 打字点回车。把设置关掉，回到 `chat_lines_send` 和 `chat_lines_key` 点回车。
- **预期**：`chat_lines_send` 的回车键显示发送图标（读屏读「发送」）；`chat_lines_key` 的回车键还是回车箭头（发的是实体键盘的回车，应用认不认看不出来）。两个框点回车都发出去、框清空、没有换行（`chat_lines_send` 记 `action` actionId=4，`chat_lines_key` 记 `send`）；长按松开只换行、不发送；打着 ni 时第一下回车把「ni」原样上屏、不发送，第二下才发送。`multiline` 回车键还是回车箭头，点了换行。设置关掉后两个聊天框里回车键是回车箭头，点了换行（和以前一样）。
- **真机才能测**：QQ（设置 → 通用 → 聊天 →「回车键发送消息」关着）的聊天框：回车键是「发送」，点回车发出一次、框清空，长按换行，接着点回车两行一起发出；QQ 里别的多行框（空间说说、收藏笔记）回车键是回车箭头。QQ 那项开着时，点回车也只发一次。微信、Telegram（没开它们自己的回车发送）的聊天框：和 QQ 的一样，回车键是「发送」，点回车发出一次，长按换行，接着点回车两行一起发出；框空着时点回车什么也不发生。微信的朋友圈、朋友圈评论、收藏笔记，Telegram 选图片时的说明、个人简介、频道简介：回车键是回车箭头，点回车换行、不发出任何东西。TIM、QQ HD、别的 Telegram 客户端没试过，不在名单里。
  - 2026-12-18 模拟器（Android 16，feat/enter-sends 998f76d95 的调试包，导入文字包 v3；那一版 `chat_lines_key` 的回车键也显示发送图标，后来改成回车箭头，这一点由 JVM 断言）：开着时两个聊天框打 nihao 时回车键是回车箭头，第一下回车上屏「nihao」，第二下发出、框清空（`chat_lines_send` 记 actionId=4，`chat_lines_key` 记 `send`「nihao」）；长按回车松开是换行（Shift+回车），接着点回车把两行一起发出。关着时两个框点回车都是换行、回车键是回车箭头。
  - 2026-12-21 真机（Android 11，QQ 9.3.75，0.7.3-423-g46371d8c2 的调试包，全键盘，QQ 的「我的电脑」）：QQ 的「回车键发送消息」关着时，回车键是「发送」；打着 shurufaceshi 没选字时键是回车箭头，回车只上屏字母、不发送；长按换行，接着点回车两行一次发出、框清空。QQ 那项开着时点回车只发一次。空间说说的框回车键是回车箭头（没打字、没点回车）；收藏笔记的框只读了它的声明（不带「不要建议」），没看键。评论框没试。
  - 2026-12-21 真机（三星，Android 17，微信 8.0.80、Telegram 13.4.6；探测用的包，直接执行发送这个动作，不是带这条规则的包，所以回车键显示什么、长按换行没在这两个应用里看）：两个聊天框里，回车键（KEYCODE_ENTER）只换行，发送动作（IME_ACTION_SEND）把一行、两行的字都发出去，框空着时什么也不做，框自己的动作（完成）什么也不做。别的框只读了声明，没打字、没发出任何东西。读到的 inputType / imeOptions / contentMimeTypes 个数：微信聊天 0x224001 / 0x40000006 / 3，发朋友圈、朋友圈评论 0x224001 / 0x40000006 / 0，收藏笔记 0x2c001 / 0x2000001；Telegram 聊天 0x224001 / 0x50000006 / 5，选图片时的说明 0x224001 / 0x50000006 / 0，打开图片以后的另一个框（没认出是哪个；按规则也当聊天框，回车键会是「发送」）0x224001 / 0x54000006 / 5，个人简介 0x2ac001 / 0x44000006 / 0，新频道的简介 0x22c001 / 0x44000006 / 0。没试：Telegram 自己的回车发送开着时，群和频道的框，别的 Telegram 客户端。
- **JVM**：`KeyboardUatTest.enterSendsInAChatWhoseReturnIsANewLine`、`ChatReturnUatTest`、`ReturnKeyDescriptionTest.enterSendsShowsSendOnlyInAChat`、`enterSendsShowsSendInWeChatsAndTelegramsBoxesThatTakeContent`、youmo-board `field::tests::return_sends_only_in_a_chat_whose_return_is_a_new_line`、`return_sends_by_action_in_qqs_chat_box_alone`、`return_sends_by_action_in_wechats_and_telegrams_boxes_that_take_content`；设备上没有登记脚本，上面的记录是手工在模拟器上看的。
- **鸿蒙自动**：`harness/Typing.test.ets` 的 `returnSendsInAKnownChatAndHeldBreaksTheLine`、Rust `newline::tests::return_sends_only_in_a_known_chat_box`。
- **鸿蒙真机才能测**：微信、QQ 的聊天框：回车键是「发送」，点回车发出一次、框清空，长按换行、不发送；朋友圈、空间说说、收藏笔记里是回车箭头，点了换行。聊天框怎么认（应用名，框没有提示文字）是按推测写的，没在真机上读过：不发送时，先看编辑器信息检查器里这个框的包名、提示文字和回车键类型。

### KB-388 [P1] 鸿蒙：浏览器地址栏、网址框、邮箱框里拼音和双拼照样打中文
- **前提**：B0，鸿蒙；输入法里加上双拼。
- **操作**：在网址框（回车是「前往」）里打 nihao 空格；到邮箱框打 women 空格；回网址框，点 中/英 切到英文打 helo 空格，再点 中/英 切到双拼打 w o m f 空格（women，自然码和小鹤一样）。
- **预期**：网址框里是「你好helo 我们」，邮箱框里是「我们」：拼音、双拼在网址、邮箱框里和普通框一样出候选、上屏汉字（同安卓）；英文在这两种框里按键直接上屏，不提示单词、不改。（0.7.3 鸿蒙版把网址、邮箱框当纯输入框，拼音、双拼都只打出字母，点 中/英 也换不过来；网页里 `type=url` 的搜索框和有的浏览器地址栏就是网址框。）
- **鸿蒙**：`harmony/tools/harness.sh` 的 FieldHarness.addressFieldsTypeChinese；系统浏览器搜索栏在模拟器上截图看过。真的 ArkUI 邮箱框（`InputType.Email`）自己滤掉汉字，键盘在那里先用英文，见 KB-386。

### KB-382 [P1] 鸿蒙：应用自己改写文字的框里打拼音、双拼、五笔、笔画
- **前提**：B0，鸿蒙；输入法里加上双拼、五笔、笔画；输入测试台。
- **操作**：用拼音（nihao）、双拼（n i h c，自然码）、五笔（w q v b）、笔画（丿丨丿乛丨丿丶）各打一遍再点空格，框依次是「输入类型」页的 text、url、user_name，「长度和过滤」页的 han_only（只许汉字）、max10，「应用行为」页的 upper（应用转大写）、address（地址栏补全）、settext_echo（每次设回同样文字），「聊天」页的 chat_clear，「回车动作」页的 ime_search。
- **预期**：每个框都出候选、码行不进框，空格后框里是首选（拼音、双拼、五笔「你好」，笔画「你」；五笔 wqvb 的「您好」在它后面，三码以上的重码按前文排）；han_only 不吃掉码行里的字母，upper 的改写不冲掉码行。
- **鸿蒙**：email 框（`InputType.Email`）例外：ArkUI 只收字母、数字和 `@ . _ - +` 一类，汉字框自己丢掉（键盘以为上屏了，接着出联想），所以键盘在这种框里先用英文（KB-386）；网页里的 email 框收汉字。

### KB-383 [P1] 鸿蒙：地址栏补全选中补上的部分，接着打的字替换选区
- **前提**：B0-英文，鸿蒙；输入测试台「应用行为」页的 address 框（打的字是 www.baidu.com、www.bilibili.com 的开头就补全，补上的部分选中）。
- **操作**：依次点 w w w . b（网址键盘上的 `.`），再点 i，再点 ⌫。
- **预期**：每个字后框里是补全的网址，选中补上的部分；点 i 后是「www.bilibili.com」（键替换了选区）；⌫ 删掉选区，框里是「www.bi」。

### KB-384 [P1] 鸿蒙：网页里各种框打中文、回车
- **前提**：B0，鸿蒙；输入测试台「网页」页（Web 组件）。
- **操作**：在 w_text、w_url、w_email、w_search、w_textarea、w_editable（contenteditable）、w_rewrite（JS 转大写）里打 nihao 空格；在 w_rewrite 切英文打 abc；在 w_form_input 打 nihao 空格、回车，打 women、回车，再回车；在 w_search 打 nihao 空格、回车；点 w_number。
- **预期**：每个框里「你好」（拼音在码行，网页只收上屏的字）；w_rewrite 是「你好ABC」；表单先提交「你好」并清空，women 那次回车只上屏 `women`，再回车提交「women」；w_search 回车网页收到 Enter；w_number 出数字键盘。

### KB-385 [P1] 鸿蒙：应用自己画的框（像终端）用 InputMethodController 叫键盘
- **前提**：B0，鸿蒙；输入测试台「自绘框」页。
- **操作**：点 terminal；打 nihao 空格；点 ⌫；点回车。
- **预期**：键盘出来；应用收到 `insertText`「你好」、`deleteLeft` 后是「你」、回车是 `sendFunctionKey`。

### KB-386 [P1] 鸿蒙：App 自己的邮箱框先用英文，中/英 能切回中文；网页的邮箱框不变
- **前提**：B0，鸿蒙；输入法里有英文；输入测试台。
- **操作**：在「输入类型」页的 email 框（ArkUI `InputType.Email`）打 ab；点 中/英，打 nihao 空格；到「网页」页的 w_email 打 nihao 空格；再回 email 框，然后点 text 框。再在 text 框打 wang（不选字），直接点 email 框。
- **预期**：email 框一进去就是英文键盘，ab 直接上屏；点 中/英 后是拼音，出候选（这种框自己丢掉汉字，框里只剩 ab）；网页的 w_email 不变，还是拼音、收到「你好」；再进 email 框又是英文，离开到 text 框回到拼音。（ArkUI 的邮箱框只收字母、数字和 `@ . _ - +`，以前拼音照常出候选，选了框里却没字；网页的框不告诉键盘它属于哪个 ability，靠这个分开。）打了一半的 wang 丢掉：text 框和 email 框里都没有它，email 框是英文键盘。
- **鸿蒙**：`harmony/tools/harness.sh` 的 FieldHarness.arkUiEmailStartsInEnglish、halfTypedThenAnEmailFieldIsDropped；测试台的 email 框在模拟器上截图看过。

### KB-387 [P1] 鸿蒙：网址、邮箱框里拼音打到一半，数字和符号键原样上屏
- **前提**：B0，鸿蒙；输入法里加上双拼、五笔、笔画；输入测试台。
- **操作**：在「网页」页的 w_email 打 zhang，长按选 `_`，打 san，上滑 e 打 3；到网址框打 a，长按选 `?`，打 q，在符号面板的数字键盘点 `=`，打 ni，长按 q 打 1；再到普通文字框打 nihao，长按选 `_`。清空邮箱框，双拼（小鹤）打 nihc，点 `;`；方案改成微软，清空邮箱框，打 x，点 `;`。清空网址框，切到五笔打 gg，再打 -；清空，切到笔画打 一丨，再打 -；清空，再打 一丨，点 *。再到 **设置 → 输入法** 里加上二笔和仓颉，在网址框切到二笔打 s，点 ;；清空切到仓颉打 a，点 *；清空切到五笔打 gg，再打 1。切回二笔，到设置里把五笔版本换成另一版，回到网址框（不切输入法）打 s，点 ;。
- **预期**：邮箱框里是「zhang_san3」，网址框里是「a?q=ni1」：除字母和空格以外的键，先把打到一半的拼音按字母原样上屏，自己也原样（半角）上屏，数字不选候选，`_` 不变成「——」，`?` `=` 不变全角（同安卓的 RustKeyRules.typesAsIs）。普通框不变，是「你好——」。双拼的 `;`：小鹤里它不是编码，框里是「nihc;」；微软里它打 ing，x 后面接着组字，候选照出、框里还没字。（以前只有 `/ @ . *` 这样做。）五笔框里是「gg-」，笔画是「一丨-」（码表只认它自己的键）；笔画的 * 还是通配，框里没字、候选照出。二笔的 ; 和仓颉的 * 是它们自己的键：框里没字、编码接着打；五笔框里是「gg1」。改过设置后二笔的 ; 照样接着打，框里不是「s;」。
- **鸿蒙**：`harmony/tools/harness.sh` 的 FieldHarness.addressFieldsTypeMarksAndDigitsAsTheyAre、addressFieldsSemicolonByScheme、addressFieldsMsSemicolonTypes、addressFieldsTablesMarks、addressFieldsTablesMarksAfterASettingChanged。

### KB-522 [P1] 长按 ⇧ 锁定大写
- **前提**：B0（全拼，全键盘），没在打字。
- **操作**：按住 ⇧ 半秒再松开；点 q w；再按住 ⇧ 半秒松开，看字母键。
- **预期**：和双击一样锁定大写：框里是「QW」，打完还锁着；再长按就解开，字母变回小写。正在打拼音时这个键是分词，长按不锁定。
- **JVM**：`SceneTouchTest.shiftHeldLocks`（按住锁定、打一个字母还锁着、再按住解开）。
- **iOS**：KeysUatHarnessTests.testShiftHeldLocksCapitals。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `BoardsHarness.aShiftHeldLocksCapitals`。

### KB-523 [P1] 导入的布局里写明上屏的键照原样打，只在完整数字键盘出现的键看得见
- **前提**：导入一套布局：全键盘有一个 `commit:;` 的键；数字键盘有一个写着 `pad=full` 的键。打拼音。
- **操作**：点那个键；点 ⇧，再点那个键，看字母键；打开数字键盘。
- **预期**：打出「;」，不变成「；」；⇧ 点一下的大写随它用掉，字母变回小写。数字键盘上看得见 `pad=full` 的键。
- **iOS**：KeysUatHarnessTests.testAUsersLayoutsKeys。

### KB-519 [P1] 鸿蒙：没选中时复制、剪切对整个输入框做
- **前提**：B0，鸿蒙；**按键字符和快捷键** 里 c 下滑是 **复制**、x 下滑是 **剪切**（默认）；测试页的多行框、网页里的多行框各做一遍。
- **操作**：打「今天开会」，光标挪到「今」后面，在 c 上往下划，马上打一个「，」；选中「开会」再在 c 上往下划；在 x 上往下划；框空了再在 c、x 上各往下划一次。密码框里打 abcd，在 c、x 上各往下划一次，再打 e。
- **预期**：第一次复制了整框，提示「已复制」，「，」写在「今」后面，别的字都在；选中时只复制「开会」，之后没有选区；剪切后框空了，不提示。空框里提示「没有内容可以复制」「没有内容可以剪切」，剪贴板不变。密码框里不提示，框里的字都在，剪贴板和剪贴板面板里没有 abcd。
- **读不到的框**：不把框里的文字给输入法的应用，网页的框里有图片，或光标一边的字太多（模拟器上三万字行，十万字不行）：提示「没有复制上」「没有剪切，字都还在」，框里不变。
- **自动**：`harness/Typing.test.ets` 的 `withNothingSelectedTheWholeFieldIsCopiedOrCut`、`whateverComesAfterACopyOrCutTheTextIsInTheFieldOrOnThePasteboard`、`aCopyAskedForBeforeTheFieldTellsWhatWasTypedTakesItAll`；Rust `clears::tests::a_whole_field_is_taken_only_as_it_is_known`。

### KB-520 [P1] iPhone：没选中时复制、剪切对整个输入框做
- **前提**：B0，iPhone，开了「允许完全访问」；c 下滑是 **复制**、x 下滑是 **剪切**（默认）；备忘录、Safari 网页里的多行框各做一遍。
- **操作**：打三段字，每段两三句，带一个表情；光标点到中间，在 c 上往下划；在 x 上往下划，马上打 `ni`；长按框粘贴。框空了再在 c、x 上各往下划一次。关掉「允许完全访问」，再在 x 上往下划。
- **预期**：复制后提示「已复制」，光标还在原处，字都在；剪切后框空了，提示「已剪切」，`ni` 在栏上；粘贴出来是全文，一个字不少。空框里提示「没有内容可以复制」「没有内容可以剪切」。没开完全访问时提示要打开，字都在。
- **读不全的**：两秒读不完的长文、带图片的、连着空两行以上的：提示「没有复制上」「没有剪切，字都还在」，框里不变。密码框里什么也不做。
- **自动**：`EditingHarnessTests` 的 `testTheWholeFieldIsTaken`、`testNoTextIsLostInAnyOrder`（点按、移光标、打字、剪切的随机先后，应用答得早或晚）；`FieldGesturesTests`；Rust `field_walk` 的测试；真的输入框 `ProxySmokeUITests.testWholeField`。

### KB-471 [P2] 工具栏一个按钮都显示不了时，横扫候选栏不打开空工具栏
- **前提**：B0，拼音全键盘；**设置 → 按键 → 工具栏按钮** 里「展开后」的都放回面板。
- **操作**：没打字时看栏最左边的键；在空的候选栏上左右各横扫一次。复制一段字，回到输入框，剪贴板提示出来时在它上面横扫一次。再回设置把 **剪贴板** 放到「展开后」，回到输入框。
- **预期**：最左边是 ⋯；横扫后栏不变，没有变成空的一条；有剪贴板提示时横扫，提示还在。放上剪贴板后，工具栏没有自己打开，最左边是菜单键。
- **Rust**：`idle_bar.rs` 的 `a_swipe_where_the_toolbar_has_nothing_to_show_opens_none_then_or_later`；设备上手工跑。

### KB-530 [P2] 鸿蒙：长按延迟也管候选、滑动列、剪贴板、工具栏和表情
- **前提**：B0，鸿蒙，**长按延迟** 选「短」（0.2 秒）。
- **操作**：打 ni，按住第一个候选约 0.35 秒松手。改成「长」（0.45 秒），再同样按一次。
- **预期**：「短」时弹出菜单；「长」时没有菜单，上屏那个候选。
- **鸿蒙**：`harmony/tools/harness.sh` 的 PanelsHarness.theLongPressDelayIsEveryonesAtTheNextField。

### KB-531 [P2] 鸿蒙、iPhone：滑动弹出的菜单照主题画图标；键上设了长字，气泡不比键盘宽；「无边框」留着空格和回车
- **前提**：B0，鸿蒙或 iPhone；A 的上滑设成一段 60 个字的文字。
- **操作**：在 A 上上滑停住，看气泡；在空格上上滑停住，看弹出的一排；**按键边框** 选「无边框」，看自带主题和一个 4.0 主题包。
- **预期**：气泡最多约五个字宽，字缩小、放不下的用省略号；空格上弹出全选、剪切、复制、粘贴、撤销五个图标（iPhone 只有剪切、复制、粘贴），用不了的变淡；自带主题的空格是一条、回车是个圆，主题包的键都没有键面。
- **Rust**：board `a_long_words_bubble_is_no_wider_than_five_characters_or_the_key`、`every_edit_cell_has_an_icon_the_app_draws_and_a_method_its_name`；scene `no_border_told_by_the_key_style_alone_is_drawn_as_androids`。
- **鸿蒙**：harness `KeyboardActs/aLongBubbleFitsAndTheMenuIsIcons`。
- **iPhone**：`ThemeBoardsHarnessTests` 的 `testALongWordsBubbleIsNoWiderThanTheKeyboard`、`testTheEditMenuIsTheThemes`。

### KB-540 [P1] 看得见的地方没有变量时，键盘不定时醒来
- **前提**：B0，全键盘；w 的下滑设成文字「$minute」、不勾 **使用变量**。再设一次，勾上。
- **操作**：两次都开着键盘放 10 分钟；勾上那次再收起键盘放 10 分钟。
- **预期**：不勾时一次也不醒，也没有等着的定时器；勾上时一分钟醒一次，收起后不醒，再打开键角就是现在的分钟。
- **JVM**：`VariablesKeptCurrentUatTest.noTimerWithoutAVariableInSight`、`.oneOfMinutesWakesOnceAMinuteWhileSeen`；Rust `live_texts.rs` 的 `no_timer_without_a_variable_in_sight`、`board/tests/live_variables.rs` 的 `the_keys_are_current_by_what_their_marks_show_and_no_more`。
- **鸿蒙**：harness `VariablesHarness/noTimerWithoutAVariableInSight`。
- **iOS**：harness 测试 testNoTimerWithoutAVariableInSight。

### KB-541 [P1] 键角的时间自己走，只重画那一个键
- **前提**：B0，全键盘；w 的上滑设成文字 `$second`，勾 **使用变量**；e 的上滑设成文字「晚安」。
- **操作**：开着键盘不动，看 w 的键角几秒；上滑 w。
- **预期**：键角每秒换成新的，不闪，别的键不动；打出的是滑的那一刻的秒数。读屏不念变化，摸到 w 时念当时的值。
- **JVM**：`VariablesKeptCurrentUatTest.theCornerGoesOnWithTheSecond`；Rust `only_those_of_another_text_draw_again`、`a_corner_says_the_new_second_and_the_key_types_it`。
- **鸿蒙**：harness `VariablesHarness/onlyTheKeyOfVariablesIsDrawnAgain`。
- **iOS**：harness 测试 testOnlyTheKeyOfVariablesIsDrawnAgain。

### KB-542 [P1] 手指下的时间变了，选中的还是那一项
- **前提**：B0；q 的长按列表第一项是用变量的 `$minute:$second`；**滑动列 → 九键** 第一项也是它。
- **操作**：长按 q，手指停在第一项上过两秒，松手；再长按 q，滑到铅笔上过一秒，往下滑出键过一秒，滑回来松手。九键没打字时，按住左列第一项过一秒，松手。
- **预期**：气泡和列里的时间每秒换，项的位置、大小、次序都不变；铅笔一直选中着，滑出键时没有一个亮着，时间照样换；打出的是松手那一刻的时间。
- **JVM**：`VariablesKeptCurrentUatTest.aPopupsItemTurnsUnderTheFinger`、`.aListOfVariablesTurnsUnderItsPencil`、`.aColumnsItemTurnsUnderTheFinger`；Rust `a_columns_item_types_what_it_says_in_every_column`。
- **iOS**：harness 测试 testAPopupsItemTurnsWhereItIsAndTypesTheMoments、testAColumnsItemTurnsUnderAFinger。
- **鸿蒙**：harness `VariablesHarness/aPopupsItemTurnsUnderTheFinger`、`/aListOfVariablesTurnsUnderItsPencil`；滑动列手工照做。

### KB-550 [P1] 长按弹出的字上面有铅笔，滑上去松手打开这个键的编辑
- **前提**：B0，拼音全键盘。
- **操作**：
  1. 按住 `q`，不动，松手；
  2. 按住 `q`，往上滑半个键高，再滑到铅笔亮起来，再滑回来一点，松手；
  3. 打 `ni`，按住 `q`，往上滑到铅笔，松手；看完按返回回到输入框；
  4. 按住最上一行的 `p`、`a`，再换九键按住 `2`；按住回车、按住空格；
  5. 单手、悬浮、分体、横屏各按住一个键；键盘在很矮的窗口里时按住最上一行的键。
- **预期**：
  1. 弹出的字上面有半行高的一条，中间一支铅笔；打出 `1`；
  2. 手指从 `q` 往上滑换一行字的一倍半远（不用滑到铅笔上）时铅笔变成选中的颜色、振一下，字都不亮了；滑回来字又亮，松手打出 `1`；
  3. 打开 App 的 **按键字符和快捷键**，`q` 的编辑框已经开着；`q` 没有打出来，`ni` 和从键盘打开别的设置页时一样；
  4. `p`、`a`、`2` 都有；回车和空格的菜单没有；
  5. 都有，不超出键盘能画的地方；上面放不下时没有铅笔，字还是原来的位置。
- **JVM**：KeyListPencilTest.aKeyOverTheListOpensItsEditor、letGoWhereItOpenedTheFirstIsTyped、whatHasNoListOfItsOwnHasNoPencil；PopupOverridesFragmentTest.thePencilsKeyIsOpenOnce
- **Rust**：`popup_open.rs` 的 `the_pencil_is_a_row_and_a_half_over_the_top_one_wherever_across`、`over_two_rows_the_second_comes_before_the_pencil`；`edited_from_the_keyboard.rs`
- **鸿蒙**：`harmony/tools/harness.sh` 的 KeysHarness.thePencilOverAListOpensItsEditor。

### KB-551 [P1] 长按弹出后往下滑出这个键：不选但还开着，滑回来接着选

- **前提**：B0，拼音全键盘。
- **操作**：
  1. 按住 `q` 弹出字后，往下滑出这个键，松手；
  2. 同上往下滑出，再滑回 `q` 上，松手；
  3. 逗号键照 1、2 各做一次；
  4. 设成下滑弹编辑菜单的键，下滑弹出菜单后往上滑回键上，松手；再来一次，滑回键上后再往下滑，松手。
- **预期**：
  1. 滑出去时弹出的字还在、没有一个亮着、不振动；松手什么也不打，弹出的字收起；
  2. 滑回来又亮起 `1`，轻振一下，松手打出 `1`；
  3. 和 `q` 一样；
  4. 滑回键上时菜单还在、没有一项亮着，松手什么也不做；再往下滑又亮起，松手是亮着的那一项。
- **JVM**：`KeyListPencilTest.offTheKeyTheListStaysAndTheLiftTypesNothing`、`KeyListPencilTest.anEmojisTonesLeftTypeNoEmoji`、`PopupKeyboardUiTest.backUpOnTheKeyPicksAgainFeltOnce`、`PopupMenuUiTest.aFixedMenuOpenedDownCancelsBackUpOnTheKeyNotGoingOnDown`；设备上不跑。
- **iOS**：KeysUatHarnessTests.testOffTheHeldKeyNothingIsPickedAndBackOnItPicksAgain（进程内，手指由测试给）。
- **鸿蒙**：KeysHarness.offTheHeldKeyNothingIsPickedAndBackOnItPicksAgain（同上）。

### KB-552 [P1] 「按键字符和快捷键」每张键盘卡都点得开
- **前提**：B0，启用拼音、双拼、笔画、英文。
- **操作**：打开 **按键 → 按键字符和快捷键**，把上面的卡从头到尾各点一下，包括 **滑动列** 和 **宠物**；停在 **宠物** 上转一下屏。
- **预期**：每张都选中、下面换成它的内容，不闪退（0.8.1 测试包 1 点 **滑动列**、**宠物** 会闪退）；转屏后还是 **宠物**。
- **JVM**：PopupOverridesLayoutTabTest.everyCardOfThePageOpensWithInputMethodsOn
