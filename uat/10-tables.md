# 10 码表：五笔、二笔、仓颉、自然码、五笔拼音；笔画

区域代号 `TBL`。前提里的 **B0-五笔**（其他码表同理）：B0，然后在设置的 **输入法** 里添加"五笔"，回测试页点「普通文本」框，点地球键直到空格键上写着"五笔"。

### TBL-01 [P0] 五笔一级简码
- **前提**：B0-五笔。
- **操作**：点 q，点空格；再点 w，点空格。
- **预期**：框里是「我人」。
- **JVM**：`OtherInputMethodsUatTest.wubiFirstLevelShortCodes`（:lib:ime-eval:uatTest，真数据）；设备上留作冒烟（看胶水）。

### TBL-02 [P0] 五笔打满四码只有一个字时直接上屏
- **前提**：B0-五笔。
- **操作**：点 f t j b（「都」的全码，码表里只有这一个字）。
- **预期**：第四码后「都」直接上屏，不用按空格。
- **JVM**：`OtherInputMethodsUatTest.wubiFourCodesWithOneCharacterCommitIt`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### TBL-03 [P1] 满码后再打一个键，自动上屏第一个
- **前提**：B0-五笔。
- **操作**：点 w q i y（满四码，候选是「你」「仰泳」），再点 w；再点 q 和空格。
- **预期**：点第五个键 w 时第一个候选「你」自动上屏，w 开始新的编码；最后框里是「你你」。
- **JVM**：`TablesUatTest.fullCodeThenAnotherKeyCommitsTheFirst`（:lib:ime-eval:uatTest，真数据）（wqiy 后再点 w：「你」上屏、编码是 w，最后「你你」）；设备上不跑。

### TBL-04 [P1] 关掉自动上屏
- **前提**：B0-设置，添加五笔，在五笔设置里关掉 **打满码只有一个字时直接上屏**。
- **操作**：回测试页切到五笔，点 f t j b。
- **预期**：「都」留在候选里，没有上屏；点空格才上屏。
- **JVM**：`TablesUatTest.autoCommitOff`（:lib:ime-eval:uatTest，真数据）（关掉自动上屏后 ftjb 的「都」留在候选，空格才上屏）；设备上不跑。

### TBL-91 [P1] 五码顶字：打满码不自动上屏，下一码的第一个键把它顶上屏
- **前提**：B0-设置，添加五笔，在五笔设置里关掉 **打满码只有一个字时直接上屏**，**再按接不上的键时顶第一个上屏** 保持开（默认开）。
- **操作**：回测试页切到五笔，点 f t j b；再点 w；再点空格。
- **预期**：打完 ftjb「都」留在候选里，没有上屏；点 w 时「都」上屏，w 开始新的编码；空格上屏 w 的第一个「人」，框里是「都人」。两项都关时点 w 什么也不上屏。
- **JVM**：`TablesUatTest.aLoneFullCodeWaitsForTheNextCodesFirstKey`（:lib:ime-eval:uatTest，真数据）；设备上不跑（设置页两项开关见 ST-33）。

### TBL-05 [P1] 空码被下一个键丢掉
- **前提**：B0-二笔（添加"二笔"并切到它）。二笔和五笔一样四码，码表里没有以 `ea` 开头的编码。（五笔里打不出空码：下一个键打不出东西时，前面编码的第一个候选先上屏，见 TBL-03。）
- **操作**：点 e a a a（码表里没有的编码），再点 q。
- **预期**：打 eaaa 时编码行是 `eaaa`，没有候选，不上屏；点 q 后 eaaa 被丢掉，只剩 q 的候选（「起」在第一个），框里没有字母。
- **JVM**：`TablesUatTest.anEmptyCodeIsDroppedByTheNextKey`（:lib:ime-eval:uatTest，真数据）（二笔 eaaa 没有候选、不上屏，点 q 后只剩 q，「起」第一）；设备上不跑。

### TBL-06 [P1] 编码提示
- **前提**：B0-五笔（五笔默认开提示）。
- **操作**：点 w。
- **预期**：候选旁边显示每个字还要按的键（例如「代」旁边是 a：代的简码是 wa；「你」不在 w 的第一页）。
- **JVM**：`TablesUatTest.codeHintsByDefault`（:lib:ime-eval:uatTest，真数据）（w 的候选旁有编码提示，「代」旁是 a）；设备上不跑。

### TBL-07 [P1] 关掉编码提示
- **前提**：B0-设置，添加五笔，五笔设置里关掉 **显示编码提示**。
- **操作**：回测试页切到五笔，点 w。
- **预期**：候选旁没有编码。
- **JVM**：`TablesUatTest.codeHintsOff`（:lib:ime-eval:uatTest，真数据）（关掉提示后候选旁没有编码）；设备上不跑。

### TBL-08 [P1] 五笔 z 键拼音反查
- **前提**：B0-五笔。
- **操作**：点 z，再点 n i。
- **预期**：候选是读 ni 的字（「你」「泥」…），旁边显示各自的五笔编码（「你」是 wqiy）。
- **JVM**：`TablesUatTest.wubiZLooksUpByPinyin`（:lib:ime-eval:uatTest，真数据）（zni 第一页有「你」，旁边是 wqiy）；设备上不跑。

### TBL-09 [P1] 五笔 z 是万能键
- **前提**：B0-五笔。
- **操作**：点 w z i y。
- **预期**：候选里有「你」（z 代替了 q；「你」的全码是 wqiy）。
- **JVM**：`TablesUatTest.wubiZIsAWildcard`（:lib:ime-eval:uatTest，真数据）（wziy 的候选里有「你」）；设备上不跑。

### TBL-10 [P0] 词组
- **前提**：B0-五笔。
- **操作**：点 k h l g，看候选。
- **预期**：候选里有「中国」，排在第一位。
- **JVM**：`OtherInputMethodsUatTest.wubiAWord`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### TBL-11 [P0] 逐字打出后停一下，点提示条记住
<!-- learning: U-28 C46 -->
- **前提**：B0-五笔。空框。
- **操作**：点 i g 空格、i h 空格、j e 空格（汪、小、明），手离开键等 1 秒，看键盘上方（截图）；点提示条上的 **记住**，看提示条；点 `，`，再点 i i j e，看候选。
- **预期**：等 1 秒后提示条问「要记住『汪小明』吗？编码 iije」，右边隔一道竖线是按钮 **记住**，和撤销一个样子（「小明」句子模型看是半个词，不给；给两个词时是「记住哪个？」，每个词带编码各是一个按钮，前面都有竖线）；360 dp 宽的手机上四个字的词也不换行，候选栏照旧是联想。点了以后框里仍是「汪小明」，提示条变成「记住了『汪小明』：五笔 iije」，带 **撤销**。提示条不按时间收起（停着不动它一直在）。iije 的候选里有「汪小明」。
- **JVM**：`TablesUatTest.aCharacterAtATimeIsOfferedAndKeptOnATap`（:lib:ime-eval:uatTest，真数据，整个宿主）+ `TableWordOfferUatTest.anOfferGoesUpAfterThePauseAndATapRemembersIt`（0.8 秒前不出、出来是两个按钮、出来满 1 秒才告诉引擎看到了、点了发出记住、记住了的提示条撤销）+ app `UndoChipTest`、`NoticeStateTest`（不按时间收起）+ ime-core `TableWordLearningTest`（`aLoneCodeTakesTheRememberedWordAndNothingElse`：记住的词在 iije 下排第 2）、`WordOfferGateTest`；设备上跑（看提示条和点它）。

### TBL-11a [P1] 不点就什么都不存
<!-- learning: U-28 -->
- **前提**：B0-五笔。空框。
- **操作**：点 i g 空格、i h 空格、j e 空格，马上点 `，`；再点 i i j e。
- **预期**：没有提示条；iije 的候选里没有「汪小明」。
- **JVM**：`TablesUatTest.untappedNothingIsKept`（真数据）+ `TableWordOfferUatTest.noOfferWhileAFingerIsDownOverAnotherNoticeOrOnceWithdrawn`（手指按着不给、收回了不给、有别的提示条时不给）+ ime-core `TableWordLearningTest.aFieldThatDoesNotReadIsOfferedNothing`（读不到文字的框不给）；设备上不跑。

### TBL-11b [P1] 不给出的
<!-- learning: U-28 -->
- **前提**：B0-五笔。
- **操作**：分别逐字打：「汪小明」打到「明」后直接打 `，`（顶字）；「我找张伟」；「吃了吗」；码表里已有的词；给出后等 2 秒再点提示条空白处收起，再逐字打一遍同样的字停一下。另一个空框里逐字打 i g 空格、i h 空格，停到提示条「要记住『汪小』吗？编码 igih」刚出来就接着点 j e 空格，点 `，`，再逐字打 i g 空格、i h 空格停一下。
- **预期**：都不给出（打 `，`、虚词、码表已有（包括更短编码下已有的）、更短的编码自己先上屏的、提示条上露出 1 秒以上没点的同一个输入框里不再给）。只闪了一下（露出不到 1 秒就被接着的按键、框里的字或光标变了、别的提示条、点空白处、切到符号收掉）的不算看过：最后一次停下来照样给「汪小」；还没露出来就收掉的也一样。
- **JVM**：ime-core `TableWordLearningTest`（每种不给的一行，`anOfferNeverShownIsOfferedAgain`、`aWordTheTableHasUnderAShorterCodeIsNotOffered`、`aWordALoneShorterCodeCommitsFirstIsNotOffered`、`anOfferGoneWithinASecondIsOfferedAgainInTheField`：300 ms 被按键、光标移动、别的提示条收掉的再给，满 1 秒的不再给，换框的都再给）、`WordOfferGateTest`（`anOfferIsSeenOnlyOnceUpASecond`、`seenFromASecondUpAndToldOnce`）+ `TableWordOfferUatTest.noOfferWhileAFingerIsDownOverAnotherNoticeOrOnceWithdrawn`、`anOfferGoneWithinASecondIsNotToldSeen`（露出满 1 秒才告诉引擎看到了，300 ms 时被收掉的不告诉）；设备上不跑。

### TBL-11c [P1] 点错了：退格删光、提示条撤销、长按删除
<!-- learning: U-28 U-03 -->
- **前提**：B0-五笔。空框。
- **操作**：照 TBL-11 记住「汪小明」，点提示条的 **撤销**；清空框，点 i i j e 看候选。清空框，点 q g y i 选「鲸」，点 l f q v（「园」），停一下，点提示条上的「鲸园 qglf」；清空框，点 q g l f，长按「鲸园」选 **删除**，看提示条，点 **撤销**，再点 q g l f。
- **预期**：撤销后框里仍是「汪小明」，iije 的候选里没有它。qglf 里有「鲸园」；长按删除后提示「已删除」带撤销；撤销后 qglf 里又有「鲸园」。紧接着退格把记住的词删光，同样不存（JVM）。同一个输入框里撤销过的「汪小明」不再给出，所以第二个词换成「鲸园」。
- **JVM**：`TablesUatTest.tappedByMistakeUndoneByBackspaceOrUndo`（真数据：退格删光、撤销都不存）+ ime-core `TableWordLearningTest`、`ClearRecentTableWordsTest.theWordsATableRememberedMeanwhileGoAndOlderOnesStay`（含之后做的备份）、`LearnLogTest.anOlderForgetReplayedStillDropsATablesWord`（0.6.2 的删词记录重放不让删掉的词回来）、`KeyboardTest.aWordRememberedIsToldOnce`、`TableRegistryTest.aRememberedWordIsDeletedNotForgotten`（长按是「删除」不是「忘掉学到的」）；设备上跑（撤销、长按删除）。

### TBL-11d [P1] 记住的词按拼音的学习规则排
<!-- learning: U-02 U-28 -->
- **前提**：B0-五笔，码表设置里打开 **调频**。
- **操作**：照 TBL-11 记住「汪小明」；点 `，`，点 i i j e，在候选里点「汪小明」；点 `，`，再点 i i j e，看候选。
- **预期**：记住后第一次「汪小明」不在第一；再选一次后排第一（点「记住」算选过一次，连着两次排第一）。
- **JVM**：`TablesUatTest.rememberedRanksAsPinyinsWords`（真数据）+ ime-core `TableWordLearningTest.withOrderByUseOffTheTablesOwnStaysFirst`（为什么排在这：你在五笔里记住的词）、`SharedWordsTest`、`TableLanguageTest`（忘掉学到的只忘这个编码下的顺序）；设备上跑。

### TBL-11e [P1] 五笔拼音：拼音打出的字也算
<!-- learning: U-28 -->
- **前提**：B0-五笔拼音。空框。
- **操作**：点 q g y i 选「鲸」，点 y u a n 选「园」，手离开键等 1 秒，看提示条（截图）。
- **预期**：提示条「要记住『鲸园』吗？编码 qglf」和按钮 **记住**。
- **JVM**：`TablesUatTest.wubiPinyinsPinyinCharactersCountToo`（真数据）；设备上跑。

### TBL-11f [P1] 二笔：按二笔的组词规则
<!-- learning: U-28 -->
- **前提**：B0-二笔。空框。
- **操作**：点 w c h 空格、x d 空格、m s 空格（汪、小、明），手离开键等 1 秒，看提示条（截图）。
- **预期**：提示条「要记住『汪小明』吗？编码 wcxm」和按钮 **记住**。
- **JVM**：`TablesUatTest.erbiOffersByItsRules`（真数据）+ ime-core `TableWordLearningTest.erbisSemicolonInACodeEndsNoRun`（`;` 编码键不打断）、`aTableWithNoRulesOffersNone`（仓颉不给）；设备上跑。

### TBL-11g [P1] 打得长、删回去：只给知道开头的那一段
<!-- learning: U-28 -->
- **前提**：B0-五笔。空框。
- **操作**：逐字连着打三遍「汪小明」（i g 空格、i h 空格、j e 空格，共九个字），不停，接着点 ⌫ 7 次，再点 j e 空格，手离开键等 2 秒，看框和键盘上方；清空框，再逐字打三遍「汪小明」，手离开键等 1 秒，看提示条（截图）。
- **预期**：删回去以后框里是「汪小明」（不丢字、不多字，没有出错的提示），提示条不给「汪小明」：删掉的字越过了这一段记下的开头，只知道最后打的「小」「明」。打满九个字停下时提示条问「要记住『汪小明』吗？编码 iije」，只给最后一段，不给九个字的整串，也不给四个字以上的。滑行输入开着时，从下一个字的首键滑出的一笔顶上前面点出的码，那个字照样算进这一段，⌫ 删掉滑出的那个字后接着打的仍接得上；滑出来的字结束这一段（只在 JVM 上断言）。
- **JVM**：ime-core `TableWordLearningTest.aLongRunAndOneDeletedBackPastWhatIsKeptOfferTheirEnd`（四个字整段给、五个字超过整段上限不给、九个字给最后三个和两个、删回到两个字再打「明」只给知道的末尾两个）、`TableWordLearningTest.aGlidedCodeEndsTheRunATappedOneToppedByAGlideGoesOn`（滑行首键顶上的点按码算进这一段，滑出来的码结束这一段）、`TableWordLearningTest.aDeletedCharacterRetypedGoesOnTheRun`；设备上跑（打、删、看提示条）。

### TBL-11h [P1] 记住后切到别的输入法再点撤销
<!-- learning: U-28 -->
- **前提**：B0-五笔。空框。
- **操作**：照 TBL-11 记住「汪小明」；提示条「记住了『汪小明』：五笔 iije」还在时点地球键切到拼音，看提示条（截图），点提示条上的 **撤销**；再点地球键切回五笔，清空框，点 i i j e 看候选。
- **预期**：切到拼音后提示条还在，带 **撤销**；点了以后框里仍是「汪小明」；回到五笔后 iije 的候选里没有「汪小明」（撤销送给记住它的五笔，不是当时显示的拼音）。没切换就撤销的，照旧送给五笔（TBL-11c）。
- **JVM**：`KotlinHostTest.theUndoOfAWordRememberedBeforeASwitchGoesAsideToItsTable`（切到拼音后撤销，经 `aside` 送给五笔，不发给拼音）、`KotlinHostTest.theUndoOfAWordRememberedInTheTableShownGoesToIt`；设备上跑（切换后提示条、撤销、回五笔看候选）。

### TBL-11i [P1] 开着空格上屏联想词：点记住、点撤销后空格取画成首选的联想词
<!-- learning: U-28 -->
- **前提**：B0-五笔，**通用输入** 里打开 **空格上屏联想词**。空框。
- **操作**：照 TBL-11 点提示条记住「汪小明」，等 1 秒，看候选栏（截图），点空格，看框。清空框，点 q g y i 选「鲸」，点 l f q v（「园」），停一下，点提示条上的「鲸园 qglf」，再点 **撤销**，等 1 秒，看候选栏（截图），点空格，看框。
- **预期**：点了「记住」以后、点了「撤销」以后，候选栏都是联想，第一个联想词画成首选的样子；空格上屏的就是画成首选的那个：框里是「汪小明」加它、「鲸园」加它，后面没有空格。
- **JVM**：ime-core `TableWordLearningTest.theTapAndItsUndoKeepTheSpaceMarks`（点记住、点撤销后候选栏照样标出空格取第一个联想词）、`TableWordLearningTest.aTapAfterASelfCommitLeavesTheSpaceToTakeThePrediction`（最后一个字是自动上屏的（鲸园的「园」lfqv）也一样：点记住是一次点按，不是自动上屏）、`TableWordLearningTest.aSpaceTakesThePredictionShownOnlyWithTheSwitchOn`、`TableWordLearningTest.aStaleTapLeavesTheSpaceAfterATakenPredictionASpace`（空格取了联想词以后再点已过时的提示条、什么也没记住，下一个空格照样是空格；只在 JVM 上断言）；设备上跑。

### TBL-12 [P1] 你的词进码表的唯一码，这个码不再自动上屏
<!-- learning: D8 -->
<!-- learning: U-28 -->
- **前提**：B0-设置，**词库与短语 → 用户词库** 里手动加「鲸园」，拼音 `jing yuan`；回测试页切到五笔。
- **操作**：点 q g l f，看候选；点空格。然后打开用户词库，看「鲸园」那一行。
- **预期**：打满四码不上屏，候选「昏天黑地」「鲸园」；空格上屏「昏天黑地」。用户词库里「鲸园」那一行不写"打不出"（五笔打得出）。拼音里打 jingyuan 照样有它。少数词更短的几码就自己上屏了，码表打不出，那一行写着「二笔：打不出，前面几码就上屏了 工」（二笔的「八国联军」，JVM）。
- **JVM**：`TablesUatTest.aPinyinWordJoinsATablesOnlyCode`（qglf 不上屏、候选昏天黑地 鲸园、空格上屏昏天黑地、拼音里有）+ `TablesSettingsUatTest.aWordATableCannotTypeSaysWhichWordCommitsFirst`（真引擎下二笔的八国联军写着打不出，鲸园不写）+ ime-core `TableHabitsTest.aWordOfTheUsersOwnTakesAUniqueFullCodeWhichNoLongerCommitsItself`、`TableRegistryTest.aWordAShorterLoneCodeCommitsFirstIsToldWithThatWord`、`aShorterCodeThatNoLongerCommitsItselfIsNoBar`（记住的词让短码不再自动上屏；按码屏蔽的、被屏蔽的词不算）、`aUsersWordUnderTheShorterCodeJoinsItsLoneWord`（自己加的词同样）、`theUsersOwnWordsAreTheMadeAndTheAddedOnes`、`aWordAddedByHandIsTheUsersOwnAtAStartBeforeTheListedAreCoded`（刚启动、词库还在后台编码时，手动加的词已经让这个码停下）。

### TBL-12b [P1] 导入用户词库的词，码表里排在码表自己的词后面，成你的词以前不进唯一码
<!-- learning: U-101 D8 -->
- **前提**：B0-设置，按 WD-09 的做法把 `dict-words.txt` 并入"用户词库"（五个词都成了导入的词）；添加五笔，回测试页切到五笔。
- **操作**：点 j b y s，看候选，不选（导入的词在后台编成码表的码，还没出现就删光再打，最多等约 10 秒）；删光；点 r k o q。
- **预期**：j b y s 是码表自己的「临阵磨枪」「电子文档」「电子计算机」在前、导入的「量子计算机」「量子文化村」在后；r k o q 在码表里只有「打嘴炮」，打满四码它直接上屏，候选里没有导入的「氪喵糖铺」。在拼音里打 kemiaotangpu 选「氪喵糖铺」两次（成了你的词）以后，r k o q 不再上屏，候选「打嘴炮」「氪喵糖铺」；在五笔里打 j b y s 选「量子计算机」两次，它也成了你的词（JVM）。
- **JVM**：`TablesUatTest.importedWordsAfterTheTablesOwnNotOnItsOnlyCode`（:lib:ime-eval:uatTest，真数据）（dict-words.txt 导入用户词库后 jbys 码表的词在前、导入的在后；rkoq 直接上屏「打嘴炮」；拼音里选两次后 rkoq 有它，五笔里选两次的也成你的词）+ ime-core `SharedLexiconTest.anImportedWordPutInTwiceInATableIsTheUsersOwn`、`TableHabitsTest.anImportedWordNeverTakesAUniqueFullCodesPlace`；设备上不跑。

### TBL-12c [P1] 基础词库里有上百万词时用码表打字
<!-- learning: U-28 -->
- **前提**：B0-设置，按 WD-14d 把雾凇拼音的 `frost_dict_for_fcitx5.txt` 并入"基础词库"，并按它量过导入前的 Java 堆；添加五笔，回测试页切到五笔，等约半分钟（导入的词在后台编成码表的码）。
- **操作**：点 j b y s，看候选，删光；再打 g g、w q（不打满四码，看候选）；等 Java 堆不再往下掉（导入的词编完码；编码时会多出约 100 MB），再按 [README](README.md#量-java-堆) 的做法量 Java 堆 5 次。
- **预期**：不崩、不卡；j b y s 是码表自己的「临阵磨枪」「电子文档」「电子计算机」在前（三个之间的先后不论），只有雾凇里有的词都在它们后面；Java 堆和导入前差不多（后 4 次读数的中位数多不到 64 MB）。
- **注**：发版时用发布包脚本跑（`UAT_BUILD=release`），平时不跑（用户 2026-10-30 定：要雾凇拼音，一条三四分钟）。

### TBL-14 [P1] 新装默认不调频，码表原有的顺序不变
<!-- learning: U-28 D7 -->
- **前提**：B0-五笔。
- **操作**：点 f g h y，记下候选顺序（码表顺序是「雨」「寸」「圷」）；点「寸」上屏，点 **。**；再点 f g h y，点「寸」，点 **。**；再点 f g h y。
- **预期**：顺序仍是「雨」「寸」「圷」。
- **JVM**：`TablesUatTest.noOrderByUseOnANewInstall`（:lib:ime-eval:uatTest，真数据）（新装两次选「寸」后 fghy 仍是 雨 寸 圷）；设备上不跑。

### TBL-15 [P1] 打开调频：选一次排前，连着选两次排第一；不改拼音；恢复码表顺序
<!-- learning: U-28 D28 -->
- **前提**：B0-设置，添加五笔，打开 **调频**；回测试页切到拼音，点 c u n，记下候选顺序，删光；切到五笔。
- **操作**：点 f g h y，点「寸」上屏，点 **。**；再点 f g h y，看候选，点「寸」，点 **。**；再点 f g h y，看候选，删光。切到拼音，点 c u n，删光。在五笔设置里点 **恢复码表顺序**，确认；回测试页切到五笔，点 f g h y。
- **预期**：第二次第一个仍是「雨」；第三次「寸」排第一。拼音 cun 第一个是「村」，和开始时一样（「寸」不因码表里选过而提前）。恢复时确认后提示"已恢复码表顺序"（没恢复成时是"修改失败"）；顺序回到「雨」「寸」「圷」。
- **JVM**：`TablesUatTest.orderByUseOnPinyinUntouchedThenTheTablesOrderBack`（:lib:ime-eval:uatTest，真数据）（调频开：选一次「雨」仍第一、两次「寸」第一；拼音 cun 不变；恢复码表顺序后回到 雨 寸 圷。确认后的提示文字不在内）；设备上不跑。

### TBL-16 [P1] 码表上屏后联想
- **前提**：B0-五笔。
- **操作**：点 k h l g，点空格上屏「中国」（khlg 不是唯一的全码，第四码不自动上屏），看候选栏。
- **预期**：栏上出现联想词（例如「人民」「的」）；点一个两个字的联想词（例如「人民」）上屏。
- **JVM**：`TablesUatTest.aTablesCommitPredicts`（:lib:ime-eval:uatTest，真数据）（khlg 空格上屏「中国」后有联想，点两个字的联想词接在后面）；设备上不跑。

### TBL-52 [P1] 拼音反查出的字能屏蔽
<!-- learning: U-82 -->
- **前提**：B0-五笔。
- **操作**：点 z，再点 n i，长按「你」看菜单，选 **屏蔽**，确认；清空，再点 z n i；然后在 **词库与短语 → 用户词库 → 屏蔽的词** 里恢复「你」，再点 z n i。
- **预期**：菜单里有 **屏蔽**，没有 **固定首位**；屏蔽后反查 ni 没有「你」（全拼里也没有）；恢复后又有。
- **JVM**：`EnginesTableTest.whatIsLookedUpByPinyinIsBlockedAsFullPinyinBlocksIt`；设备上跑过（2026-11-08，emulator-5574）。

### TBL-18 [P1] 二笔的 [ 拼音反查
- **前提**：B0-二笔（添加"二笔"并切到它）。
- **操作**：用长按某个字母键弹出的字符打出 `[`（哪个键有它见 **按键 → 按键字符和快捷键**；没有就先给 p 键加上 `[`），再点 n i。
- **预期**：候选是读 ni 的字，旁边显示二笔编码。
- **JVM**：`TablesUatTest.erbiBracketLooksUpByPinyin`（:lib:ime-eval:uatTest，真数据）（二笔 [ni 第一页有「你」并带编码；长按哪个键打出 [ 是键盘的事，KB 的长按用例管）；设备上不跑。

### TBL-19 [P0] 仓颉打字
- **前提**：B0-仓颉。
- **操作**：点 o n f（「你」：人弓火），点空格。
- **预期**：框里是「你」。
- **JVM**：`OtherInputMethodsUatTest.cangjie`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### TBL-45 [P1] 仓颉、二笔的 * 是万能键
- **前提**：B0-仓颉；再添加 **二笔**、**五笔**。
- **操作**：仓颉里点 a b，点 L 右边的 * 键（也可以长按 S），看候选，点空格；清空，打 o * f（「你」是 onf），看候选；清空，只打 *，看候选，点空格。切到二笔，打 d a * q，看候选。切到五笔，打 *。
- **预期**：仓颉 ab* 编码栏是"日月*"（字根键盘，见 TBL-46），候选只有「冒」（abu），空格上屏「冒」；o*f 的候选里有「你」；单打 * 列出所有一码字，按码表顺序「日」「月」「金」「木」「水」「火」「土」开头，空格上屏「日」。二笔 da*q 的候选里有「点赞」（dazq）。五笔的 * 不是万能键（五笔用 z，见 TBL-09），直接上屏「*」。* 是编码，不被当成标点「×」。实体键盘按 Shift+8 也一样。
- **JVM**：`TablesUatTest.cangjieAndErbiStarIsAWildcard`（:lib:ime-eval:uatTest，真数据，整个宿主连标点模块）（ab* 只有「冒」并上屏；*nf、o*f 有「你」；* 单打以 日 月 金 木 水 火 土 开头、空格上屏「日」；实体键盘 Shift 加 * 同样；二笔 da*q 有「点赞」；五笔 * 上屏「*」）；设备上不跑。

### TBL-21 [P1] 码表式自然码
- **前提**：B0-自然码（添加"自然码"码表，不是双拼）。
- **操作**：点 n i h k（你 ni、好 hk 的双拼码组成的词码）。
- **预期**：候选里有「你好」；没有整句，长串打不出整句。
- **JVM**：`TablesUatTest.ziranmaTable`（:lib:ime-eval:uatTest，真数据）（nihk 有「你好」，长串没有整句）；设备上不跑。

### TBL-22 [P0] 五笔拼音混打
- **前提**：B0-五笔拼音（添加"五笔拼音"并切到它）。
- **操作**：点 w q i y，看候选；点 ⌫ 清掉；再点 h a o，看候选。看 Shift 的位置。
- **预期**：wqiy 不自动上屏，候选第一个是「你」（五笔）；hao 的候选里既有「好」「号」（拼音），也有「虚」（五笔的 hao），不用切换。没有拼音反查：Shift 的位置是 ⇧，不是「拼」。
- **JVM**：`OtherInputMethodsUatTest.wubiAndPinyinMixed`（:lib:ime-eval:uatTest，真数据）+ `TablesUatTest.theLookUpKeyLooksUpByPinyinTillPressedAgain`（五笔拼音按反查键不反查）；设备上不跑。

### TBL-24 [P1] 点编码那一行，改中间打错的一码
- **前提**：B0-五笔。
- **操作**：点 w v i（想打「你」的 w q i y，第二码按成了 v）；点编码行里 v 和 i 之间；点 ⌫；点 q；点编码行最右边；点 y；点空格。
- **预期**：打 w v i 后编码停在那里（有候选，不会自动上屏）；点完后 v 后面出现竖线光标；退格删掉 v、补上 q 后编码是 `wq|i`，光标在 q 后面，期间没有自动上屏；点最右边后光标回到末尾，补上 y 后编码是 `wqiy`，候选第一个是「你」；空格后框里是「你」。
- **JVM**：`HostCasesUatTest.aCodeMistypedInTheMiddleIsFixedWhereTheRowIsTapped`（点 v 和 i 之间、退格、补 q 得 wq|i 不自动上屏，点最右边补 y 得 wqiy、第一个「你」）；设备上不跑。

### TBL-27 [P1] 五笔表情候选：点赞、选表情上屏
- **前提**：B0-五笔。
- **操作**：点 k w k w 看候选，点 ⌫ 删光；点 f t h a 看候选，点 ⌫ 删光；点 h k t f 看候选，点「👍」。
- **预期**：kwkw 第一个是「哈哈」，第三个起有 😃；ftha 第一个是「考虑」、第二个是「老虎」，第三个起有 🐅（表情看前五个候选里的词，不只看第一个）；hktf 第一个是「点赞」，第三个起有「👍」；点后框里是「👍」。
- **JVM**：`TablesUatTest.wubiEmoji`（:lib:ime-eval:uatTest，真数据）（kwkw 第一个「哈哈」第三个起有 😃，ftha 第一个「考虑」第三个起有 🐅，hktf 第一个「点赞」，点 👍 上屏）；设备上不跑。

### TBL-28 [P1] 每个码表都有表情候选，切换、重启后照样有
- **前提**：B0（全拼）。
- **操作**：先在全拼里点 h a h a（有 😃）删光；在设置的 **输入法** 页一次添加五笔、五笔拼音、二笔、自然码（每加一个回到这一页，接着点 **添加**，不回设置首页），回测试页用地球键切到每一个：五笔 k w k w、五笔拼音 j q p v，看候选，删光；二笔 d a z q，看联想，点「👍」，删光；再点 d a z q，点联想里表情后面的词（如「的」），看接着的联想，删光；自然码 h a h a，看联想，点「😃」，删光。最后强行停止应用，重新打开测试页切到二笔，再点 d a z q 和「👍」。
- **预期**：五笔「哈哈」、五笔拼音「晚安」后第三个候选起有 😃 / 😴。二笔 dazq（点赞唯一的编码）照旧直接上屏「点赞」，联想栏第一个是「👍」，点它后框里只剩「👍」（替换了点赞）；自然码 haha 同样上屏「哈哈」，联想最前是 😃 😄，点后框里是「😃」。二笔 dazq 后点联想里表情后面的词（如「的」），框里是「点赞的」，接着的联想里没有 👍。重启后二笔照样。仓颉的码表只有单字，没有表情候选。
- **JVM**：`TablesUatTest.everyTableHasEmojiAfterASwitchAndARestart`（:lib:ime-eval:uatTest，真数据）（五笔、五笔拼音第三个是表情；二笔、自然码直接上屏后联想第一个是表情，点它替换；联想里表情后面的词接着打不再有 👍；重启后照样；仓颉没有表情）；设备上不跑。

### TBL-36 [P1] 码表里屏蔽只管这串码；列出、恢复
<!-- learning: U-28 U-80 -->
- **前提**：B0-五笔（调频关）。
- **操作**：点 f g h y，长按「寸」，选 **屏蔽**，读菜单里的范围，点 **确定屏蔽**；再点 f g h y；切到拼音，点 c u n。打开 **用户词库 → 屏蔽的词**，看页顶；点 **码表里按码屏蔽的：1 个 ›**；点「寸」，选 **恢复显示**；回测试页切到五笔，点 f g h y。
- **预期**：范围写着"打这串码不再出现「寸」；别的编码、别的输入法照旧。"；之后 fghy 下没有「寸」；拼音 cun 里「寸」照常在。屏蔽的词页顶有"码表里按码屏蔽的：1 个 ›"；下一页里「寸」写着在 fghy 下不显示；恢复后列表空了，fghy 下「寸」回到第二（码表顺序「雨」「寸」「圷」）。
- **JVM**：`TablesUatTest.aBlockInATableIsForThatCodeListedAndRestored`（:lib:ime-eval:uatTest，真数据）（屏蔽范围是这串码（UNDER_CODE）；fghy 没有「寸」、cun 照常；按码屏蔽的列出 1 个、恢复后为空、fghy 回到 雨 寸 圷。屏蔽的词页的样子不在内）；设备上不跑。

### TBL-43 [P1] 从 0.4.0 的备份恢复：码表的调频跟着回来
<!-- learning: U-28 F3098 F3123 -->
- **前提**：装着 v0.4.0，在里面添加 **五笔**，打开它的 **调频**，在 fghy 下选两次「寸」；在 **设置** 里把全部数据备份成 .zip 存到"下载"。（0.3.0 的备份这一版不收，见 PR-35。）
- **操作**：重置设备，安装要测的这一版，从这个 .zip 恢复；回测试页切到五笔，点 f g h y；再看从没打过的 **仓颉** 的调频。
- **预期**：五笔的调频开着，fghy 第一个是「寸」；仓颉（没打过）的调频关着。这一条在发版时用 v0.4.0 的安装包跑。

### TBL-46 [P1] 仓颉字根键盘：键上和编码栏都是字根
- **前提**：B0-仓颉。
- **操作**：看键盘（截图）；点 o n f，看编码栏和候选；点 ⌫ 删光。打开仓颉设置，关掉 **字根键盘**，回测试页再点 o n f。
- **预期**：默认字母键上大字是字根（A 日、B 月、C 金……X 難、Z 重），字母小字在角上；L 右边有 * 键（仓颉的万能键）；没有 Shift，那里是「拼」键（TBL-47）。onf 编码栏是"人弓火"，候选里有「你」。关掉后键上回到字母，编码栏是"onf"。
- **JVM**：`TablesUatTest.cangjiesCodeIsShownInItsRoots`（:lib:ime-eval:uatTest，真数据，整个宿主）（onf 编码栏"人弓火"、有「你」，⌫ 后"人弓"；关掉后"onf"）+ `TablesKeysUatTest.cangjieKeysShowItsRoots`（键上字根、角上字母、* 键，Roborazzi 金图）；设备上不跑。

### TBL-47 [P0] 二笔、仓颉、自然码的「拼」键：拼音反查一直开着，再按关掉
- **前提**：B0-二笔；再添加 **仓颉**、**自然码**、**五笔**。
- **操作**：二笔里点「拼」键（在 Shift 的位置），看键（截图）；点 h a o，看编码栏和候选，点「好」；点 n i，选「你」；再点「拼」，点 w c h。清空，点 h a o 再点「拼」。清空，自然码里点「拼」，点 n i h a o，选「你」（只选了前半），再点「拼」。清空，点「拼」，点 x i ' a n，再点「拼」。切到仓颉，点「拼」再点 h a o。切到五笔，看 Shift 的位置，点 z h a o。
- **预期**：「拼」打开后键变深色；h a o 编码栏前面有「拼」，候选里有「好」，旁边是它的二笔编码；选完「拼」还开着，n i 照样反查，框里是「好你」。再点「拼」键恢复浅色，wch 第一个是「汪」，编码栏前面没有「拼」。先打 hao 再点「拼」：这几码转成拼音反查。nihao 选了「你」再关「拼」：「你」上屏，编码栏是编码 hao（不加「拼」），不自动上屏，nihao 不学成全拼。xi'an 再关「拼」：什么也不上屏，编码栏是 xian，`'` 去掉。仓颉同样能反查出「好」。五笔没有「拼」键，那里是 ⇧（TBL-47a）；z 引导的反查照旧一次一个词，编码栏前面也有「拼」。切走再切回来，「拼」的开关保持。
- **JVM**：`TablesUatTest.theLookUpKeyLooksUpByPinyinTillPressedAgain`（:lib:ime-eval:uatTest，真数据，整个宿主）（二笔开着时 hao 有「好」、编码栏以「拼」开头、选后还开着、关后 wch 第一个「汪」；先打码再开转成反查；自然码 nihao 选「你」后关，「你」上屏、编码栏 hao；xi'an 关后不上屏、编码栏 xian；五笔 z 反查一次一个词；仓颉反查出「好」；五笔、五笔拼音按反查键不反查）+ `TablesKeysUatTest.theLookUpKeyIsInShiftsPlaceAndDarkWhileOn`（二笔「拼」代替 Shift，点它发出反查键，开着时是深色，Roborazzi 金图） + `TableLookUpModeTest`、`PinyinSessionLearnLogTest.keysHandedBackAreNotLearned`/`aPieceHandedBackIsLearnedAsAPick`（关「拼」不上屏拼音字母、不学，选过的前半按选词学）+ keyboard-scene `ExpandTest`、`SnapshotTest`（`table-lookup` 标记）；设备上不跑。

### TBL-47a [P1] 五笔、五笔拼音的 ⇧
- **前提**：B0-五笔。空框。
- **操作**：看 Shift 的位置；点 ⇧，看键（截图），点 a。点 i g，看 ⇧ 还在不在，点 ⇧，点 a。
- **预期**：那里是 ⇧ 不是「拼」。⇧ 亮着时字母键显示大写字母；点 a 框里进「A」，⇧ 自己熄掉。打着 ig 时 ⇧ 仍在；点 ⇧ 再点 a，先上屏「汪」，再进「A」，框里是「A汪A」。
- **JVM**：`TablesKeysUatTest.wubiHasShiftWhereTheLookUpKeyWas`（五笔有 ⇧ 没有「拼」，打编码时也在，亮着时键上是大写字母，Roborazzi 金图）+ keyboard-scene `KeyDataTest.anOlderPacksLookUpKeyShowsWhereTheAppsDoes`、`PackSeparatorTest.theFileOf060BecomesTheAppsOwnTwoPlacesChanged`（以前的主题包也是 ⇧，二笔、仓颉是「拼」）+ ime-core `TableWordLearningTest.aCapitalLetterGoesInAsItIsAndEndsTheRun`、`TextBoardSceneTest`；设备上跑。

### TBL-48 [P1] 码表打字时回车键写「确定」
- **前提**：B0-五笔。
- **操作**：看回车键；点 g g g，看回车键（截图）；点回车。切到拼音，点 n i，看回车键。
- **预期**：没打字时是 ↵；打了 ggg 回车键写「确定」，点它框里是"ggg"（照旧按原码上屏）。拼音里打字时还是 ↵。
- **JVM**：`TablesKeysUatTest.returnSaysConfirmWhileATableHasACode`（五笔打字时「确定」、点它发回车，拼音不变，Roborazzi 金图）；设备上不跑。

### TBL-49 [P2] 五笔按键显示键名或全部字根，长按看大图
- **前提**：B0-五笔；再添加 **仓颉**。
- **操作**：打开五笔设置，**按键显示** 选 **键名（王土大木工…）**，回测试页看键盘（截图），切到仓颉看键盘，再切回五笔；再选 **全部字根**，看键盘（截图），长按 G（王）。
- **预期**：默认键上是字母。选键名后 G 王、F 土、D 大、S 木、A 工……X 纟，字母在角上，Z 照旧是 Z。选全部字根后每个键是 86 版的全部字根（如 G「王龶戋五一」），长按弹出这些字根的大字，松手消失，不打出东西。五笔键名时切到仓颉，键上是仓颉的字根（日月金…），不是五笔的键名。
- **JVM**：`TablesKeysUatTest.wubiKeysShowNamesOrAllRoots`（键名、全部字根、长按弹出字根，Roborazzi 金图）+ `TablesKeysUatTest.anotherTablesRootsRelabelTheKeys`（五笔键名后仓颉先告知再切换，键上是仓颉字根）；设备上不跑。

### TBL-50 [P1] 二笔码表里的 ; 键在键盘上
- **前提**：B0-二笔。
- **操作**：看 L 右边（截图）；点 h l，点那个 `;` 键。
- **预期**：L 右边有 `;` 键（二笔的编码里有 ;，原来只能按实体键盘）；点 `;` 后「号」直接上屏（hl; 是「号」唯一的编码）。五笔、拼音的键盘没有这个键。
- **JVM**：`TablesKeysUatTest.erbisSemicolonHasAKey`（; 键出现、点它发出 ;；五笔没有，Roborazzi 金图）+ `TablesUatTest.erbisSemicolonTypesItsCode`（:lib:ime-eval:uatTest，真数据，hl; 上屏「号」）+ `EnginesAddressKeysTest`（引擎说出二笔要的键）；设备上不跑。

### TBL-51 [P2] 紧凑高度时五笔「全部字根」显示成键名
- **前提**：B0-五笔，**按键显示** 选 **全部字根**。
- **操作**：**键盘 → 键盘高度** 选 **紧凑**，回测试页看键盘（截图），长按 G（王），A 上滑；再选 **标准**，看键盘。
- **预期**：紧凑时键上是键名（G 王、F 土……），和选「键名」时一样：字母在右上角，快捷键标记也照键名的规则画；长按 G 弹出的是平常的字符，不是字根大图；A 上滑照样全选。改回标准后又是全部字根，设置里一直是「全部字根」。设置里「全部字根」这一项写着紧凑时显示键名。
- **JVM**：`TablesKeysUatTest.wubisAllRootsAreItsNamesAtCompact`（紧凑时和键名一样、长按不是字根、回到标准是全部字根，Roborazzi 金图）+ ime-core `TableRootsTest.atCompactAllTheRootsAreShownAsTheirNames`；设备上不跑。

### TBL-53 [P1] 五笔、仓颉候选长按：读音按词典最常见读法，仓颉繁体字按简体读，候选旁的编码提示不变
- **前提**：B0，五笔。
- **操作**：打 tadd，长按「长大」，点读音行；切到仓颉，打一个繁体字，长按。
- **预期**：读音行「长大　zhǎng dà」，词卡照常；仓颉的繁体字按简体字的读音；候选旁的编码提示和长按前一样。
- **JVM**：ime-core `EnginesWordCardTest`（五笔 好）；`WordCardUatTest.theExamplesReadAsTheDesignHasThem`（五笔 长大，真数据）；设备上不跑。

### TBL-54 [P1] 仓颉按偏成空码时按旁边的键读
- **前提**：B0-仓颉，**纠正错拼和按偏的键** 开（默认）。
- **操作**：打 h d（禾），再按 `e`，手指落在 `e` 靠 `r` 的右边上；按空格。再打 y y m，同样按偏 `e`；再按 `x`。
- **预期**：`hde` 是空码，按偏读成 `hdr`：编码栏是 竹木口，第一个候选「和」，空格上屏「和」。`yyme` 也是空码，读成 `yymr`：只有一个候选「这」，按原样它会自己上屏，这时先不上屏；按 `x`（接不上 `yymr`）时「这」上屏，`x`（難）开始新的编码。点在 `e` 的中间时照旧是空码，空格丢掉。
- **JVM**：`TableSlipUatTest.cangjiesEmptyCodeIsReadAsTheKeyTheTapLeansTo`、`cangjiesLoneCodeReadFromASlipWaitsForTheNextKey`（:lib:ime-eval:uatTest，真数据）+ ime-core `TableSlipTest.aKeyThatMakesAnEmptyCodeIsReadAsTheOneItsTapLeansTo`、`theNearestKeyThatLeadsOnIsTaken`、`aCodeReadFromASlipWithOneCandidateIsCommittedByAKeyThatCannotGoOn`、`aCodeReadFromASlipWaitsOnlyWhereItWouldHaveCommittedItself`、`theKeyAfterAWaitingCodeIsReadAsAToppingKeyIs`、`aWaitingCodeIsCommittedByPunctuationASpaceOrASelectionKeyAsAnyCode`、`everyKeyReadKeepsItsMarkWhenAnotherGoes`、`aKeyPutInMidCodeIsNeverReadAndMovesTheMarks`、`noKeyIsReadAsASelectionKeyNorAnEndKey`、`erbiNeverTopsAndItsPinyinKeyIsNeverRead`、`EnginesTableSlipTest.aCodeReadFromASlipWaitsThenTheNextKeyThatCannotGoOnCommitsIt`；设备上不跑（点在键边上的落点要模拟）。

### TBL-55 [P1] 顶字的键只在键边上才读成邻键；读过的码先不上屏
- **前提**：B0-五笔，**纠正错拼和按偏的键** 开（默认）。
- **操作**：打 e t n（「乃」的整码），再按 `j`，手指落在 `j` 靠 `h` 那边、离边至少五分之一键宽（比边更靠近键的正中）；再来一次，手指落在 `j` 最靠 `h` 的边上，然后按空格；第三次同第二次，然后按 `w`。
- **预期**：`etnj` 没有编码。离边五分之一键宽以上时照旧顶字：「乃」上屏，`j` 开始新的编码。落在边上时读成 `etnh`（首选「用」不是「乃」、也不比它少见）：什么也不上屏，第一个候选「用」，打满且只有这一个字也不马上上屏，空格上屏「用」；或者按下一个编码的 `w`，「用」上屏一次，`w` 开始新的编码。打到想要的字排第一（编码没打完）再按下一个字的键，也一样只在键边上才改读，而且邻键打出的首选是同一个字时不改读。按原样有字的编码、编码第一个键、打满后的键、万能键 `z` 都不改。
- **JVM**：`TableSlipUatTest.wubisToppingKeyIsReadOnlyAtTheEdge`（真数据）+ ime-core `TableSlipTest.aKeyAfterAWholeCodeIsReadOnlyAtTheEdge`、`aKeyIsNeverReadAsOneLeadingToTheTextItWouldCommit`、`aWaitingCodeIsCommittedOnceWhereTheTableTops`、`ziranmaTopsAsWubiDoes`、`wubiPinyinReadsNoKeyAsOneLeadingToPinyinAlone`、`aKeyAfterAWholeCodeIsReadOnlyForACodeTheWordModelWeighsAsMuch`、`aCodeWithAKeyReadAsItsNeighbourNeverCommitsItself`、`aCodeWithEntriesIsNeverChanged`、`aCodesFirstKeyIsNeverRead`、`aFullCodesNextKeyStartsTheNextCode`、`theWildcardIsNeverReadAsAnotherKey`；设备上不跑（点在键边上的落点要模拟）。

### TBL-56 [P2] 关掉纠错时码表不纠按偏
- **前提**：B0-仓颉；**通用输入** 里关掉 **纠正错拼和按偏的键**。
- **操作**：打 h d，再按 `e`，落点同 TBL-54；按空格。
- **预期**：`hde` 照原样是空码，没有候选，空格丢掉，什么也不上屏。
- **JVM**：`TableSlipUatTest.slipsOffLeaveTheEmptyCodeToBeDropped`（真数据）+ ime-core `EnginesTableSlipTest.aSlipIntoAnEmptyCodeIsReadAsTheKeyMeantUnlessSlipsAreOff`（设置接到码表）；设备上不跑。

### TBL-88 [P1] 编码栏上按偏改读的键颜色淡一些
- **前提**：B0-仓颉，**纠正错拼和按偏的键** 开（默认）；编码行嵌在键盘里或浮在键盘上方（默认）。
- **操作**：同 TBL-54 打 h d，再按 `e`，手指落在 `e` 靠 `r` 的右边上，看编码栏；按 ⌫；再按 `r`（点在中间）；清空，切到五笔，同 TBL-55 打 e t n 再按 `j` 落在最靠 `h` 的边上，看编码栏。
- **预期**：`hdr` 显示 竹木口，「口」的颜色比 竹木 淡（主题里候选注释的颜色，和拼音编码行上纠过的音节一样）；⌫ 后再按对的 `r`，「口」不再变淡；五笔 `etnh` 的最后一个键变淡，前面三个不变。编码行放在输入框里时不变色。
- **JVM**：ime-core `TableSlipTest.theCodeRowMarksEachKeyReadAsItsNeighbour`、`EnginesTableSlipTest.theKeyReadAsItsNeighbourIsMarkedInTheRootsShown`；画法同 PY-183（App `PreeditCorrectedTest`）；设备上看一眼颜色。

### TBL-57 [P1] 调频开：唯一码上你的词按选用排
<!-- learning: U-28 D8 -->
- **前提**：B0-设置，五笔的设置里打开 **调频**；用户词库里手动加「鲸园」，拼音 `jing yuan`；回测试页切到五笔。
- **操作**：点 q g l f 选「鲸园」，再点 q g l f 看候选；再选一次「鲸园」，再看；然后连着两次点 q g l f 选「昏天黑地」，每次后看。
- **预期**：选一次后「鲸园」排第二（「昏天黑地」第一）；连着选两次后「鲸园」排第一。之后选一次「昏天黑地」它还在第二，连着选两次回到第一（和拼音一样：选一次排到没用过的前面，连着两次排第一）。全程 q g l f 都不自动上屏。
- **JVM**：`TablesUatTest.withOrderByUseTheUsersWordOnAnOnlyCodeRises`（真数据）+ ime-core `TableHabitsTest.withOrderByUseTheUsersWordOnAUniqueCodeRisesAsAnyOther`。

### TBL-58 [P1] 调频关：唯一码上你的词排第二，接着打顶出码表的字
<!-- learning: U-28 D8 -->
- **前提**：B0-设置，五笔的 **调频** 关（新装默认）；用户词库里手动加「鲸园」；回测试页切到五笔。
- **操作**：点 q g l f 选「鲸园」，重复三次；再点 q g l f 看候选，接着点 q。
- **预期**：三次以后「鲸园」仍在「昏天黑地」后面；打 q 时「昏天黑地」被顶上屏，编码栏是 q。
- **JVM**：`TablesUatTest.withOrderByUseOffTheUsersWordOnAnOnlyCodeStaysSecond`（真数据）+ ime-core `TableHabitsTest.withOrderByUseOffTheUsersWordOnAUniqueCodeStaysSecondAndTheTablesCommitsByAnyKey`。

### TBL-59 [P1] 前缀接不下去的词也给出，记住后打满码直接上屏
<!-- learning: U-28 -->
- **前提**：B0-五笔。空框。
- **操作**：逐字打「李明」（s b 空格、j e 空格），停一下；点提示条上的 **记住**；接着点 `，`，再点 s b j e。
- **预期**：停一下后提示条「要记住『李明』吗？编码 sbje」和按钮 **记住**；点了以后框里还是「李明」；s b j e 打满四码直接上屏「李明」（码表里这个码只有它），框里「李明，李明」。
- **JVM**：`TablesUatTest.aWordWhosePrefixLeadsNowhereIsOfferedAndThenCommitsItself`（真数据）+ ime-core `TableWordLearningTest`（李明那一行）。

### TBL-60 [P2] 调频开：前几码时选过的更长编码的词一起排
<!-- learning: U-28 -->
- **前提**：B0-设置，五笔的设置里打开 **调频**；用户词库里手动加「鲸园」；回测试页切到五笔。
- **操作**：点 q g l，在候选里找到「鲸园」（往后翻）选它；再点 q g l 选它一次；再点 q g l 看候选。然后关掉调频，再点 q g l。
- **预期**：选两次以后打 q g l，「鲸园」排第一；关掉调频后回到按编码长短的位置（在 qgl 自己的字词后面）。
- **JVM**：`TablesUatTest.withOrderByUseALongerWordPickedUnderAPrefixComesFirstThere`（真数据）+ ime-core `TableHabitsTest.aLongerCodesWordPickedUnderAPrefix`（开着调频时排到整码字那里；前缀下没有整码字时，选一次排第二，连选两次第一；关着调频时按码长排）；设备上不跑。

### TBL-62 [P1] 码表没有中英混输，五笔反查也没有
- **前提**：B0-设置，**通用输入** 里 **中英混输** 开着。
- **操作**：在五笔、仓颉、自然码、二笔、五笔拼音里各点 i p h o n e 和 h e l l o；五笔里再点 z i p h o n e（z 反查）。
- **预期**：候选和上屏的都没有「iPhone」「Hello」，码表照原来的编码出字。
- **JVM**：`ShuangpinLatinUatTest.tablesOfferNoLatinWords`（:lib:ime-eval:uatTest，真数据，五个码表）；设备上不跑。

## 笔画

前提里的 **B0-笔画**：B0，然后在设置的 **输入法** 里添加"笔画"，回测试页点「普通文本」框，点地球键直到空格键上写着"笔画"。键盘是九键框：一 丨 丿 / 丶 乛 * / 、 ， 。，右列 ⌫ 重输 0，？ 在左边的标点列里。

### TBL-63 [P0] 笔画打单字；空闲时 、 和 * 打出自己，打字时是分词和通配；0 结束输入再打 0
- **前提**：B0-笔画。空框。
- **操作**：看键盘；点 丨 乛 一 丨，看候选和键盘；点空格。再点 `、` 和 `*`。再点 一 丨，点 重输。点 0；再点 丨 乛 一 丨，点 0；再点 丨 乛 一 丨 分词 通配 丿 乛 丨，看候选，点 0。
- **预期**：空闲时第 3 行左边的键是「、」、第 2 行右边是「*」；点了 丨 以后这两个键变成「分词」「通配」。丨乛一丨 后第一个候选是「中」，空格上屏「中」；空闲时 、 和 * 打出「、」「*」，框里「中、*」。重输清掉打的笔画，候选消失，框里不变。空闲时 0 打出「0」；打着笔画时点 0，先上屏第一个候选再打「0」（框里「中、*0中0」），不当笔画、不选第 10 个候选；打词没出词时（后一段以通配开头，句子模型不拼词，第一个候选是单字「中」）每个字都上屏第一个候选再打「0」（「中」后面还有 *丿乛丨 的第一个候选（顾），不只「中0」；*一一一、*乛乛乛 会出 中建、螺丝 这些词）。
- **JVM**：`StrokeInputUatTest.aCharacterByItsStrokesAndTheTwoKeysIdleTypeThemselves`（:lib:ime-eval:uatTest，真数据）+ app `StrokeKeyboardTest`（键码、两种键面、截图；`zeroIsStrokesOwnCode` 空闲、打字时都把 0 当笔画自己的键码发给引擎）+ ime-core `EnginesStrokeInputTest.theScreensZeroEndsTheInputEachPartsFirstGoingInBeforeIt`（verify 跑：空闲 0、两段各上屏首选再 0、只有笔画认这个码）；设备上留作冒烟（看键盘）。

### TBL-64 [P1] 分词打词：每个字打头几笔
- **前提**：B0-笔画。空框。
- **操作**：点 丨 乛 一，点 分词，再点 丨 乛 一；点空格。换到拼音打 n i h a o 点空格，再换回笔画，点 丨 乛 一，分词，丨 乛 一。
- **预期**：编码栏是「丨乛一'丨乛一」这样分开的两段，第一个候选「中国」，空格上屏「中国」。换走再换回后打的第一个候选仍是「中国」（换走时放掉的分词表回来时重新造好）。
- **JVM**：`StrokeInputUatTest.aWordByTheFirstStrokesOfEachCharacter`（:lib:ime-eval:uatTest，真数据，换走再换回也查）+ ime-core `StrokeSessionTest`（分词各段、空末段、无词时逐字）；设备上照跑。

### TBL-65 [P1] 记不清的一笔点通配
- **前提**：B0-笔画。空框。
- **操作**：点 丨，点 通配，再点 一 丨；在候选里点「中」。
- **预期**：第一页有「中」，点了上屏「中」。
- **JVM**：`StrokeInputUatTest.aStrokeNotKnownIsAWildcard`（:lib:ime-eval:uatTest，真数据）+ ime-core `StrokeIndexTest`（通配展开、沿次序比）；设备上不跑。

### TBL-66 [P1] 逐字打出的词记成你的词，拼音里也能打
- **前提**：B0-笔画。空框。
- **操作**：逐字打「日」（丨 乛 一 一，点候选「日」）、「王」（一 一 丨 一，点「王」），停一下；点提示条上的 **记住**；然后切到拼音打 r i w a n g。
- **预期**：停一下后提示条「要记住『日王』吗？」和按钮 **记住**（不写编码）；点了以后提示「记住了『日王』，成了你的词」，带撤销；拼音里打 riwang 第一页有「日王」。
- **JVM**：`StrokeInputUatTest.aWordTypedACharacterAtATimeIsRememberedAndPinyinTypesIt`（:lib:ime-eval:uatTest，真数据）+ ime-core `EnginesStrokeInputTest`（存成你的词、换了输入法后撤销）；设备上照跑。

### TBL-67 [P1] 笔画调频：选一次排到没用过的前面，连选两次排第一；关掉调频回到原来的顺序
- **前提**：B0-笔画。空框。
- **操作**：点 丨 乛，记下候选的前三个；点第三个；删光，再点 丨 乛 看候选，再点同一个字；删光，再点 丨 乛 看候选。然后到 **输入法 → 笔画** 的齿轮关掉 **调频**，回到测试页点 丨 乛。
- **预期**：选一次后这个字排第二（第一个不变），连着选两次后排第一；关掉调频后前三个和第一次看到的一样（学到的不删，只是不用）。
- **JVM**：ime-core `StrokeSessionTest.picks are learned under the strokes and reorder them, none under a wildcard`（含通配的不记）、`StrokeSessionTest.调频 off keeps the order, pins and blocks still hold`；设备上照跑。

### TBL-68 [P1] 笔画中间九个键的长按、上滑、角标和九键同一位置的键一样；打字时上滑选候选
- **前提**：B0-笔画。空框。
- **操作**：看键盘；长按 丨 看弹出，松开；上滑 丨。再点 丨 乛 一 丨，记下第二个候选，上滑 丨。最后长按右列的 0。按住 一 往右滑到 丨 的左部松手（不到一个键远）；按住右列的 0 往左滑到 。 上松手。
- **预期**：一 丨 丿 / 丶 乛 * / 、 ， 。 角上依次是 1–9，丨 ， 。 另一角是复制、粘贴、撤销的图标（九键 2、8、9 的下滑）；长按 丨 弹出 A B C 2 a b c 和九键 2 的符号；空闲时上滑 丨 打出「2」；打着笔画时上滑 丨 上屏第二个候选（不打「2」）。长按里选的字母原样上屏（选 h 是 h，不是横）。0 没有角标，长按什么都不弹（和九键的 0 一样）。滑出不到一个键远的 一 照样打出 一（和九键 T9-85 一样，分词、通配也是）；0 滑出键就取消，什么也不打（和九键的 0 一样）。
- **JVM**：ime-core `KeyResolverTest.strokesKeysAreTheNineKeysOfTheirPlacesAsBuiltInAndTheirOwn`（默认列表、角标、下滑和九键同一位置相同，改九键不影响笔画）+ app `StrokeKeyboardTest.theThreeByThreeHoldsAndSwipesAsTheNineKeysOfItsPlaces`（角标 1–9、长按字母原样上屏、打字时上滑/长按数字是小键盘数字）、`StrokeKeyboardTest.aHeldStarOrQuoteWhileTypingIsTheWildcardOrSeparator`（打着笔画时长按选的 `*`、`'` 是通配、分词）、ime-core `SwipeSlotsTest.theCommaAndTheFullStopTypeACharacter`（笔画 3×3 同九键 1–9、笔画 0 同九键 0）；设备上照跑。

### TBL-69 [P1] 笔画的键有自己的设置卡片，只在添加了笔画时出现
- **前提**：B0-笔画。
- **操作**：设置 → 按键 → 按键字符和快捷键，看顶上的卡片；点 **笔画**，点 丨。然后在 **输入法** 里去掉笔画，再看卡片；在设置搜索里搜「笔画」。
- **预期**：添加了笔画时 **功能键** 前面有 **笔画** 卡片，画着 一 丨 丿 / 丶 乛 * / 、 ， 。 和右列的 0：卡片和标签页的小图都按键盘上的列排，、 ， 。 在 一 丨 丿 正下方，0 单占右边一列，这一行不比上两行宽出去（不是各行居中）；丨 的对话框列表是 A B C 2 a b c…（和九键 2 一样）。在这里改不影响九键，改九键也不影响这里。去掉笔画后卡片不见；搜索「笔画」能找到这张卡片，没添加时结果写「未添加」。
- **JVM**：ime-core `KeyShortcutPagesTest.strokesTabIsItsThreeByThreeAsTheKeyboardShowsIt` + app `PopupOverridesLayoutTabTest.strokeHasATabOfItsOwnKeysWhileItIsAdded`（只在添加时有卡片、列表和九键同、改的是 `stroke/n`）、`SettingsIndexTest.strokesKeysTabIsFoundAndSaidNotAddedWhileItIsNot`、`SettingsPagesTest.strokesTabIsRevealedOnceStrokeIsAdded`（添加后搜索能翻到这张卡片）；设备上照跑（卡片和对话框）。

### TBL-70 [P1] 升级时九键 1～9 和 0 改过的设置复制给笔画一次
- **前提**：0.6.3 里改过九键几个键的长按或上下滑（比如关掉 2 的长按、给 0 设上滑），升级到 0.7.0。
- **操作**：打开笔画键盘长按对应的键；到 **按键字符和快捷键 → 笔画** 看这几个键。再改九键的 2，回来看笔画的 丨。恢复一个改过九键设置（还没有笔画设置）的旧备份。
- **预期**：笔画上对应位置的键和九键改过的一样；笔画上已经改过的键不被盖掉；之后改九键不再影响笔画（只复制一次，重启也不再复制）。恢复的旧备份（还没有笔画自己的设置）同样复制一次，新备份里笔画的设置照原样。
- **JVM**：ime-core `RenamedKeysTest.strokesKeysTakeTheNineKeysSettingsOnce`（复制、不盖已改的、标记、只一次、新装也标记）、`RenamedKeysTest.strokesZeroTakesTheNineKeysZeroOnceEvenAfterThe3x3`（0 另有标记：已有 3×3 标记的 0.7.0 测试版也复制一次 0，3×3 不再动）+ app `KeyListsUpgradeTest.aBackupCopiesTheNineKeysToStrokesOnceOrKeepsStrokesOwn`（备份恢复后复制一次，新备份照原样；只有 3×3 标记的复制 0）；设备上不跑（要旧版本的数据）。

### TBL-71 [P1] 分词打词：词典里没有的说法由句子模型拼出，中间的字打一笔也行；词后面跟着第一个字
- **前提**：B0-笔画。空框。
- **操作**：点 乛 丶 丨 乛，点 分词，点 一，点 分词，再点 乛 丶 丨 乛，看第一页；往后翻到单字，点「能」，看编码栏和候选，点「不能」。重输后再点 丨 乛 一，分词，一，分词，丨 乛 一。
- **预期**：「能不能」排第三（在词典里的词「熊本熊」「观云台」后面）；这些词后面是单字「能」等，点了上屏「能」，编码栏剩下「一'乛丶丨乛」，候选第一页有「不能」，点了框里是「能不能」。丨乛一'一'丨乛一 第一个候选是「是不是」。
- **JVM**：`StrokeInputUatTest.aWordTheDictionaryHasNotWholeIsComposedAndTheFirstCharacterFollowsTheWords`、`StrokeInputUatTest.aWordTheModelMostlySplitsStillLeadsItsStrokes`（:lib:ime-eval:uatTest，真数据）+ ime-core `StrokeSessionTest`（拼出的词在词典的词后面、单字在最后、选单字留下其余笔画）、`StrokeIndexTest`（词按给的分数排、每个词只算一次；整词与拆分取大：模型多半拆开的词按拆分分排前，模型外的词保持 `<unk>` 整词分）；设备上跑（打、看第一页、点单字接着打）。

### TBL-80 [P0] 五笔选 98 版：按 98 版编码出字，键名、字根换成 98 版
- **前提**：B0-五笔，导入的是文字包 v2。五笔设置的 **版本** 选 **98 版**；**按键显示** 选 **键名**。
- **操作**：看字母键；点 t r n y，按空格；再点 t g j，看候选。回设置把 **版本** 换回 **86 版**，回来再点 t r n y。
- **预期**：键上是 98 版的键名（X 键「幺」，其余王土大木工…照旧）；trny 第一个是「我」，空格上屏「我」；tgj 的候选里有「年」。换回 86 版后 trny 第一个不是「我」（86 版「我」是 trnt），键名 X 是「纟」。
- **JVM**：`TablesWubi98UatTest.wubi98TypesItsOwnCodes`（:lib:ime-eval:uatTest，真数据）+ ime-core `EnginesWubi98Test.wubiTypes98sCodesWhere98IsChosenWithItsRoots`（同一个五笔按设置换码表和字根）、`TableRootsTest.wubi98HasItsOwnKeyNamesAndRoots`（98 版键名、每键字根）。

### TBL-81 [P1] 文字包是 v1 时选不了 98 版，恢复来的 98 版先按 86 版打
- **前提**：装着文字包 v1（0.7.0 的）。
- **操作**：打开五笔设置的 **版本**，看列表，点 **98 版**。再从一份选着 98 版的备份恢复，回测试页用五笔点 t r n t；然后导入文字包 v2，再点 t r n y。
- **预期**：列表里写「98 版（需要文字包 v2）」，点了提示「98 版需要文字包 v2」，仍是 86 版。恢复后 **版本** 下面写着「98 版（需要文字包 v2）」，五笔先按 86 版打（trnt 出「我」）；导入 v2 后不用再改设置，trny 出「我」。
- **JVM**：app `InputMethodSettingsTest.wubisVersionIsOneChoiceAnd98NeedsTheTextPacksTables`（两页同一项、没有 98 码表时拒绝）、`EngineBridgeTest.wubi98ReachesTheEngineOnlyWithItsTables`（没有 98 码表时引擎打 86 版）+ ime-core `WubiVersionsTest.aTextPackHas98WithBothItsTablesOnly`（按文件列表判断）；设备上手工跑（要 v1、v2 两个文字包和一份备份）。

### TBL-82 [P1] 98 版的 z 拼音反查，提示的是 98 版编码
- **前提**：B0-五笔，文字包 v2，**版本** 选 98 版。
- **操作**：点 z n i a n，看「年」旁的编码；选它。
- **预期**：「年」旁写 `tgj`（86 版时写 `rh` 开头的 86 码）；选了上屏「年」，按全拼学。
- **JVM**：`TablesWubi98UatTest.wubi98LooksUpByPinyinWithItsCodes`（:lib:ime-eval:uatTest，真数据）+ ime-core `EnginesWubi98Test.zLooksUpByPinyinWith98sCodes`。

### TBL-83 [P1] 86 版、98 版学到的各记各的
- **前提**：B0-五笔，文字包 v2，**调频** 打开。
- **操作**：98 版下在一个重码上选第二个两次；换 86 版，在一个重码上长按 **屏蔽**；再换回 98 版看这两个编码；在 98 版下点五笔设置的 **恢复码表顺序**，再换 86 版看。
- **预期**：98 版里调过的顺序在 86 版里没有，86 版按码屏蔽的字在 98 版的同一编码下还在；换回去各自学到的都在。98 版下的 **恢复码表顺序** 只清 98 版的，86 版学到的顺序不动。
- **JVM**：ime-core `EnginesWubi98Test.whatIsLearnedUnderACodeIsEachVersions`（学到的记在 `engine-wubi98` 下，屏蔽记在 86 版下、98 版看不到，恢复码表顺序记在 98 版下）。

### TBL-84 [P1] 98 版里记住的词只在 98 版打得出，用户词库写「五笔98」
- **前提**：B0-五笔，文字包 v2，**版本** 选 98 版。
- **操作**：逐字打出「汪小明」（98 版 i g g ␣ 汪、i h ␣ 小、j e ␣ 明），停一下，看提示条写的编码，点 **记住**；打这个编码；换 86 版再打这个编码；到用户词库的「自动学到的词」看这一条。
- **预期**：编码按 98 版各字的码组出；98 版打这个编码出「汪小明」，86 版打不出；词库里写「五笔98 · 编码」。长按 98 版里的「汪小明」，菜单把它当你的词（有 **删除**）。
- **JVM**：ime-core `EnginesWubi98Test.aRememberedWordIsItsVersions`（记住的词按版本分、菜单是你的词）、`Wubi98Test.convertedThenCompiledItTypesBy98sCodesAndCodesWordsByTheRules`（98 版的组词规则）+ app `InputMethodNamesTest.everyInputMethodOfTheAppHasANameOfItsOwn`（「五笔98」有名字）。

### TBL-85 [P1] 五笔拼音跟着选 98 版
- **前提**：B0-五笔拼音，文字包 v2。五笔拼音设置的 **版本** 选 98 版。
- **操作**：看五笔设置的 **版本**；回来点 t r n y，空格；再打 n i a n。
- **预期**：五笔设置里也是 98 版（同一项）；trny 第一个是「我」；nian 照常按拼音出「年」等。
- **JVM**：`TablesWubi98UatTest.wubiPinyin98MixesPinyinIn`（:lib:ime-eval:uatTest，真数据）+ app `InputMethodSettingsTest.wubisVersionIsOneChoiceAnd98NeedsTheTextPacksTables`（两页同一项）。

### TBL-86 [P1] 五笔重码往后排：空格上屏新的第一个，选了恢复
- **前提**：B0-五笔。
- **操作**：打一个有好几个重码的编码（如 `aaaa`），长按第一个候选 A 选 **往后排**；看候选栏，按空格；再打同一编码，展开点 A；再打同一编码。最后打另一个编码、打 `z` 拼音反查，长按候选看菜单。
- **预期**：往后排后 A 排到第一页后面（重码不满一页时排最后），空格上屏的是新的第一个；点 A 上屏 A，之后 A 回到第一个。只管这个编码：别的编码不受影响；含万能键 `z` 的、拼音反查出的候选菜单里没有 **往后排**。调频关着时也一样。
- **JVM**：ime-core `TableDemoteTest.aDemotedWordGoesPastTheFirstPageTillPicked`、`TableDemoteTest.onlyTheFirstPageIsOfferedItAndItGoesToTheSecond`、`TableDemoteTest.aPinnedWordIsNotDemoted`；设备上不跑。

### TBL-87 [P1] 笔画往后排
- **前提**：B0-笔画。
- **操作**：打 丨乛（`sz`），长按第一个候选 A 选 **往后排**；看候选；再打 丨乛，展开点 A；再打 丨乛。然后工具栏 ⋯ 里点 **简繁** 切到繁体，打 台 的笔画 乛丶丨乛一（`znszh`），长按「臺」选 **往后排**；展开找到它，长按选 **固定首位**；再打一次，长按「臺」看菜单。最后点 **简繁** 切回简体。
- **预期**：A 排到第一页后面，第一页其余往前补；再打一样；点了 A 以后 A 回到第一个。含通配的笔画没有 **往后排**。繁体时往后排的「臺」固定首位后排第一，再打仍第一，长按菜单里没有 **取消往后排**（固定就解除了往后排）。
- **JVM**：ime-core `StrokeDemoteTest.aDemotedWordGoesPastTheFirstPageTillPicked`、`StrokeDemoteTest.aConvertedWordDemotedThenPinnedIsDemotedNoMore`（繁体显示的字按简体记往后排，固定一并解除）；设备上不跑。

### TBL-89 [P1] 并入基础词库的词，五笔打满四码时排在码表自己的词后面
- **前提**：B0-设置，按 WD-09 的做法把 `dict-words.txt` 并入「基础词库」；添加五笔，回测试页切到五笔。
- **操作**：点 j b y s，看候选（并入的词在后台编成五笔的码，还没出现就删光再打，最多等约 10 秒）；删光；点 r k o q，看框和候选。
- **预期**：j b y s 是码表自己的「临阵磨枪」「电子文档」「电子计算机」在前，基础词库的「量子计算机」「量子文化村」在后。r k o q 四码唯一，「打嘴炮」直接上屏（框里是「打嘴炮」）。
- **JVM**：`:lib:ime-eval:uatRust` 里 A18 的长码脚本（G2，Rust 和 Kotlin 引擎答案一样，码表按合并词库建的索引 `merged.<im>.ymc` 两边谁建的都能读）；设备上照跑。

### TBL-93 [P1] 码表展开候选点「单」后顶字上屏：上屏的是「单」列的第一个，下一码又是「全」
- **前提**：B0-五笔。
- **操作**：点 w q v，点 ⌄ 展开，点 **全**（变 **单**）；记下第一个候选；再点 a。
- **预期**：w q v 时第一个是词（「您好」），**单** 后第一个是单字（「㑇」）；点 a 时编码满了顶字，框里是 **单** 列的那个字，不是「您好」、也不是没上屏；编码行是 a，底栏回到 **全**，列的是 a 自己的候选。
- **JVM**：typist `a_tables_top_commits_the_first_lone_character_and_the_next_code_lists_all`（真五笔码表）。
- **设备**：`uat/tools/uat.py` 跑。

### TBL-97 [P1] 五码顶字时点「单」后顶字上屏：上屏的也是「单」列的第一个
- **前提**：B0-五笔；在 **输入法 → 五笔** 里关掉 **打满码只有一个字时直接上屏**，**再按接不上的键时顶第一个上屏** 保持开（默认开）。
- **操作**：点 w q v，点 ⌄ 展开，点 **全**（变 **单**）；记下第一个候选；再点 a。
- **预期**：和 TBL-93 一样：点 a 时框里是 **单** 列的那个字，不是「您好」、也不是没上屏；编码行是 a，底栏回到 **全**。
- **JVM**：typist `a_tables_filtered_top_is_top_on_nexts_alone`（两种设置组合）；设备上手工照做（驱动还没有改五笔选项的步骤）。

### TBL-94 [P1] 码表和笔画输入法的展开候选底栏
- **前提**：B0-五笔；再 B0-笔画。
- **操作**：五笔打 w q v，点 ⌄ 看底栏；收起删光。切到笔画，点 丨 乛 一 丨，点 ⌄ 看底栏。
- **预期**：五笔的底栏是 **全**、一 丨 丿 丶 乛、×，没有 **调/笔** 和声调；**全** 的字比候选的字小，五个笔画（乛 丶 也是）在键的上下正中。笔画的只有 **全** 和 ×（打的就是笔画，不再放笔画键），**全** 在最左、× 在最右，和五笔的在同一处；点 **全** 只列单字。
- **JVM**：`FilterBarUatTest.aTableHasStrokesAloneStrokeNoneAndEnglishNoBar`（键和左右两头的位置）；场景快照 `expanded-bottom-table`、`expanded-bottom-stroke`。
- **设备**：`uat/tools/uat.py` 跑五笔那半；笔画的那半看 JVM。

### TBL-90 [P0] 笔画：丨乛一 分词 丨乛一 出「中国」，三个平台都跑
- **前提**：B0-笔画。
- **操作**：点 丨 乛 一 分词 丨 乛 一（键名 s z h split s z h），按空格。
- **预期**：首选「中国」，空格后框里是「中国」（笔画的词在切到笔画时另起线程建，没建好时先等）。

### TBL-95 [P1] 笔画只认大陆笔顺：台湾的写法打不出这个字
- **前提**：B0-笔画。空框。
- **操作**：点 乛 丨 丨 乛 丨，看第一页；重输，点 丨 乛 丨 乛 丨，看候选。再点 丶 乛 丶 丿 丶，看第一页；重输，点 丶 乛 丶 丶 丿，看候选。
- **预期**：乛丨丨乛丨 第一页有「出」，丨乛丨乛丨（台湾的写法，0.7.2 能打出来）的候选里没有「出」；丶乛丶丿丶 第一页有「必」，丶乛丶丶丿 的候选里没有「必」。每个字只有一种笔顺，和字卡、拼音里的笔画筛选一样。
- **JVM**：`StrokeInputUatTest.aCharacterIsTypedByTheMainlandsOrderAloneNotTaiwans`（:lib:ime-eval:uatTest，真数据，另有「花」）+ ime-core `StrokeIndexTest.a character is found by its one order alone`、`StrokeSessionTest.what was pinned or picked under an order no longer the table's does not come back`（以前按台湾写法置顶、选过的不回来）；设备上照跑。

### TBL-96 [P1] 通用规范汉字表里手机上要两个编码单元的字也能用笔画打
- **前提**：B0-笔画。空框。
- **操作**：点 一 乛 丨 丿 丿 丶 一 丨 乛 一（「𬌗」：牙、合），看第一页，点「𬌗」。
- **预期**：第一页有「𬌗」，点了框里是「𬌗」（一个字，不是两个乱码）。这 196 个字能单字打、能筛，不进笔画分词的词。
- **JVM**：`StrokeInputUatTest.aCharacterOfTheTablePastTheBmpIsTyped`（:lib:ime-eval:uatTest，真数据）+ ime-core `StrokesTest.aCharacterPastTheBmpIsKeptAndFoundByItsCodePoint`；设备上照跑。

### TBL-92 [P1] 笔画打长词：最多十二个字，手动加的词刚加好就能打，打过的词排前面
- **前提**：B0-笔画。**用户词库** 里手动加一个词「大小天下人文方」（拼音随意）。
- **操作**：回测试页切到笔画，点 丨 分词 丿 分词 丿 分词 乛 分词 一 分词 丿 分词 丨（键名 s split p split p split z split h split p split s），看第一页；重输。再按「大小天下人文方」每个字的第一笔分词打（一 分词 丨 分词 一 分词 一 分词 丿 分词 丶 分词 丶，键名 h split s split h split h split p split n split n），看第一页。再在分词后连按十二次以上 一 分词，看候选栏上方的笔画。
- **预期**：第一次第一页有「中华人民共和国」；第二次第一页有「大小天下人文方」；笔画最多十二段，第十二段以后再点 分词 不再加段。
- **JVM**：ime-core `StrokeIndexTest.words past four characters are one list walked likeliest first, up to twelve`、`StrokeSessionTest.words the user added by hand are typed a part a character, up to twelve, read anew as they change`、`StrokeSessionTest.a word put in whole leads after under any strokes of its characters, the most used first`（打过的词不管这回每个字打几笔都排前面，删掉就不算）；设备上照跑。
