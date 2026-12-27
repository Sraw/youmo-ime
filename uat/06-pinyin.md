# 06 拼音（全拼）

区域代号 `PY`。

## 打字

### PY-01 [P0] 空格上屏整句首选
- **前提**：B0。
- **操作**：点 n i h a o，点空格。
- **预期**：框里是「你好」。
- **JVM**：`PinyinUatTest.spaceCommitsTheFirstSentence`（:lib:ime-eval:uatTest，真数据）；设备上留作冒烟（看胶水）。

### PY-02 [P0] [共用] 整句
- **前提**：B0。
- **操作**：点 w o m e n y i q i q u g o n g y u a n，点空格。
- **预期**：框里是「我们一起去公园」。
- **JVM**：`PinyinUatTest.aWholeSentence`（整句上屏，真数据）；设备上不跑。

### PY-03 [P0] [共用] 只选前半句，剩下的接着给候选
- **前提**：B0。
- **操作**：点 w o m e n q u n a l i；在候选里点「我们」（单独的词，不是整句）。
- **预期**：「我们」定下来，留在拼音行的最前面（拼音行是 `我们qu na li`，和 PY-42 的 `你hao` 一样，整句选完才进框，框里还是空的）；剩下的 `qunali` 还在打字状态，候选第一个是「去哪里」或类似的后半句。
- **JVM**：`PinyinUatTest.theFirstHalfPickedTheRestStillOffered`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-348 [P1] [共用] 第一个以外，读的拼音多的词在前
- **前提**：B0。
- **操作**：点 t i a n q i b c。
- **预期**：第一个是整句（「天气不错」一类）；后面两个字的「天气」排在单字「天」前面。
- **JVM**：`CandidatesReadOnUatTest.afterTheFirstLongerReadingsComeFirst`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-04 [P0] [共用] 点别的候选上屏那一个
- **前提**：B0。
- **操作**：点 s h i，点候选栏的第三个候选。
- **预期**：框里是那第三个字。
- **JVM**：`PinyinUatTest.anotherCandidateCommitsThatOne`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-05 [P0] [共用] 退格删最后一个字母
- **前提**：B0。
- **操作**：点 n i h a o，点 ⌫。
- **预期**：打字状态里剩 `niha`，候选跟着变。
- **JVM**：`PinyinUatTest.backspaceDeletesTheLastLetter`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-06 [P1] [共用] ' 分开音节
- **前提**：B0。
- **操作**：点 x i，在 z 键上向上滑打出 `'`，再点 a n。
- **预期**：显示 `xi'an`，候选第一个是「西安」。
- **JVM**：`PinyinUatTest.anApostropheSeparatesSyllables`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-07 [P0] [共用] 简拼
- **前提**：B0。
- **操作**：点 z g；点 ⌫ 两下；再点 w s m。
- **预期**：`zg` 的候选第一页有「中国」；`wsm` 的候选第一页有「为什么」。
- **JVM**：`PinyinUatTest.initials`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-09 [P1] [共用] 全拼打过两次的词，简拼下排到第三，第一个不变
<!-- learning: U-20 D32 -->
- **前提**：B0。先打「他」，点 f h，看候选前四个里没有「奉化」，点 ⌫ 删掉拼音。
- **操作**：打「他」，点 f e n g h u a 选「奉化」，点 **。**；再做一次；打「他」，点 f h；点 ⌫ 删掉拼音，点 f e n g h；点 ⌫ 删掉拼音，打「他」，点 s h o u j i a 选「售价」，点 **。**，再做一次，打「他」，点 s h o u j。
- **预期**：「奉化」在第三，第一个、第二个和开始时一样（docs/pinyin.md「完整拼音和简拼」）；fengh 下「奉化」也在第三；shouj 下是「手机、收集、售价、📱」（表情候选开着：表情仍出，排在提到第三的词后面，docs/pinyin.md「表情候选」）。在 `fh` 下再选两次，它第一。
- **操作**：打「他」，点 d i a n l e 选「点了」，点 **。**，再做一次；打「他」，点 d l。
- **预期**：「点了」在前三，第一个仍是没学过时的那个。在 `zd` 下选过两次「知道」后，全拼打两次「指导」：`zd` 第一个仍是「知道」，「指导」在前三。
- **JVM**：`PinyinLearningUatTest.aWordTypedTwiceInFullGoesThirdUnderItsInitials`、`aWordTypedTwiceInFullGoesThirdUnderPartsOfItToo`（fengh 第三、shouj 的表情排在后面）、`aWordUsedUnderTheInitialsStaysFirstThere`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-09c [P1] [共用] 有固定的词时，提上来的词往后挪一位
<!-- learning: U-20 D32 -->
- **前提**：B0。打「他」，点 f e n g h u a 选「奉化」，点 **。**；再做一次；打「他」，点 f h，看「奉化」在第三，记下第一个 A、第二个 B，「奉化」后面第一个词 C（跳过表情：前五个候选里的名称会带出表情）。
- **操作**：长按 C，选 **固定首位**；点 ⌫ 删光；打「他」，点 f h。
- **预期**：不算表情，前四个词依次是 C、A、B、「奉化」：固定的排第一，其余各往后一位，「奉化」第四。
- **JVM**：`PinyinLearningUatTest.aPinGoesFirstAndTheLiftedWordAPlaceDown`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-09d [P1] 「为什么排在这」写出完整拼音和简拼互相带的原因
<!-- learning: U-20 D32 U-81 -->
- **前提**：B0。
- **操作**：打「他」，点 f e n g h u a 选「奉化」，点 **。**；再做一次；打「他」，点 f h，长按「奉化」，选 **为什么排在这**；关掉；长按第一个候选，选 **为什么排在这**。点 ⌫ 删光。打「他」，点 d l，选「点了」（展开候选往后翻），点 **。**；打「他」，点 d i a n l，长按「点了」，选 **为什么排在这**。
- **预期**：`fh` 下的「奉化」写着"这种键盘上打全时常选它"，第一个候选不是这句；`dianl` 下的「点了」写着"在简拼下改选过它"。
- **JVM**：`PinyinLearningUatTest.whyItIsHereTellsTheLiftAndTheFloor`（理由的文字）（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-09b [P1] [共用] 简拼下改选过的词，完整拼音下不低于第二
<!-- learning: U-20 D32 -->
- **前提**：B0，没有前文。点 d i a n l，看「点了」不在前两个（新设备上它在第一页之后），点 ⌫ 删光。
- **操作**：打「他」，点 d l，选「点了」；清空，点 d i a n l，看候选；删掉，点 d i a n l e。
- **预期**：两次「点了」都在前两个（`dianle` 下它新设备上本来就在前两个，那半只看没有变坏；`dianl` 那半才看得出这条规则）。过了 30 个打字日、没在 `dl` 下用过它，`dianl` 的前两个又没有它。
- **JVM**：`PinyinLearningUatTest.aWordCorrectedToUnderTheInitialsIsNoLowerThanSecondInFullTillItExpires`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-77b [P1] [共用] 滑行打过两次的词，简拼下排到第三
<!-- learning: U-20 D32 -->
- **前提**：B0，**通用输入** 的 **在键上划** 里选 **滑行输入**。点 f h，看前五个里没有「奉化」，点 ⌫ 删光。
- **操作**：打「他」，滑 f-e-n-g-h-u-a，选「奉化」，点 **。**；再做一次；打「他」，点 f h。
- **预期**：「奉化」在前三（滑行算全拼的完整拼音）。
- **JVM**：`PinyinLearningUatTest.aWordGlidedTwiceGoesThirdUnderItsInitials`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-10 [P0] [共用] 按上下文选词
- **前提**：B0，「普通文本」框里已有「昨天晚上下了一场」（用拼音打出来），光标在末尾。
- **操作**：点 d a x u e。
- **预期**：候选第一个是「大雪」，不是「大学」。（框里为空时打 daxue，第一个是「大学」。）
- **JVM**：`PinyinUatTest.theWordsBeforeChooseTheWord`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-11 [P1] [共用] 聊天框发出去后只看输入框里的字
- **前提**：B0，点「聊天」框，打出「昨天晚上下了一场」并点回车发出（框被清空）。
- **操作**：点 d a x u e，看第一个候选；清掉拼音，再打出「昨天晚上下了一场」，不发送，接着点 d a x u e。
- **预期**：发出以后第一个是「大学」，和新的空框里一样；没发出、字还在框里时第一个是「大雪」。
- **JVM**：`PinyinUatTest.aChatsBoxSentGivesNoWordsBefore`（:lib:ime-eval:uatTest，真数据）、`HostReplayUatTest.aChatFieldEmptiedAfterSendingHasNoContextAndIsCleared`、`ContextAfterEmptyingTest.sentByTheAppItIsClearedAndNoContext`；设备上不跑。

### PY-432 [P1] [共用] 汉字后面的空格，排候选时当逗号
- **前提**：B0（全键盘），学习记录是空的。
- **操作**：框里先有「昨天晚上下了一场」和一个空格，光标在最后，打 `daxue`，看第一个候选；清掉，把空格换成「，」再打一遍；再去掉空格和逗号打一遍。
- **预期**：有空格和有逗号时第一个一样，是「大学」；紧接着打时是「大雪」。框里的空格还是空格。全角空格、连着几个空格一样；空格挨着英文、数字，或者换了行的，不当逗号。双拼、九键、五笔、笔画一样。
- **JVM**：`PinyinUatTest.aSpaceAfterChineseRanksAsAComma`（:lib:ime-eval:uatTest，真数据）；core `pinyin_session::session::a_space_after_chinese_is_read_as_a_comma`、`lattice::text_words` 的 `spaces_between_chinese_characters_are_one_comma`；设备上不跑。

### PY-433 [P1] [共用] 自己按的空格、逗号，后面的候选照样接着前面的字排
- **前提**：B0（全键盘），学习记录是空的，**空格选联想** 关（默认）。
- **操作**：打 `zuotianwanshangxialeyichang`，点空格上屏「昨天晚上下了一场」，再点一下空格，打 `daxue`，看第一个候选；清空重来，第二下空格换成逗号键；清空重来，第二下空格后退格删掉它，再打 `daxue`。
- **预期**：按了空格和按了逗号，第一个都是「大学」；空格删掉以后是「大雪」，和没按过一样。框里的空格还是空格。双拼、九键、五笔、笔画、手写一样。空格后面的词不当成接在前面的字后面学。回车、发送以后不接着前面的字（PY-120、PY-11）；密码、无痕和终端里不记前面的字。
- **JVM**：`PinyinUatTest.aSpaceTypedRanksWhatFollowsAsACommaTypedDoes`（:lib:ime-eval:uatTest，真数据）；core `typing::a_space_or_a_comma_ranks_what_follows_on_every_keyboard_told_or_typed`、`typing::what_the_app_typed_changes_nothing_learned`、`typing::a_character_taken_back_leaves_the_words_before_it_told_or_typed`、`typing::a_space_typed_and_taken_back_leaves_habits_and_the_word_before_as_untold`；host `a_chinese_session_is_told_what_the_app_typed_for_a_key_it_passed_on`；设备上不跑。

### PY-434 [P1] [共用] 符号面板点的标点，后面的候选照样接着前面的字排
- **前提**：B0（全键盘），学习记录是空的。
- **操作**：打 `zuotianwanshangxialeyichang`，点空格上屏「昨天晚上下了一场」，从符号面板点「、」（键盘自己回到字母），打 `daxue`，看第一个候选。
- **预期**：第一个是「大学」，和在键盘上按逗号一样（PY-433）。表情、常用语、粘贴放进去的字也一样。
- **JVM**：`ContextAfterEmptyingTest.whatAPanelPutsInIsToldWithTheTextBefore`；排序：core `typing::a_space_or_a_comma_ranks_what_follows_on_every_keyboard_told_or_typed`。

### PY-12 [P1] 性能档位：低档也能正常打字
- **前提**：B0-设置，**通用输入** 里 **性能档位** 选"低档"。
- **操作**：回测试页点 w o m e n y i q i q u g o n g y u a n，点空格。
- **预期**：能打出一个通顺的整句（例如「我们一起去公园」）；打字没有卡顿。
- **JVM**：`PinyinUatTest.theLowLevelStillTypesASentence`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

## 纠错

### PY-14 [P0] [共用] 纠错：打错的拼音照样出词
- **前提**：B0。
- **操作**：点 z h a g n（gn 当成 ng），看候选，点 ⌫ 删光；点 z h o n（ong 漏了 g），看候选，删光；点 j v（jv 当成 ju），看候选，删光；点 n i h s o（把 a 按成了旁边的 s），看候选。
- **预期**：zhagn 的候选第一页有「张」「章」；zhon 的有「中」；jv 的有「句」；nihso 的有「你好」。
- **JVM**：`PinyinUatTest.pinyinTypedWrongStillGivesTheWord`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-137 [P0] 按偏的键按落点读：点在边上纠，点在正中不改
- **前提**：B0。
- **操作**：在「普通文本」框点 n i h，再点 `s` 键靠左边缘（离 `a` 近的那一侧，从左边量键宽的 20% 处），再点 o，看候选和编码行，删光；再打一遍 n i h s o，五个键都点在正中，看候选和编码行。
- **预期**：第一次首选是「你好」，编码行是 `ni hao`（纠正后的拼写）；第二次编码行里没有 `hao`（如 `ni h so`，hso 怎么切由引擎定），首选不是「你好」（如「你护送」），点在正中的 `s` 不当按偏。落点没传到时两次都会读成「你好」，所以两次结果不同才说明落点读到了。
- **JVM**：Rust `full_pinyin_reads_a_key_as_the_one_it_was_tapped_towards`、Rust `a_legal_slip_is_read_only_near_the_key_meant`，`NeighbourTouchTest.theHostHandsTheTouchToTheEngineWithTheKey`（键盘把落点交给引擎）；设备上照跑（落点要真的点出来）。

### PY-138 [P1] [共用] 一串声母点在正中，不读成按偏
- **前提**：B0。
- **操作**：每个键都点在正中，点 n i k w l（你看完了：首字全码，后面声母）。
- **预期**：首选和关掉 **纠错** 里的 **错拼和按偏的键** 时一样（「你看完了」）；候选里没有把 `kw` 读成 `ke` 这类按偏读法。
- **JVM**：Rust `consonants_alone_read_as_typed_where_tapped_in_the_middle`、`NeighbourCentreTapTest.fullPinyinTappedInTheMiddleReadsAsWithSlipsOff`（点在正中时首选和不带落点一样）；设备上不跑。

### PY-139 [P1] [共用] 实体键盘全拼：拼不成的照旧纠，一串声母不纠
- **前提**：B0，接上实体键盘（模拟器上用电脑键盘）。
- **操作**：在实体键盘上打 nihso，看候选，删光；打 nikwl，看候选。
- **预期**：nihso 首选「你好」（没有落点，按 0.6.0 的规则：拼不成才纠）；nikwl 首选「你看完了」，不出 `kw` 读成 `ke` 的读法。
- **JVM**：Rust `with_no_place_a_legal_slip_is_not_read`、`PinyinUatTest.pinyinTypedWrongStillGivesTheWord`（:lib:ime-eval:uatTest）；设备上不跑。

### PY-140 [P1] [共用] 按偏选出的词按纠正后的键学
- **前提**：B0-双拼（小鹤）（t a m a 在小鹤里也是 ta ma；全拼不改读按原样拼得成的，见 PY-143）。
- **操作**：点 t a m a，其中 `t` 点在靠 `y` 的那一边（键宽 85% 处，还在 `t` 上）；在候选里先选「呀」再选「吗」上屏；照样再来一遍。然后用同样靠 `y` 的点法再点 t a m a，看候选；删光后点 y a（都在正中），看候选。
- **预期**：第二次靠 `y` 点 t a m a 时，单字里「他」仍在「呀」前面（「呀」没有因为选过而提到「他」前面：选的时候记在纠正后的 y a 下，不记在实际按的 t a 下）；点 y a 时「呀」比没选过时靠前。
- **JVM**：`EngineCasesUatTest.shuangpinsSlipIsShownAndLearnedAsTheKeysMeant`；设备上不跑。

### PY-143 [P1] 全拼：按原样拼得成的，照真坐标点在键边上也不改读
- **前提**：B0。
- **操作**：在「普通文本」框点 t a m a，其中 `t` 点在键宽 85% 处（靠 `y` 那边，还在 `t` 上），看候选，删光；四个键都点在正中再打一遍，看候选，删光；点 n i h s o，其中 `s` 点在键宽 12% 处（靠 `a` 那边，还在 `s` 上），看候选。
- **预期**：前两次候选栏和展开后的第一页里都没有「亚麻」「鸭毛」这类 ya ma 的词（tama 按原样拼得成，全拼不把 `t` 改读成 `y`：0.6.1 起全拼的地板 −1.75，用户 2026-11-16 定的「点在键中间一带打的句子一句也不改错」）；第三次首选「你好」（nihso 按原样拼不成，`s` 靠边照样读成 `a`）。

### PY-150 [P1] 注音全键盘（大千）：点在键边上读成旁边的键
- **前提**：B0-注音全键盘，**通用输入** 的 **纠错** 里的 **错拼和按偏的键** 开着。
- **操作**：点 ㄒ 靠左边缘（靠 ㄏ），再点 ㄠ，看候选，删光；两个键都点在正中再打一遍；再点 ㄒ 靠左边缘、ㄠ，选「好」，删光，ㄏ ㄠ 都点在正中打一遍；点 ㄇ 靠右边缘（靠 ㄋ），再点 ㄚ，看候选，删光；点 ㄉ 靠右边缘（靠 ˇ）再点 ㄜ；到 **通用输入** 关掉 **纠错** 里的 **错拼和按偏的键**，照第一次打。
- **预期**：第一次候选里有「好」（xao 拼不成，ㄒ 读成 ㄏ）；点在正中、关掉以后都没有。选的「好」学在 ㄏㄠ 下。ㄇ 靠 ㄋ 点时不读成 ㄋㄚ（按原样拼得成 ma 的，大千不纠）。ㄉ 靠 ˇ 点时不读成声调（声调键不算邻键）。注音九键见 PY-151。
- **JVM**：Rust `dachen_reads_a_symbol_as_the_one_next_to_it`、`NeighbourTouchTest.dachensSymbolKeysGoWithTheSymbolKeysAround`（大千的落点和邻键）；设备上不跑。

### PY-151 [P1] 注音九键：点在组键边上读成旁边的组键
- **前提**：B0-注音九键，**通用输入** 的 **纠错** 里的 **错拼和按偏的键** 开着。
- **操作**：点 ㄅㄉㄚ 最靠右的边上（靠 ㄍㄐㄞ），再点 ㄖㄥㄩ、ㄈㄌㄝ，看候选，删光；三个键都点在正中再打一遍；点 ㄆㄊㄛ 靠右边缘（靠 ㄎㄑㄟ）后再点声调键 ˉ 靠右边缘；到 **通用输入** 关掉 **纠错** 里的 **错拼和按偏的键**，照第一次打。
- **预期**：第一次候选里有读 jue 的字（「觉」「决」等；ㄅㄉㄚ 读成 ㄍㄐㄞ 的 ㄐ，按原样 ㄅㄖㄈ 拼不成）；点在正中、关掉以后都没有。声调键点在边上不读成旁边的键。（0.6.1 起注音九键也纠，用户 2026-11-16 定；地板 −2：按原样拼得成的不改读，所以点在键中间打的句子不会被改错。）
- **JVM**：Rust `zhuyins_nine_keys_read_a_group_as_the_one_next_to_it`、`NeighbourTouchTest.zhuyinsNineGroupKeysGoWithTheGroupKeysAround`（组键带落点和旁边的组键，声调键不带）；设备上不跑。

### PY-152 [P1] 拼音 18 键：两个字母的键点在哪一半有用
- **前提**：B0；**输入法 → 拼音** 的「键盘」选「18 键」。
- **操作**：在「普通文本」框点 BN IO，BN 点在右半边、IO 点在左半边（各在键宽的四分之三、四分之一处），看候选，删光；BN 点在左半边、IO 点在左半边再打一遍，看候选；两个键都点在正中再打一遍。再点 A（打 `a`）点在最靠 SD 的右边上、然后 A 点在正中，看候选，删光。换到 **输入法 → 双拼**，键盘选「18 键」（自然码），BN、IO 都点在最右边，看「诺」「比」各在第几个，删光；都点在最左边再看。最后回到拼音 18 键，在快速输入里点 BN 的右半边。
- **预期**：第一次首选是 ni 的字（「你」一类），第二次是 bi 的字（「比」「必」一类）；正中时和以前一样按整句判断。A 点在最靠 SD 的右边上时也读成 SD 左半边的 s：「洒」「撒」一类（sa）出现在候选里，da 的字不比 sa 的靠前。L 键点在哪都只是 l。双拼 18 键也分（0.8.1 起，见 SP-126）：都点最右边时 nuo 的字（「诺」一类）比都点最左边时靠前，bi 的字（「比」一类）反过来，谁排第一不定；双拼的 14 键、九键和自己分组的键盘也带着落点发出去。快速输入里点 BN 右半边打出的是 n。
- **JVM**：`GroupedKeyboard18Test.aTapGoesWithWhereItFellInItsInputMethodsCode`（拼音 18 键每个键都发带落点的码，双拼发自己的码）、`KeyedKeyboardsTest.shuangpinsTapsAreReadByItAloneAsItsKeyboardsCodes`、`T9ShuangpinKeyboardTest.aDigitKeysTapGoesWithWhereItFellAndTheKeysAroundItByTheirCodes`、Rust `the_eighteen_keys_weigh_the_letters_of_the_key_slipped_to_by_where_the_tap_fell`（按偏到两字母键上也按落点分字母）、Rust `a_key_of_one_letter_has_its_place_for_a_slip_from_it_alone`（从单字母键按偏过去也看落点；L; 只是 l）、Rust `a_slip_reads_the_half_of_the_key_slipped_to_nearest_the_tap` 和 `a_slip_up_or_down_goes_by_where_across_the_key_the_tap_fell`（14 键和 18 键：左右、上下按偏到两字母键上，读靠落点那一半的字母，另一半靠后；正下方点在正中两半一样）；设备上不跑。准确率见 dev/design/061-neighbour-18key-impl-report.md。
- **鸿蒙**：harness `shuangpinOnEighteenKeysGoesByWhereAKeyIsTapped`（双拼 18 键的 BN、IO 都点最左边、都点最右边，比「比」「诺」两次的位置）。

### PY-18 [P1] 常读错的词按错的读音打，候选上方标出正确读音
- **前提**：B0。
- **操作**：点 j i a o s e；清空，点 x x x u e z（简拼加半个字）。
- **预期**：候选里有「角色」，字的上方一字一音标着 jué sè；第二次候选里有「莘莘学子」的话，上方标着 shēn shēn xué zǐ。
- **JVM**：`PinyinUatTest.aWordOftenMisreadShowsItsReading`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-19 [P1] 开关关掉生效：纠错、中英混输、联想、表情候选、拆字
- **前提**：B0-设置。
- **操作**：每一步先到设置里关掉一个开关，再回测试页「普通文本」框打字看，删光后做下一步：
  1. **通用输入** 的 **纠错** 里关掉 **错拼和按偏的键**；点 z h a g n。
  2. **通用输入** 里关掉 **中英混输**；点 i p h o n e。
  3. **通用输入** 里关掉 **联想下一个词**；打 j i n t i a n 空格。
  4. **通用输入** 里关掉 **表情候选**；点 h a h a。
  5. **通用输入** 里关掉 **拆字**；点 u n i u n i u n i u。
- **预期**：1. 候选第一页没有「张」「章」；2. 候选里没有「iPhone」；3. 上屏后栏上是工具栏，没有联想词；4. 候选里没有表情；5. 不出「犇」。
- **JVM**：`PinyinUatTest.eachSwitchTurnedOffTakesItsCandidates`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

## 模糊音、中英混输、笔画

### PY-20 [P1] [共用] 模糊音 z↔zh
- **前提**：B0-设置，**通用输入** 的 **模糊音** 里勾选 z ↔ zh。
- **操作**：回测试页点 z o n g g u o。
- **预期**：候选第一页有「中国」。
- **JVM**：`PinyinUatTest.fuzzyZZh`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-21 [P1] [共用] 模糊音默认全关
- **前提**：B0。
- **操作**：点 z o n g g u o。
- **预期**：候选第一页没有「中国」。
- **JVM**：`PinyinUatTest.fuzzyOffByDefault`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-435 [P1] [共用] 模糊音和精确的一起排
- **前提**：B0，学习记录是空的，**通用输入** 的 **模糊音** 里勾 in ↔ ing 和 ian ↔ iang。
- **操作**：打 `jing`、`xian`，看「金」「香」在哪；打开 **模糊音和精确的一起排** 再打一遍；取消勾选两项再打一遍。小鹤双拼打 `jk`、`xm` 再各看一遍。
- **预期**：关着时「金」在第 15 个左右，「香」要翻到 20 多个；开着时「金」在第一页（第 4 个左右），「香」在前 14 个里，没有哪个字词出现两次。全拼和双拼一样。取消勾选后和没开过一样，都没有「金」「香」。
- **JVM**：`FuzzyUatTest.fuzzyReadingsRankWithTheExactWhenAsked`（:lib:ime-eval:uatTest，真数据，全拼和双拼）；核心 `fuzzy_even::a_fuzzy_reading_ranks_among_the_exact_and_an_equal_one_after_it`（同分时精确的在前）、`fuzzy_even::what_was_picked_comes_first_either_way`、`fuzzy_even::a_reading_taken_and_a_stroke_filter_keep_the_order`；设备上不跑。

### PY-22 [P0] [共用] 中英混输
- **前提**：B0。
- **操作**：点 w o d e i p h o n e，点空格。
- **预期**：框里是「我的iPhone」。
- **JVM**：`PinyinUatTest.chineseAndEnglishMixed`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-158 [P1] [共用] 14 键中英混输
- **前提**：B0-14键。
- **操作**：点 `qw op df er ui op gh op bn er`（wo de iphone），看编码行和候选，点「我的iPhone」；清空，点 `ui op gh op bn er`（iphone），点 **回车**；清空，点 `qw op m er bn jk ui bn ty ui as bn qw ui cv gh ui df as bn`（women jintian qu chifan），看首选。
- **预期**：同 T9-70：首选「我的iPhone」，编码行里英文那段是小写 `iphone`，点了框里是「我的iPhone」；回车上屏 `iphone`；中文整句首选「我们今天去吃饭」，和关掉 **中英混输** 时一样。
- **JVM**：`LatinOnKeysUatTest.chineseAndEnglishMixedOnEveryKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上留作冒烟。

### PY-159 [P1] [共用] 18 键中英混输
- **前提**：B0-拼音18键。
- **操作**：点 `we io sd we io p h io bn we`（wo de iphone），看编码行和候选，点「我的iPhone」；清空，点 `io p h io bn we`（iphone），点 **回车**；清空，点 women jintian qu chifan 的键（`we io m we bn jk io bn rt io a bn q u xc h io fg a bn`），看首选。
- **预期**：同 PY-158。
- **JVM**：`LatinOnKeysUatTest.chineseAndEnglishMixedOnEveryKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上留作冒烟。

### PY-364 [P1] [共用] 中英混输：一个英文词只有一种写法，普通词小写，名字照本来的写法
- **前提**：B0。
- **操作**：分别打 `hello`、`store`、`music`、`hot`、`apple`、`teams`，看候选；再打 `google`、`iphone`、`word`、`nike`、`tokyo`、`wodeiphone`；打 `womendestore`。
- **预期**：前六个只有小写的（hello），没有 Hello、HOT、Apple 这类别的写法；后六个是 Google、iPhone、Word、Nike、Tokyo、我的iPhone，也各只有一种；`womendestore` 首选「我们的store」。九键（`43556`）和双拼里一样，只有 `nike` 除外：九键的 `6453` 先当 ni'ke、mi'le 这些拼音，候选里没有 Nike。
- **JVM**：`LatinOnKeysUatTest.aLatinWordHasOneForm`（:lib:ime-eval:uatTest，真数据：全键盘、九键、小鹤）；设备上不跑。

### PY-365 [P1] [共用] 换了文字包，自己固定过的英文写法还在
- **前提**：旧的文字包，`store` 能打出 store 和 Store。
- **操作**：打 `store`，长按「Store」选 **固定首位**；再打 `wodestore` 固定「我的Store」；导入新的文字包（只有 store）；再打 `store`、`wodestore`；趁「Store」还固定着，打 ni 选「你」、再打 store 选「Store」，这样做三遍；打 ni 选「你」，看联想；强行停止键盘，再打 ni 选「你」看联想。最后各自长按 **取消固定**，再打一次。
- **预期**：「Store」「我的Store」还排第一，store、我的store 在后面；「你」后面的联想里有「Store」，强行停止前后在同一个位置；取消固定后马上不再出（英文词库里也有这个词时还出）；只是选过、没固定的写法不再出。固定过的英文词在英文词库或 App 的词表里删掉后，不再因为固定而出现，重启后也一样。
- **JVM**：Rust `a_latin_words_form_the_pack_no_longer_has_is_still_typed_where_the_user_pinned_it`、`a_latin_words_form_pinned_is_predicted_after_what_it_followed_when_opened_anew_too`；设备上不跑。

### PY-163 [P1] [共用] 14 键音节条点定的音节照样按模糊音读
- **前提**：B0-14键，**通用输入** 的 **模糊音** 里只勾 l ↔ n。
- **操作**：点 `bn ui`，在音节条上点 ni，再点 `zx ui as bn gh`（xiang），往下翻候选；取消勾选 l ↔ n 再做一遍。
- **预期**：勾着时候选前面（前 30 个以内）有「理想」；取消勾选后没有。
- **JVM**：`Keys14UatTest.aSyllableTakenStillReadsTheFuzzyPairsOn`（:lib:ime-eval:uatTest，真数据）、Rust `a_taken_or_fixed_reading_reads_the_fuzzy_pairs_on` 的 14 键那一行；设备上不跑。

### PY-164 [P1] [共用] 注音九键点定的声母照样按模糊音读
- **前提**：B0-注音九键，**通用输入** 的 **模糊音** 里只勾 z ↔ zh。
- **操作**：点 ㄓㄗㄢㄦ，在码行右边的条上点 ㄓ，再点 ㄍㄐㄞ、ㄔㄘㄣㄧ，看候选；取消勾选 z ↔ zh 再做一遍。
- **预期**：勾着时前 30 个候选里有「自己」（点的 ㄓ 也读成 ㄗ）；取消勾选后没有。
- **JVM**：`FuzzyUatTest.aZhuyinInitialTakenReadsItsFuzzyPartner`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-165 [P1] [共用] 注音九键长按选的符号照样按模糊音读
- **前提**：B0-注音九键，**通用输入** 的 **模糊音** 里只勾 z ↔ zh。
- **操作**：长按 ㄓㄗㄢㄦ 选 ㄓ，再点 ㄍㄐㄞ、ㄔㄘㄣㄧ，看候选；取消勾选 z ↔ zh 再做一遍。
- **预期**：勾着时前 30 个候选里有「自己」（长按选的 ㄓ 也读成 ㄗ）；取消勾选后没有。
- **JVM**：`FuzzyUatTest.aZhuyinSymbolLongPressedReadsItsFuzzyPartner`（:lib:ime-eval:uatTest，真数据，按键盘长按发的符号码）；设备上不跑。

### PY-24 [P1] u 开头按笔画查字
- **前提**：B0。
- **操作**：点 u h s p。
- **预期**：候选里有「才」「本」「村」等，字的上方标着带声调的读音。
- **JVM**：`PinyinUatTest.uThenStrokes`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

## 联想

### PY-26 [P0] [共用] 上屏后联想下一个词
- **前提**：B0。
- **操作**：点 j i n t i a n，点空格；看候选栏；点联想里的第一个词。
- **预期**：「今天」上屏后候选栏接着给出联想词（例如「天气」「晚上」）；点了以后那个词上屏。
- **JVM**：`PinyinUatTest.wordsThatMayFollowAfterACommit`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-27 [P1] [共用] 直接打字联想消失
- **前提**：B0，打出「今天」，候选栏显示联想。
- **操作**：点 h。
- **预期**：联想消失，候选换成 h 的候选。
- **JVM**：`PinyinUatTest.typingPutsTheWordsThatMayFollowAway`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-134 [P1] 点 × 收起这一次的联想
- **前提**：B0，打出「今天」，候选栏显示联想。
- **操作**：看候选栏右边；点 ×；再点 m i n g t i a n，空格。
- **预期**：联想时 ⌄ 左边有 ×（⌄ 仍在最右边，位置和打字时一样，见 TB-86），打字时（有编码）没有 ×；点 × 后联想收起，栏上回到工具栏，什么都没上屏也没删；「联想下一个词」设置还开着，「明天」上屏后照常给出联想。
- **JVM**：`BarUatTest.theCrossWithThePredictionsDropsThem`（联想时 ⌄ 在最右、× 在它左边，点了只请宿主收起联想、不改设置，也不再把前文告诉引擎；没有联想、有编码时没有 ×）；宿主那一边见 Rust `the_cross_puts_predictions_away_and_keeps_what_came_before`。
- **iOS**：FlowsUatHarnessTests.testTheNextWordsAndTheirCross。

### PY-160 [P1] 空格上屏联想词：开着时空格上屏联想词，后面不多空格
- **前提**：B0，**通用输入** 里打开 **空格上屏联想词**。空框。
- **操作**：点 j i n t i a n，点空格；等 1 秒，看候选栏（截图），点空格；看框；马上再点空格。清空，打 j i n t i a n，快速连点两下空格。关掉开关，回空框同样打「今天」，等 1 秒点空格。
- **预期**：开着时联想的第一个词画成首选的样子；空格后框里是「今天」加第一个联想词，后面没有空格；紧接着的那一下空格打出一个空格。快速连点两下的，框里是「今天 」（一个空格），没有上屏联想词，编码行是空的（联想刚出来的 0.3 秒里空格还是空格）。关着时空格收起联想、打出一个空格。码表里一样；码表自动上屏后紧接的那一下空格不取联想词（JVM）。
- **JVM**：ime-eval `PinyinUatTest.aSpaceTakesThePredictionShownThenTypesASpace`（真数据，经键盘的空格）+ app `BarThemeTest.theBarDrawsAsFirstTheOneItIsToldLeads`、Rust `a_space_takes_the_first_prediction_shown_a_while_only_with_the_switch_on`（快速连点两下）；设备上跑，快速连点那一步手工（adb 两次点按不一定在 0.3 秒内）。
- **iOS**：FlowsUatHarnessTests.testSpaceTakesTheNextWord。

### PY-169 [P1] 搜索框和普通框一样出联想、一样学习
- **前提**：B0。测试页的搜索框（`search`，回车是搜索）和普通文本框。
- **操作**：普通框打「你好」看联想；在搜索框点 j i n t i a n，点空格；看候选栏（截图）。在搜索框里打「你好」后接着打「你」，清空，共 4 次；回普通框打「你好」看联想（截图）。
- **预期**：搜索框里「今天」上屏后照样有联想；搜索框里打的 4 次学进了联想：普通框「你好」后面多出「你」（开始时没有）。网址、邮箱、数字框也和普通框一样学（引擎不再分框；号码、网址、邮箱本身不学是按内容，见 PY 的不学的那几条和 EN-32–35）。
- **JVM**：无（引擎里没有按框的学习标记了，从输入框说自己是搜索框到学进联想这整条只有设备上走得到）；设备上跑。

### PY-170 [P1] [共用] 手动加的句子：打到第 3 个音节出在第二位，打满就是普通候选
- **前提**：B0；**词库与短语 → 用户词库 → 手动添加的词** 里加「苍茫的天涯是我的爱」。
- **操作**：依次打 cangmang、cangmangde、cangmangdeti、cangmangdetianyashiwodeai，看候选。
- **预期**：cangmang（2 个音节）不出这句；cangmangde 起第二个是「苍茫的天涯是我的爱」，第一个照旧是解码的（「苍茫的」之类）；打满整句时它是解码出的普通候选，不重复出现。四个字的词（成语）打一半不出。
- **JVM**：`LongSentencesUatTest.itIsSecondFromItsThirdSyllable`；设备上走 PY-175。

### PY-171 [P1] [共用] 只打声母要 4 个音节；按偏的键不读，模糊音照设置
- **前提**：PY-170 的前提；**通用输入** 的 **模糊音** 里只勾 an ↔ ang。
- **操作**：打 cmd、cmdt、cangmangd，看候选；再打 canmande（an ↔ ang）。
- **预期**：cmd 不出这句；cmdt、cangmangd 第二个是它；canmande 也出（模糊音）。按偏的键读出的音节不出整句，滑行输入不出。
- **JVM**：`LongSentencesUatTest.byInitialsAloneItTakesFourAndFuzzyPairsReadIt`；设备上不跑。

### PY-172 [P1] 不记录的框、关了「我的输入习惯」、屏蔽或删掉以后不出；码表的拼音反查不出
- **前提**：PY-170 的前提。
- **操作**：在不记录的框（无痕模式的框）里打 cangmangdeti；长按这句选 **屏蔽**；或在用户词库里删掉它；码表里用拼音反查打 cangmangdeti。
- **预期**：这几处都不出这句；别的候选照旧。导入的句子，撤掉那次导入以后也不出。
- **JVM**：`LongSentencesUatTest.notWhereNothingIsLearnedNorBlockedNorDeleted`；设备上不跑。

### PY-173 [P1] [共用] 导入的句子排在自己的后面；只打声母时不出导入的；九键等要 4 个音节
- **前提**：PY-170 的前提，另外导入一个用户词库，里面有「苍茫的天空飘着云」。
- **操作**：打 cangmangdeti、cmdt；九键打 2264626433（cang mang de）和 226462643384（cang mang de ti）。
- **预期**：cangmangdeti 第二、第三是「苍茫的天涯是我的爱」「苍茫的天空飘着云」（自己加的在前，最多两条）；cmdt 只出自己加的；九键 4 个音节以前只出自己加的，到第 4 个也出导入的（大千注音每个键一个符号，和全拼一样 3 个）。双拼（自然码、小鹤）、九键、14 键、注音上自己加的照样在第二。导入的那句在 cangmangdeti 下选两次以后成了你的：cmdt 也出、排在别的导入的前面。同一句文字有两个读音时只出一次。
- **JVM**：`LongImportsUatTest.anImportedSentenceComesAfterThreeSyllablesOnDachenAndFourOnTheNineKeys`（:lib:ime-eval:uatTest，真数据：大千 3 个音节、九键 4 个）；设备上不跑。

### PY-174 [P1] 点了整句上屏；同一串键连选两次排第一，固定首位立刻第一；长按说为什么
- **前提**：PY-170 的前提。
- **操作**：打 cangmangdeti，点第二个的整句；清空，再来一次；第三次打 cangmangdeti 看候选；长按整句。另：打 cangmangdeti，长按整句选 **固定首位**。
- **预期**：点了整句全部上屏；连选两次后第三次它第一；长按菜单有 **固定首位**、**屏蔽**，为什么一行写「你词库里的句子，打了开头就给出」；固定后立刻第一。自定义短语照旧在它设的位置，表情在整句后面；常用词替换照旧在最前、整句在解码的第一个后面。另：打 wojuedecangmangde，先选「我觉得」，剩下的第二位照样是整句（整句要从剩下的第一个音节开始，先选「苍茫」后剩下的「的…」不补）。
- **JVM**：`LongSentencesUatTest.pickedItGoesInWholeAndTwiceGoesFirstAsPinnedAtOnce`（:lib:ime-eval:uatTest，真数据）+ `LearningMenuTest.eachTierHasItsReason`（「为什么排在这」的字）；设备上走 PY-175。

### PY-175 [P1] 设备上：手动加两句，打开头第二位出整句，点了上屏；三十多字的句子在候选栏上
- **前提**：B0；**词库与短语 → 用户词库 → 手动添加的词** 里加「苍茫的天涯是我的爱」和「今天晚上我们一起去海边看星星然后吃烧烤喝啤酒聊到天亮再回家睡觉」（31 个字），读音不填（按字自动标）。
- **操作**：测试页「普通文本」框打 cangmangdeti，看候选栏（截图），点「苍茫的天涯是我的爱」；清空，打 jintianwanshang，看候选栏（截图），点那句长的。
- **预期**：两次第二个候选都是加的那句（第一个是解码的）：9 个字的整句显示，31 个字的只显示开头加「…」（最宽占候选栏一半，至少 5 个字，只差一个字时不截；候选字号调大时字更少；序号和候选旁的注释也算在这一半里，开着时截得更短，注音只标在留下的字上、不标在「…」上，这两条只在 JVM 上断言），整句在候选栏上、不被挤进展开列表（看截图）；点了整句上屏。
- **JVM**：app `CandidateViewHolderTest.onTheBarALongCandidateButTheFirstShowsItsStartAndPicksWhole`、`.aCutCandidatesReadingsStopWhereItsCharactersDo`（截短的候选的注音停在留下的字上）、`.aCommentLeavesTheCutCandidateLessRoom`（注释算进半条宽度）；设备上照跑（从设置里加词、候选栏上的样子只有设备上看得到）。

## 长按候选

### PY-29 [P0] 屏蔽一个词
<!-- learning: U-82 -->
- **前提**：B0。
- **操作**：点 s h i，长按候选里的「是」，选 **屏蔽**，看确认框，按返回；再长按「是」选 **屏蔽**，确认；清空，再点 s h i。
- **预期**：确认框写明范围（以后打字、手写、语音、联想都不再出现「是」）；按返回只关菜单，键盘和打的字都在；之后候选里没有「是」。（测完在 **词库与短语 → 用户词库 → 屏蔽的词** 里恢复，或重置。）
- **JVM**：`ClipboardFavoritesUatTest.backClosesACandidatesMenuNotTheKeyboard`、`CandidateMenuUatTest.blockingAWordSaysWhereAndAsksFirst`（菜单、确认框写明范围（R.string.learning_block_everywhere）、确认后发出屏蔽；之后候选里没有「是」是引擎的事（学习的测试））；设备上不跑。

### PY-114 [P0] 屏蔽一个整句候选，组成它的字照常出
<!-- learning: U-82 -->
- **前提**：B0。
- **操作**：点 a z h i，找到几个字拼成的候选「啊之」（不是词库里的一个词），长按，看菜单；选 **屏蔽**，确认；清空，再点 a z h i；再分别点 a、z h i；然后在 **词库与短语 → 用户词库 → 屏蔽的词** 里恢复「啊之」，再点 a z h i。
- **预期**：菜单里有 **屏蔽**；屏蔽后 a z h i 下没有「啊之」，a 下有「啊」，z h i 下有「之」；屏蔽的词里列着「啊之 a zhi」；恢复后 a z h i 下又有「啊之」。双拼、九键打同样的拼音一样。
- **JVM**：`EngineCasesUatTest.aSentenceBlockedLeavesItsCharactersAndComesBackRestored`；菜单写成的字见 PY-29。设备上跑过（2026-11-08，emulator-5574）。

### PY-115 [P1] 表情、拆字、笔画查字、滑行的其他读法也能屏蔽
<!-- learning: U-82 U-28 -->
- **前提**：B0；表情候选、拆字开着；滑行那一步先在 **通用输入** 的 **在键上划** 里选 **滑行输入**。
- **操作**：点 d i a n z a n，长按候选里的表情 👍；点 u n v z i，长按「好」；点 u h s 后长按查出的一个字；点 u c h i c h u，长按拆出的「行」（多音字），屏蔽后再分别打 u c h i c h u、x i n g、h a n g 看；打开滑行，划 n-i-h-a-o，长按第二个候选（另一种读法的词）。每个都选 **屏蔽**、确认，再打一次同样的键看；表情屏蔽后重启输入法（杀掉进程再弹出键盘），再点 d i a n z a n；最后在 **屏蔽的词**（笔画查字的在页顶"码表里按码屏蔽的"里，写着"笔画查字"，码显示成笔画，如 u h s 是「一丨」）里逐个恢复，再打一次。
- **预期**：五个菜单里都有 **屏蔽**；笔画查字的确认写"打这串码不再出现"，在字卡下面写不下时换行、整句看得到，多打一笔、打拼音还出这个字；其余写"以后打字……都不再出现"。屏蔽后同样的键不再出它，表情重启输入法后也不出（👍🏻 这种码位比音节多的表情也一样），恢复后又出。拆字出的多音字「行」菜单里也有 **屏蔽**，按上方标的读音（xíng）屏蔽：拆字和打 xing 不再出它，打 hang 还出。
- **JVM**：`AsideBlockUatTest.anEmojiAndACharacterByStrokesAreBlockedFromTheKeyboard`（:lib:ime-eval:uatTest，真数据，经宿主的长按动作）；确认换行是 `CandidateMenuUatTest.theConfirmationOfABlockUnderACharactersCardIsReadWhole`。设备上跑过（2026-11-08，emulator-5574）。

### PY-116 [P1] [共用] 繁體下长按候选能屏蔽
<!-- learning: U-82 -->
- **前提**：B0；在状态面板（⋯）里切到 **繁體**。
- **操作**：点 g u o j i a，长按「國家」，选 **屏蔽**、确认；清空再点 g u o j i a；关掉 **繁体** 再点一次。
- **预期**：菜单里有 **屏蔽**，能用；屏蔽后繁體下 guojia 不再出「國家」（词库里另有一个本来就是繁体的「國家」，显示一样，一起屏蔽），简体下不再出「国家」（屏蔽记的是原文「国家」）。
- **JVM**：`EngineCasesUatTest.aCandidateHeldUnderTraditionalOutputIsBlockedAsTheEnginesWord`。设备上跑过（2026-11-08，emulator-5574；修之前菜单里没有屏蔽）。

### PY-117 [P1] [共用] 拼音下屏蔽的英文/拉丁词重启后还屏蔽着
<!-- learning: U-82 -->
- **前提**：B0；中英混输开着。
- **操作**：点 i p h o n e，长按候选「iPhone」选 **屏蔽**；杀掉进程再弹出键盘，再点 i p h o n e；在 **屏蔽的词** 里看它，恢复，再打。换成 w o d e i p h o n e 的「我的iPhone」再做一遍。
- **预期**：重启后不出「iPhone」，屏蔽的词里列着它；恢复后又出现。「我的iPhone」一样，单打 iphone 照常出「iPhone」。
- **JVM**：`EngineCasesUatTest.aLatinWordBlockedInPinyinStaysBlockedOverARestartTillRestored`，汉字夹英文的由 Rust `a_mixed_sentence_blocked_stays_so_over_a_restart_till_unblocked` 断言；设备上不跑。

### PY-31 [P1] [共用] 固定首位，再取消固定
<!-- learning: U-83 -->
- **前提**：B0。
- **操作**：点 s h i，长按第五个候选 C，选 **固定首位**；清空，再点 s h i；再在框里先打「他」，点 s h i；固定着时打开 **自定义短语** 看。然后回测试页点 s h i，长按排第一的 C，选 **取消固定**；清空，再打 s h i。
- **预期**：固定后两次 C 都排第一（固定不看前文），原来的第一个排第二，其余照原来的顺序往后挪一位；固定着时 **自定义短语** 里没有新增的一条。取消固定后 C 不再在第一位，第一个是原来的第一个（C 只用过固定前后那一次以内，不够换第一）。
- **JVM**：`PinyinLearningUatTest.pinnedFirstThenUnpinned`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-372 [P1] [共用] 删除固定过的你的词，固定一起取消
- **前提**：B0。打 n i h a o，先点「拟」再点「好」，做两遍，「拟好」成为你的词；长按它选 **固定首位**，清空后打 n i h a o 它排第一。
- **操作**：长按「拟好」选 **删除**；再打 n i h a o；在提示还在时点 **撤销** 另做一遍；删掉后杀掉进程再打一遍。再做一遍，这次在 **用户词库 → 自动学到的词** 里删。
- **预期**：删掉后「拟好」不排第一，**固定的词** 里没有它，重启后一样；撤销后它又是你的词、又排第一。词库自带的词长按 **忘掉学到的** 不动它的固定。
- **JVM**：Rust `a_word_of_the_users_deleted_takes_its_pins_and_comes_back_with_them`、`a_word_deleted_does_not_come_back_as_a_backups_pin`、`a_dictionary_word_forgotten_stays_pinned`；设备上手工跑。

### PY-32 [P1] [共用] 忘掉学到的
<!-- learning: U-82 U-84 -->
- **前提**：B0。打「他」，点 d l，记下第一个，选「点了」；清空输入框，点 **。**，打「他」，点 d l 选「点了」；再清空，点 **。**，打「他」，点 d l，确认第一个是「点了」。
- **操作**：长按「点了」，选 **忘掉学到的**；点 ⌫ 删掉拼音，再点 d l。
- **预期**：第一个回到一开始记下的那个，「点了」回到没选过时的位置（不在第二）。
- **JVM**：`PinyinLearningUatTest.forgettingWhatWasLearned`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-33 [P1] 长按候选的菜单只列适用的项
<!-- learning: U-82 -->
- **前提**：B0。
- **操作**：点 s h i，长按一个从没选过的字，看菜单；点空白处关菜单，点这个字上屏；再点 s h i，长按同一个字；按返回；再长按它，按返回关菜单后再按一次返回，最后再按一次。
- **预期**：第一次菜单里有 **屏蔽**、**固定首位**、**往后排**（它在第一页）、**为什么排在这**，没有 **忘掉学到的**（还没学到什么）、**删除**（只对你的词、导入的词）和 **取消固定**；第二次多了 **忘掉学到的**。第一次返回只关菜单，第二次收起键盘，第三次是 App 自己的返回。
- **JVM**：`CandidateMenuBackTest.backClosesTheMenuAloneAndTheKeyboardHiddenTakesItAlong`（返回关菜单、键盘收起时菜单一起关）、`KeyboardHalvesUatTest.theMenuListsOnlyWhatApplies`（uatTest，真数据：没选过的字菜单有屏蔽、固定首位、往后排、为什么排在这，没有忘掉学到的、删除、取消固定；选过一次后多了忘掉学到的）、`CandidateMenuUatTest.theMenuShowsTheRowsTheEngineGivesAndForgetOnceLearned`（菜单按引擎给的项写成这些字）；设备上不跑。

### PY-180 [P1] [共用] 往后排：第一页的词排到第 8 个以后，展开能点到，点了恢复
- **前提**：B0。
- **操作**：点 s h i，长按第一个候选 A，看菜单，选 **往后排**；看候选栏；清空，再点 s h i，点展开，找 A；长按第 9 个以后的一个候选，看菜单；收起，点 A 上屏；清空，再点 s h i。
- **预期**：菜单里有 **往后排**；选了以后第一页（前 7 个，按每页候选数）没有 A，原来第 2 到第 8 个往前补（第 8 个是粗俗词时跳过它，见 PY-37），A 在第 8 个，展开能看到；再打 shi 还是这样；第 9 个以后的候选菜单里没有 **往后排**；点 A 上屏的就是 A；之后打 shi，A 回到第一个。双拼、九键、14/18 键一样，只管这种键盘的这串键：`shide`、简拼 `s` 不受影响。
- **JVM**：`DemoteUatTest.pinyinPutsAWordPastThePageTillPickedAndAPinWins`、core `pinyin_typing::demote` 的 `one_ranked_right_past_the_page_goes_first_after_it_too`（准确位置）、补上来的不会是粗俗词 core `pinyin_typing::coarse` 的 `a_word_demoted_off_the_page_brings_no_coarse_one_onto_it`；设备上看 A 排在第 8 个（竖屏候选栏一屏能放 9 个以上时它仍看得见，这是对的）。

### PY-181 [P1] 往后排的提示条能撤销，为什么排在这写明，取消往后排
- **前提**：B0。
- **操作**：点 s h i，长按第一个候选 A 选 **往后排**，提示条上点 **撤销**；再长按 A 选 **往后排**；展开找到 A，长按它，看菜单，点 **为什么排在这**；再长按 A 选 **取消往后排**。再长按 A 选 **往后排**，展开点 A 上屏（往后排随之取消），清空，再点 s h i 长按 A 选 **固定**；工具栏 **⋯ → 清掉最近 → 最近 10 分钟**，确认；再点 s h i，长按 A，看菜单，点 **为什么排在这**。
- **预期**：提示条写「已把「A」往后排」，撤销后 A 回到第一个；第二次往后排后 A 的菜单里有 **取消往后排**、没有 **往后排**，为什么排在这写「你让它在这串键下往后排了，选它一次就恢复」；取消往后排后提示「已取消往后排「A」」，A 回到第一个。固定了的词菜单里没有 **往后排**；固定一个往后排了的词，往后排取消。固定和往后排同时在的词（选它取消了往后排，清掉最近把那次选撤了，固定还在）排第一，菜单里有 **取消固定**、没有 **取消往后排**，为什么排在这不写往后排。
- **JVM**：`DemoteUatTest.pinyinPutsAWordPastThePageTillPickedAndAPinWins`（:lib:ime-eval:uatTest，真数据）+ app `CandidateLearningMenuTest.aDemotionIsWordedDoneWithItsUndoAndSaidInWhy`（菜单和提示的字、不用确认）；设备上不跑。

### PY-182 [P1] [共用] 滑行打出的候选按学到的顺序排：固定、选过的、往后排，和点着打全拼一样
- **前提**：B0，**通用输入** 的 **在键上划** 里选 **滑行输入**。
- **操作**：点 x i a n，在候选里点「西安」上屏；再点一次 x i a n 点「西安」；划 x-i-a-n，看第一个；清空，划 n-i，长按第一个候选 A 选 **往后排**，看候选栏；清空，点 n i，看候选栏；清空，划 n-i，展开点 A 上屏；再划 n-i。
- **预期**：划 xian 第一个是「西安」（点着打两次学到的，滑行一样算）；划 ni 时第一个候选的菜单里有 **往后排**，选了以后 A 排到第一页后面；点着打 ni 也一样排在后面（同一串全拼）；划 ni 点 A 上屏以后再划 ni，A 回到第一个。滑行第一个后面多给的另外读法的词菜单里没有 **往后排**。双拼、九键上滑行也按全拼算。
- **JVM**：`DemoteUatTest.aGlideIsDemotedUnderItsFullPinyin`；设备上不跑。

## 学词

### PY-183 [P1] 编码行上纠过的音节颜色淡一些
- **前提**：B0；**纠错** 里的 **错拼和按偏的键** 开着（默认）。
- **操作**：全拼点 n、i、h、s（点在 s 的左边上，靠着 a）、o，看编码行；选「你」，看剩下的；清空，打 `zhonguo`；清空，打开模糊音 l↔n，打 `la`；清空，关掉模糊音，在 **通用输入** 的 **在键上划** 里选 **笔画/声调筛选**，再点 n、i、h、s（同样点偏）、o，在键上划一道横（一）。
- **预期**：`ni hao` 里的 hao 颜色比 ni 淡（主题里候选注释的颜色）；选了「你」后编码行 `你hao` 的 hao 仍是淡的；`zhonguo` 的 zhon 是淡的；模糊音读出的 `la`（那）不变淡；笔画筛选时划了「一」以后，编码行的 hao 仍是淡的。编码行放在输入框里时不变色。
- **JVM**：App `PreeditCorrectedTest.aCorrectedPieceIsInTheHintColour`、`CodeCorrectedUatTest.aCorrectedPieceIsGreyOnTheStripAndNotInTheField`（编码在输入框里时框里的编码不标色，栏上纠过的 hao 仍是提示色）（Robolectric）；设备上看一眼颜色。

### PY-34 [P0] [共用] 一段段选出的名字，上屏两次成为你的词，也进简拼
<!-- learning: U-06 U-60 U-20 U-43 -->
- **前提**：B0，输入框清空。点 w a n g x i a o m i n g，第一个是「王小明」；点 ⌫ 删光拼音，点 **。**，点 w x m，记下第一个候选，点 ⌫ 删光。
- **操作**：在候选里依次选「汪」「小明」（上屏「汪小明」），点 **。**；点 w a n g x i a o m i n g 看候选，再依次选「汪」「小明」，点 **。**；再点 w a n g x i a o m i n g 看候选；点 ⌫ 删光拼音，点 **。**，点 w x m。
- **预期**：第二次打时「汪小明」排第二（「王小明」第一）；第三次「汪小明」排第一。wxm 的第一个是它自己的词（和前提里记下的一样，不是「汪小明」「汪」「小明」），「汪小明」紧跟其后排第二。中间不要用 ⌫ 删上屏的字（马上删掉算撤回，见 PY-64）。
- **JVM**：`PinyinLearningUatTest.aNamePickedPieceByPieceTwiceIsAWordAndInItsInitials`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-37 [P1] [共用] 粗俗词默认不在第一页、不在联想
- **前提**：B0。
- **操作**：点 c a o，看候选第一页；清掉，再依次打 `caobi`、`caomeinv`、`saobi`、`dajiba`、`jiba`、`luoliao`；再打 `wocao`、`caomei`、`ticao`、`caoxin`、`ribi`；再打 `xiaojibazhi`、`yizhijibayuan`，看第一页。打 `caobi`，长按第一页的一个词选 **往后排**，看第一页；清空，再打一次。最后开着联想依次上屏「艹」「骚」「欧美」「成人」「亚洲」「国产」，每次看联想；再上屏「姑姑」「的」，看联想。另在拼音里打 `xiaojiba`，看第一页；到 **用户词库 → 手动添加的词** 加「小鸡吧」（xiao ji ba），再打 `xiaojiba`；删掉它，再打一次。
- **预期**：第一页都没有粗俗词，换了同音字的写法也没有（它们在后面的页里）；`wocao` 起的五个第一个候选照旧是「卧槽」「草莓」「体操」「操心」「日币」；`xiaojibazhi` 的第一页有「小鸡八只」、`yizhijibayuan` 的第一页有「一只鸡八元」（「鸡八」单独才算粗俗，数量、价钱里不算；不一定排第一）。`caobi` 把一个词往后排以后，第一页补上来的也不是粗俗词，再打一次还是这样。联想里没有色情的词：「艹」后面没有美女、欧美这类，也没有「你妈」（和它连起来是粗俗词，用户自己打过才有），「欧美」后面是「时尚」「风格」这类，「成人」后面有「教育」「高考」；「姑姑的」后面没有身体部位和色情的词。`xiaojiba` 第一页没有「小鸡吧」（它单独才算粗俗，「买只小鸡吧」这样的句子不受影响）；手动加了以后它排第一，联想里也可以出现；删掉后第一页又没有它。
- **JVM**：`PinyinUatTest.vulgarWordsAreNotOnTheFirstPage`、`PinyinUatTest.predictionsGoOnToNothingObscene`、**性能档位** 低档和高档都有「小鸡八只」「一只鸡八元」 `LexiconUatTest.whatIsSaidNearTheVulgarWordsComesFirstAsBefore`（:lib:ime-eval:uatTest，真数据）；把第一页的词往后排不会把粗俗词带上来 Rust `a_word_demoted_off_the_page_brings_no_coarse_one_onto_it`；单独才算粗俗的词（coarse.txt 里 `=` 开头的行）不联想 Rust `a_coarse_word_is_offered_neither_whole_nor_in_two_till_the_user_puts_it_in`，手动加了的在第一页、也联想 Rust `a_coarse_word_the_user_adds_comes_on_the_first_page_and_in_predictions`（自带的数据里没有哪个词后面会联想到它们，只能在这里断言）；设备上不跑。

## 改拼音

### PY-39 [P0] 点拼音那一行，在中间补一个漏打的字母
- **前提**：B0。
- **操作**：点 n i s h i w o z u i x i h u n d e（漏了 huan 的 a）；点拼音那一行里 `hun` 的 u 和 n 之间；点 a；点空格。
- **预期**：点完后拼音行里 u 和 n 之间出现一条竖线光标；补上 a 后拼音变成 `... xi huan de`，候选第一个是「你是我最喜欢的」；空格后框里是「你是我最喜欢的」。
- **JVM**：`HostCasesUatTest.aLetterMissedIsTypedWhereTheRowIsTapped`（点 hun 的 u 和 n 之间出光标，补 a 后 xi huan de、第一个「你是我最喜欢的」，空格上屏）；设备上不跑。

### PY-40 [P1] [共用] 在拼音中间退格
- **前提**：B0。
- **操作**：点 n i s h i w o z u i x i h u a n d e；点拼音行里 `shi` 的 i 后面；点 ⌫ 三下；点空格。
- **预期**：`shi` 被删掉，拼音是 `ni wo zui xi huan de`，光标在 ni 后面；框里是「你我最喜欢的」。
- **JVM**：`HostCasesUatTest.backspaceInTheMiddleOfThePinyin`（点 shi 后退格三下：拼音 ni wo zui xi huan de、光标在 ni 后，空格「你我最喜欢的」）；设备上不跑。

### PY-41 [P1] 空格键左右滑动移动拼音里的光标，长拼音跟着滚动
- **前提**：B0，**按键 → 滑动空格移动光标** 开着（默认）；先把 **按键 → 长按空格** 设为"无"（它默认是语音输入，长按后手指归语音）。
- **操作**：点一串很长的拼音，例如 w o x i a n g z h i d a o j i n t i a n w a n s h a n g w o m e n q u n a l i c h i f a n；按住空格键不松手，用约 4 秒、很慢地（每秒不到一个键宽）往左拖大约三分之一个屏宽。
- **预期**：开始拖以后（哪怕过了长按的时间才动）拼音行里的光标一格一格往前移，不弹出长按菜单，框里的光标不动；光标走到行的左边缘外时，这一行自动往右滚，光标一直看得见。用手指在拼音行上左右拖，也能滚动这一行。
- **JVM**：`KeyboardUatTest.aSlowSpaceDragMovesThePinyinCursorAndTheRowFollowsIt`（空格慢拖（过了长按时间才动）发 ←、不弹长按、框里不动，拼音行随引擎的光标滚动，手指拖行也滚；光标在拼音里怎么走是引擎的（HostCasesUatTest））；设备上不跑。

### PY-42 [P1] 点已选的字回去重选，退格撤销这次选择、不删字母
- **前提**：B0。
- **操作**：点 n i h a o，在候选里点单字「你」（拼音行变成 `你hao`）；点拼音行里的「你」；点 ⌫；再点 ⌫。
- **预期**：点「你」后光标停在「你」后面，候选第一个是「你」，后面是 ni 的别的字（泥、尼…）；第一次退格是撤销选择：拼音行是 `ni hao`，一个字母都没删，光标在 ni 后面；第二次退格才删字母，是 `n hao`。
- **JVM**：`HostCasesUatTest.aCharacterTakenIsGoneBackToAndBackspaceTakesThePickBack`（点「你」光标停在它后面、第一个是你，退格得 ni hao，再退格 n hao）；core `pinyin_typing::cursor` 的 `the_cursor_stops_at_the_pieces_and_backspace_there_takes_the_pick_back`；设备上不跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 TypingHarnessTests.testCodeRowTapAndHold（点「你」回去、行变高、退格 `ni| hao`）。
- **鸿蒙**：`harmony/tools/harness.sh` 的 TypingHarness/aTapOnAPickGoesBackToItAndBackspaceTakesItBack（经 N-API 的 moveCursor，不经画面上的点）。

### PY-349 [P1] [共用] 点已选的词换成一样长的：只换这个词，后面的不动
- **前提**：B0。
- **操作**：打 jintiantianqihenhao，点「今天」，再点「天气」（拼音行 `今天天气hen hao`）；点拼音行里的「今天」；点候选里另一个两个字的词（比如「金天」）；按空格。
- **预期**：点「今天」后光标停在它后面，候选第一个是「今天」，后面是 jintian 的别的读法和更短的词（金、今…）；换了以后拼音行是 `金天天气hen hao`，「天气」和剩下的拼音都没动；空格上屏「金天天气…」。
- **JVM**：`HostCasesUatTest.aPieceTappedIsSwappedForOneAsLongTheRestKept`（真数据）；core `pinyin_typing::cursor` 的 `one_as_long_picked_again_keeps_the_pieces_after_it`、`a_tap_on_a_piece_picked_lists_its_own_readings_the_one_picked_first`；设备上不跑。

### PY-350 [P1] [共用] 点已选的词换成更短的：后面选好的退回拼音
- **前提**：B0。
- **操作**：打 jintiantianqihenhao，点「今天」「天气」；点拼音行里的「今天」；点单字「金」。
- **预期**：拼音行是 `金tian tian qi hen hao`：「天气」退回拼音，接着从 tian 选。
- **JVM**：`HostCasesUatTest.aShorterOneLeavesThePicksAfterItToReadAgain`（真数据）；core `a_shorter_one_leaves_the_keys_after_it_to_read`；设备上不跑。

### PY-351 [P1] [共用] 光标在剩下的拼音最左边按 ⌫：撤销最后一次选择
- **前提**：B0；实体键盘或空格左滑。
- **操作**：打 jintiantianqi，点「今天」；按 Home（或在空格上向左滑到拼音最左边）；按 ⌫；再按 ⌫。
- **预期**：Home 后光标在「今天」后面；第一次 ⌫ 拼音行是 `jin tian tian qi`（今天退回拼音，没删字母）；第二次才删字母。
- **JVM**：`HostCasesUatTest.backspaceRightAfterThePicksTakesTheLastBackNoLetterGone`（真数据）；core `backspace_at_the_pinyins_start_takes_the_last_pick_back`、`backspace_on_a_piece_gone_back_to_takes_it_and_those_after_it_back`；设备上不跑。

### PY-352 [P2] [共用] 空格左滑过拼音最左边，一个个回到已选的词；九键、双拼一样
- **前提**：B0；另试 B0-九键、B0-双拼（小鹤）。
- **操作**：打 nihaozaijian，点「你好」「再」；在空格上慢慢向左滑，再向右滑回来。点拼音行里的「你好」，按分词；再按 Home（实体键盘），再按 End。九键打 64426 点「你」，点拼音行里的「你」，按 1，再按 ⌫。小鹤打 nihc 点「拟」或「你」，点它。
- **预期**：左滑先到 jian 的最左边，再滑一格回到「再」（候选换成 zai 的），再一格回到「你好」，到头停住；右滑依次回来，回到 jian 里面就是平常的光标。回到「你好」时按分词什么都不变，「再」还在；Home 到 jian 的最左边，End 到末尾，选好的都在。九键按 1 什么都不变，退格后是 `ni hao`（不删数字）；双拼点回去候选是 ni 的。
- **JVM**：core `pinyin_typing::cursor` 的 `steps_go_back_a_piece_at_a_time_and_forth_again`、`a_key_that_types_nothing_on_a_piece_gone_back_to_leaves_all_as_it_was`、`home_on_a_piece_gone_back_to_is_the_start_of_the_pinyin`、`the_nine_keys_go_back_to_a_piece_too`、`shuangpin_goes_back_to_a_piece_by_its_keys`、`a_key_typed_on_a_piece_gone_back_to_goes_in_after_it_the_pieces_after_it_dropped`、`a_letter_held_down_on_a_piece_gone_back_to_goes_in_after_it`；设备上不跑。

### PY-353 [P2] [共用] 笔画筛选选出的词，回去撤销时用掉的笔画也回来
- **前提**：B0；**在键上划** 选 **笔画/声调筛选**，**笔画筛选方式**「逐字」，**辅助码** 选「自然码」。
- **操作**：打 duanzhangshi，画 丿 丿，点「段长」；点拼音行里的「段长」；按 ⌫。清空，再打一遍、选「段长」，点拼音行里的「段长」，点候选栏的 **形**（不打辅助码），再点拼音行里的「段长」，按 ⌫。
- **预期**：两次拼音行都回到 `duan zhang shi 丿丿`，两笔都在，候选照它们筛（第一个「段长是」，没有「断掌是」）；第二次 **形** 在再点「段长」时就灭了。
- **JVM**：core `runtime::partial_picks` 的 `a_pick_gone_back_to_and_taken_back_returns_what_it_used`、打开 **形** 的 `an_aux_code_begun_changes_nothing_of_what_picks_used_up`；设备上不跑。

### PY-354 [P1] 点编码行放大，光标回到末尾恢复
- **前提**：B0。
- **操作**：打 nihaozaijian；点拼音行中间（hao 和 zai 之间）；接着打 m；点候选第一个；再打 nihao，点拼音行中间，按 End（或空格右滑到底），再打 a。清空，打 nihao，直接点拼音行的最右边，再打 a。另在深色主题、系统大字体下各点一次。编码行设成「嵌在键盘里」，打 nihao，长按第二个候选点 **往后排**，趁键盘上方「已把「…」往后排」还在，点编码行中间。再切到英文打 hel，点那一行的左边，再打 p。
- **预期**：点了以后这一行马上变高、字变大（行高约 44dp，字约 1.6 倍），候选栏和键盘整体往上让出地方，不盖键；光标在中间打字时一直大着；选词上屏、或光标回到末尾再打字，恢复原来的高度；光标本来就在末尾时点最右边，再打 a 时这一行就是原来的高度，不一直大着（三个平台都是）；深色主题下颜色照主题；系统大字体不影响这一行（字号固定）。iPhone 上候选栏一起变高；鸿蒙的键盘不变高，这一行向上长、盖住 App 底下一点（盖住的地方点了归键盘）。拼音长得一行放不下时，开头省略、结尾留着，点行尾光标落在拼音末尾附近（三个平台都是）。编码行放大时提示条跟着键盘上沿往上移，不盖住编码行，也不留空隙。英文的词在输入框里，点这一行不变大、不移光标，框里是 help。
- **JVM**：`CodeRowEditTest.aTapGrowsTheRowWhichStaysSoTillTheCursorIsAtTheEnd`（Robolectric）；提示条跟着键盘上沿 `NoticeLabelUatTest.theNoticeStaysOnTheKeyboardAsTheCodeRowGrowsAndShrinks`；`youmo-board` `code_row` 的 `the_row_grows_when_touched_and_stays_so_while_the_cursor_is_amid_the_code`。
- **设备**：手工看（截图 `dev/shots/reselect/`）。

### PY-355 [P1] 长按编码行左右滑：光标跟手，上方放大镜
- **前提**：B0；按键振动开着。
- **操作**：打 nihaozaijian；长按拼音行，不松手左右慢慢滑；松手。再长按拼音行，快速拖到最右端立刻松手，看行高，再打 a。清空，打 nihaozaijian，点「你好」后长按滑过「你好」。开着读屏时试一次。
- **预期**：长按后行放大，手指上方（iPhone、鸿蒙多半盖在候选栏上：键盘窗口上方放不下）出现圆角小窗，放大显示光标两边各 4 个字，光标是强调色的竖线；手指每跨过一个字母光标走一格、轻振一下（振动关着时不振）；小窗跟着手指左右走，不出键盘左右边；松手小窗消失、光标留在松手处，行仍是放大的；快速拖到末尾就松手也一样，再打 a 才恢复原来的高度。滑过已选的词时进入回去重选（候选换成那个词的）。读屏时这一行照旧读出，移光标用空格滑动或方向键。
- **JVM**：`CodeRowEditTest.aFingerHeldMovesTheCursorStepByStepUnderAMagnifierGoneAsItLifts`、`CodeRowEditTest.movedToTheEndAndLiftedBeforeTheAnswersTheRowStaysGrown`（快速拖到末尾）（Robolectric）；`code_row` 的 `the_magnifier_shows_a_few_each_side_of_the_cursor`、`the_magnifier_goes_above_the_row_where_there_is_room_and_else_below_it`。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 TypingHarnessTests.testCodeRowTapAndHold（长按从头滑到尾，放大镜 ` hao|`，松手收起；不经 UIKit 的手势识别）；`testLongCodeRow`（长拼音开头省略，点行尾落在末尾附近；读屏激活不动光标）。
- **设备**：手工看（截图 `dev/shots/reselect/`）。

### PY-43 [P1] 笔画查字里改笔画
- **前提**：B0。
- **操作**：点 u h p（漏了第二笔竖 s）；点拼音行里 `一` 和 `丿` 之间；点 s。
- **预期**：点完后 `一` 后面出现竖线光标；补上 s 后这一行是 `u一丨丿`，候选里有「才」「本」「村」等。
- **JVM**：`HostCasesUatTest.aStrokeMissedIsTypedWhereTheRowIsTapped`（点「一」后补 s：u一丨丿，候选有才、本、村）；设备上不跑。

## 拆字、表情候选、自带短语、滑行

### PY-44 [P1] 拆字：u 后打各部分的拼音
- **前提**：B0。
- **操作**：点 u n i u n i u n i u；看候选；点 ⌫ 删光，点 u j i n j i n j i n。
- **预期**：第一串的候选最前面是「犇」，上方标着读音；第二串最前面是「鑫」。九键、14 键、18 键见 PY-176。那几种键盘上点了 U 又没打部件、直接按空格上屏「U」的，再退格删掉它，前面选的字照样算用过（只在 JVM 上断言）。
- **JVM**：Rust `a_word_before_a_lone_u_put_in_stays_learned_as_the_u_is_deleted_and_none_follows_it`、`PinyinUatTest.chaiziByTheParts`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-45 [P1] [共用] 拆字开着时，不是部件的照常当拼音
- **前提**：B0。
- **操作**：点 u s b，看候选。
- **预期**：usb 照常当拼音/英文打，没有拆出的字。（关掉拆字由 PY-19 管。）
- **JVM**：`PinyinUatTest.notPartsArePinyinAsEver`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-176 [P1] 九键：长按 8 选 U，按数字打各部分
- **前提**：B0；**输入法 → 拼音** 的 **键盘** 选「九键」。
- **操作**：测试页「普通文本」框，长按 8，手指滑到 U 上松开，看编码行；点 6 4 8 6 4 8 6 4 8（niu niu niu），看候选（截图），点「犇」；清空，长按 8 选 U，点 7 4 8 4 7 4 8 4 7 4 8 4（shui shui shui），看候选（截图）；清空，长按 8 后直接松手；再到 **通用输入** 关掉 **拆字**，回来长按 8 选 U，看框里。
- **预期**：选 U 后编码行是 `U`，候选只有一个「U」；niuniuniu 首选「犇」，编码行 `U niu niu niu`，点了框里是「犇」；shuishuishui 首选「淼」。长按后直接松手打的是首选 8（不进拆字）。关掉拆字后选 U 框里就是「U」，没有编码行。JVM 上还有：每个分组会话的 U 是自己的码，打字中途换到别的分组键盘再选 U 也进那个键盘的拆字；用户自己分组的键盘按它的分组查；拆字关着时 U 原样上屏。
- **JVM**：Rust `full_pinyin_on_the_nine_keys_finds_each_spelling_by_its_digits`、Rust `the_chaizi_marker_is_a_u_at_the_start_alone`；app `T9KeyboardTest.theLongPressedUIsChaiziOfTheNineKeysSession`、`GroupedKeyboardTest.theKeyListsUIsChaiziOfTheKeyboardsSession`；`ChaiziAllKeyboardsUatTest.niuniuniuAndShuishuishuiOnEveryGroupedKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上跑。
- **iOS**：BoardsUatHarnessTests.testUOnTheNineKeys。

### PY-177 [P1] 14 键、18 键：长按 UI / U 选 U；首选还是数字
- **前提**：B0；**输入法 → 拼音** 的 **键盘** 先选「14 键」，后选「18 键」。
- **操作**：两种键盘上各：看带 U 的键的角标；长按它看弹出，选 U，按各部分的键打 niuniuniu（14 键：BN UI UI BN UI UI BN UI UI；18 键：BN IO U ×3），看候选（截图）；清空，同样打 shuishuishui。
- **预期**：角标和长按首选仍是数字（14 键 4、18 键 5），长按弹出里有 U；选 U 后编码行 `U`；niuniuniu 前三个里有「犇」（全拼首选就是），shuishuishui 有「淼」。拆出的字按各拼法里常用的在前，最多 16 个。JVM 上还有：同一串键对着几种拼法时每种拼法的首字排前面、一个字只出一次；首字第一、前三的比例在 :lib:ime-eval:uatTest 里量，低于下限就失败。
- **JVM**：Rust `same_keys_offer_each_character_once_by_its_place_in_its_spelling`、`the_weight_orders_characters_otherwise_alike`、`input_longer_than_any_spelling_or_of_no_key_finds_nothing`、`a_custom_grouping_is_keyed_by_its_own_groups`、`cuts_are_whole_syllables_two_to_four`；`ChaiziAllKeyboardsUatTest.niuniuniuAndShuishuishuiOnEveryGroupedKeyboard`、`.aKeyAfterUTakesNextToNoLongerThanWithChaiziOff`（:lib:ime-eval:uatTest，真数据）、youmo-eval 的 `data-check`（真数据：每种键盘上拆出的字排第一、排前三的比例不低于下限）；设备上跑。

### PY-178 [P1] [共用] 分组键盘的拆字：音节栏筛、回车、退格退出、U17、打字中途选 U
- **前提**：B0；**键盘** 选「九键」。
- **操作**：长按 8 选 U，打 6 4 8 6 4 8，看候选，在左边音节栏点 mi，再看候选；按回车，看框里；清空，选 U 打 6 4 8，按 ⌫ 三次，看编码行，再按 ⌫；选 U 后直接点 1 7（数字键盘或长按）；打 6 4 4 2 6（nihao）再长按 8 选 U。
- **预期**：点音节后只留下这一段是这个音节的字；回车上屏 `U` 加不选 U 时这串键回车会上屏的拼音（不是编码行上部件的全拼），不出乱码；⌫ 删到只剩 `U`，再按一下编码行清空、退出拆字；U 后直接打数字，U 和数字一起上屏（`U17`）；打字中途选 U，先上屏首选「你好」再打出 U。拆出的字和「U」加普通拼音拼出的不学进词库，U 后选的词典词（U盘）照学，学习记录里没有拆字标志；屏蔽过的字不出；自定义长按项里的拆字标志字符不进拆字。
- **JVM**：Rust `a_letter_typed_as_itself_keeps_only_spellings_with_it_there`、`a_syllable_taken_off_the_bar_keeps_only_spellings_with_it_there`、`a_spellings_syllables_show_where_each_ends_in_the_input`；设备上不跑（PY-176 截图已覆盖进拆字）。

### PY-179 [P1] [共用] 关掉简拼：只打声母不出词，最后一个音节没打完照旧
- **前提**：B0；**通用输入 → 拼音（全拼、双拼、九键）** 里关掉 **简拼**。
- **操作**：全拼打 `zg`，看候选；清空，打 `zhongg`；清空，打 `cmd`（先在 **常用词** 里加「苍茫的 → 沧海」）；换双拼乱序17，打一次「相反」（x c f n）上屏，再打 x f，看候选；换回全拼打 `zhongguo`。最后打开 **简拼** 再打 `zg`。
- **预期**：关着时 `zg` 的候选里没有「中国」；`zhongg` 第一个是「中国」；`cmd` 不出「沧海」；乱序17 的 x f 不出「相反」；`zhongguo` 和开着时一样。打开后 `zg` 第一页有「中国」。旧备份恢复后这一项是开着的。
- **JVM**：Rust `without_initials_alone_only_the_last_key_reads_as_one`（全拼）、`without_initials_alone_no_key_reads_alone_but_the_last`（双拼）、`without_initials_alone_the_grouped_keys_read_one_only_at_the_end`（九键、18 键和双拼 18 键）、`EngineOptionsTest.abbreviationsAreOnTillSetAndSavedOff`；ime-eval `AbbreviationsUatTest.offNoKeyboardOffersAWordByItsInitials`（:lib:ime-eval:uatTest，真数据，全拼、九键、18 键、自然码、小鹤 18 键和九键、乱序17）；设备上不跑。

### PY-46 [P1] 表情候选
- **前提**：B0。
- **操作**：点 d i a n z a n，看候选；点「👍」。
- **预期**：第三个候选起有「👍」（第一个是文字）；点后框里是「👍」；再打 dianzan，👍 没有被学成排在第一。表情名字不是第一个候选、但在前五个里时也给出（`mao` 第一个是「毛」时也出 🐈）。
- **JVM**：`PinyinUatTest.anEmojiCandidateIsNotLearnedFirst`（:lib:ime-eval:uatTest，真数据）；`AsideNamesUatTest.anEmojiNameNotFirstStillBringsIt`（app，经 Rust 宿主的小数据：毛第一、猫第二，出 🐈）；设备上不跑。

### PY-48 [P1] [共用] 自带的日期、时间、星期
- **前提**：B0。
- **操作**：点 r q，看候选；点空格；再点 s j 看候选，点 ⌫ 删光；点 x q 看候选。
- **预期**：rq 的第一个候选是「日期」，后面是今天的日期（如「2026年10月17日」「2026-10-17」「二〇二六年十月十七日」），再后面是农历（如「农历丙午年九月初八」）；空格后框里是「日期」；sj 第二个起是现在的时间（如「09:05」「09时05分」）；xq 第二个起是「星期六」「周六」这样的今天的星期。
- **JVM**：`PinyinUatTest.theDateTimeAndWeekdayBuiltIn`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-49 [P1] [共用] 删掉一条自带短语，在自定义短语里能再打开
- **前提**：B0。
- **操作**：点 r q，长按「2026-10-17」那样的日期候选选 **从自定义短语中删除**；点 ⌫ 删光再点 r q；去设置的自定义短语里看 `rq`，打开那一条，回测试页再点 r q。
- **预期**：删后 rq 不再出这一条（另两条日期还在）；自定义短语里它是一条关闭的短语；打开后又出现。
- **JVM**：`PinyinUatTest.aBuiltInPhraseDeletedIsOneTurnedOffInTheCustomPhrases`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-50 [P1] 全拼滑行
- **前提**：B0-设置，**通用输入** 的 **在键上划** 里选 **滑行输入**（默认关），回测试页。
- **操作**：手指按在 n 上，不抬手依次划过 i、h、a、o，在 o 上抬起；看候选；点 ⌫ 删光，再划 w-o，接着划 m-e-n，看候选，删光；再划 n-i-h-a-o，点第一个候选后面那个另一种读法的词（例如「鸟」）。再把 **候选词注音** 选「拼音」，划 y-i-n-h-a-n-g，看「银行」上方。
- **预期**：划的时候画出线；抬手后拼音行是 `ni'hao`（滑行的拼音用 ' 分开，见 docs/pinyin.md），候选第一个是「你好」，后面跟着另外读法的词（如「鸟」）；划 wo 再划 men 后候选有「我们」；点另一种读法的词后框里是那个词（例如「鸟」），拼音行清空。划 yinhang 后「银行」上方是 yín háng（按划出的读音，不是 yín xíng），后面另外读法的词按它们自己的字注音。
- **JVM**：`PinyinUatTest.pinyinGlide`（滑出的拼音和候选、点另一读法，真数据）、`GlideUatTest.pinyinsGlideIsDrawnAsTheFingerGoes`（划的时候画出线，Roborazzi 金图）；设备上不跑。

### PY-52 [P1] [共用] 关掉自带的日期时间
- **前提**：B0-设置。
- **操作**：进 **通用输入** 关掉 **自带的日期时间**；回测试页点 r q 看候选，点 ⌫ 删光；点 x q 看候选，点 ⌫ 删光；打 r i q i 看候选，删光。回设置打开 **自带的日期时间**，再点 r q。
- **预期**：关掉时 rq 没有日期、xq 没有星期（这两条才说明开关起作用），riqi 有「日期」但后面没有今天的日期（按词触发的也关了；双拼、九键、码表走同一个开关）；打开后 rq 又有今天的日期（见 docs/words.md）。
- **JVM**：`PinyinUatTest.theBuiltInDatesTurnedOff`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

## 导入的分组键盘

### PY-153 [P1] 导入的 17 键（H 和 JK 并成一键）用在拼音上，按自己的分组打字
- **前提**：B0；没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-k17-1.0.layout`（App 的 18 键把第 2 行的 H 和 JK 并成一个 HJK 键）。
- **操作**：**设置 → 外观 → 布局 → + → 导入布局文件** 选它，点 **导入**；在「现在就用在」里勾 **拼音**，点 **确定**；回测试页点「普通文本」框，依次点 BN、IO、HJK、A、IO，每个键点在要打的那个字母那边（BN 点右半 N、IO 先点左半 I、HJK 点最左的 H、A 点中间、IO 再点右半 O），看候选，点「你好」；清空，长按 U 键选 U，点 BN IO U 三遍（niu niu niu），看候选（截图），点「犇」；再到 **按键 → 按键字符和快捷键** 点「UAT 17 键」，点 HJK 看长按菜单。
- **预期**：确认框里没有「……是 18 键的键……」的提醒（HJK 用的是自己的键名 `uat-k17/hjk`）。「现在就用在」里有拼音和双拼，没有英文。键盘是导入的 17 键：第 2 行是 A、SD、FG、HJK、L 五个键，没有单独的 H、JK 键。首选是「你好」（两个以上字母的键按点在哪边加权，和 App 的 18 键一样），点了框里是「你好」。选 U 后编码行是 `U`，niuniuniu 前三个里有「犇」（按导入键盘自己的分组查），点了框里是「犇」。HJK 的长按菜单里有 h、j、k。
- **JVM**：ime-eval `CustomGroupsUatTest.theSeventeenKeysTypeNihaoByTheirOwnCodes`（真数据）；app `GroupedKeyboardOwnGroupsTest.theKeyListsUIsChaiziOfTheOwnGroupsSession`；设备上留作冒烟（导入、画出来、码送到引擎、选 U 进拆字）。

### PY-154 [P1] 重排的 18 键用在拼音上：按它自己的位置画，打字和学的词跟 App 的 18 键一样
- **前提**：B0；导入了只换了键的位置、分组还是 18 键那些组的布局（比如 Q 和 WE 换位的 `uat-k18-swapped-1.0.layout`），用在拼音上。
- **操作**：用拼音打几个词，选不是第一个的候选；把拼音的 **键盘** 换回「18 键」，再打同样的键。
- **预期**：键按导入的布局画（WE 在 Q 左边）；每个键打的是它那组字母，跟 App 的 18 键上同一组的键一样；换回 App 的 18 键后，刚才选过的词照样排在前面（学的词记在同一处）。
- **JVM**：ime-core `NineKeyLettersCustomTest.theBuiltInGroupsInAnotherOrderAreThatKeyboardAndItsRecord`（同样的码、同样的记录）；app `GroupedKeyboardOwnGroupsTest.theEighteenKeysRearrangedAreDrawnAsWrittenAndTypedAsTheEighteenKeys`；设备上不跑（换位的样子由 SP-51 在设备上看）。

### PY-155 [P1] 打字时换成另一种分组的键盘：没选的拼音清掉，用新键盘从头打
- **前提**：B0；导入了两个自己分组的布局（比如 17 键和另一种 17 键），两个都在 **外观 → 布局** 点它 → **用在…** 勾了 **拼音**（这样都在拼音的 ⋯ → 切键盘 里），拼音用其中一个。
- **操作**：在第一个键盘上打 nih（不选候选）；打字时从工具栏 **⋯ → 切键盘** 换成另一个；先点一下退格，再点新键盘上的一个字母键。
- **预期**：换的时候没选的拼音直接清掉，不上屏，拼音栏和候选栏都空（同 LC-14）；退格删的是框里的字；字母键从新键盘的分组开始打。
- **JVM**：清掉见 LC-14 的 `StuckBarUatTest.aKeyboardSettingChangedMidPinyinDropsIt`。下面这些守着引擎：键盘的分组在编码还没清时变了，也不按新的分组去读旧的编码：ime-core `OwnKeysTurnTest`（什么键等、什么键换）；app `OwnKeysTurnChainTest.anotherGroupingShownWhileTypingTakesOverAtItsFirstKey`（两个自己分组的键盘各自显示、点键，经真的 KotlinHost 到真引擎：退格、上屏、新键盘接着打）、`KotlinHostOwnKeysTest.otherGroupsWhileTypingCommitTheCodeAtTheirFirstCode`、`aBackspaceAfterOtherGroupsAreToldTakesFromTheCodeTyped`、`otherGroupsLeaveTheFieldsComposingTextAlone`、`EngineBridgeTest.theConfigReadAgainKeepsTheGroupsTypedOnTillTheOthersFirstCode`（换了还没打时改设置也不丢）；设备上不跑：要导入两个自己分组的布局再在 ⋯ → 切键盘 里换，脚本没在 0.6.1 写，留到 0.6.1 之后。

### PY-156 [P2] 跨两行的字母键：上下两半都和旁边的键算挨着，点在边上纠，点在正中不改
- **前提**：B0；没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-k17-tall-1.0.layout`（UAT 17 键的 HJK 往下跨两行（`rows="2"`），在第 2、3 行中间：上半在第 2 行挨着 FG，下半在第 3 行挨着 BN 和 M）；导入它并用在拼音上（同 PY-153）。**纠错** 里的 **错拼和按偏的键** 开着（默认）。
- **操作**：在「普通文本」框点 FG 键靠右边缘（离 HJK 近的那一侧，从左边量键宽的 90% 处），再点 A，看候选，删光；FG 点在正中再点 A，看候选，删光；第 3 行的 BN 键靠右边缘（贴着 HJK 的下半）点，再点 A，看候选，删光；BN 点在正中再点 A，看候选。
- **预期**：FG 点在靠 HJK 的边上时候选里有 ha 的字（如「哈」），FG 正中点时没有，只有 fa、ga 的字（如「发」「嘎」）。BN 点在靠 HJK 下半的边上时候选里也有「哈」：HJK 跨到第 3 行，和 BN 左右挨着（以前只按键的中心算，它只算第 2 行的键，BN 点到它边上也不读成 h）；BN 正中点时只有 ba、na 的字。
- **JVM**：ime-core `KeyBoxesTest.theKeysAroundAKeyAreThoseBesideItAndThoseAboveAndBelowOverlappingIt`（跨两行的键在两行里都和旁边的键挨着；只查几何，不查候选）；候选在设备上手工看（`manual:`）。

## 学习的规则

这一节每条对应 docs/pinyin.md「输入法怎样学你的词」的一条规则，用到的词在 `lib/ime-eval/data/learn-ux/` 的场景里按真实数据核过。写法：

- "打「X」""接着打「X」"：用拼音打出 X 上屏，不删前面的字；X 就是接下来的前文。
- "点 **。**"：句号后面算没有前文，用它从"没有前文"重新开始，也把前后两次上屏隔开。
- 除了 PY-64，不要用 ⌫ 删掉上屏的字：上屏后马上删掉算撤回，删掉的不学。

### PY-54 [P0] [共用] 同一个前文后面，选一次排第二，连着选两次排第一
<!-- learning: U-02 U-10 -->
- **前提**：B0。
- **操作**：打「他」，点 d l 看候选，选「点了」；清空输入框，点 **。**，打「他」，点 d l 看候选，选「点了」；再清空，点 **。**，打「他」，点 d l。（不清空时前面是「他点了他」，前文不同，第一个会是别的词。）
- **预期**：第一次的第一个记作甲（不是「点了」）；第二次是「甲、点了」（选一次只排到前面）；第三次是「点了、甲」。
- **JVM**：`PinyinLearningUatTest.afterTheSameWordsPickedOnceIsSecondTwiceFirst`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-64 [P1] [共用] 选错了马上删，删掉的不算，重打的算改选
<!-- learning: U-03 D2 -->
- **前提**：B0。
- **操作**：打「他」；点 d l 选「带领」；点 m a 点空格（上屏「吗」）；点 ⌫ 三下删掉「带领吗」；点 d i a n l e m a 选「点了吗」，点 **。**；打「他」，点 d l 看候选，选「点了」，点 **。**；打「他」，点 d l。
- **预期**：第一次「他 dl」第一个不是「点了」，「点了」在「带领」前面（「带领」被删掉不算用过，重打的「点了吗」算在 dl 下改选了一次「点了」）；再选一次「点了」后，它排第一（和重打那次连着两次）。（不用「给」后的「打了」：词库现在在「给」后面就把「打了」排第一，选它不算改选。）
- **JVM**：`HostReplayUatTest.aSentenceTypedBeforeIsNotToldAfterTheAppsOwnCommits`（整条操作；回放和设备一样（上屏后不告诉引擎前文，dev/design/fcitx-s3-report.md））；设备上不跑。
- **光标挪回去改**：打「他」，点 d l 选「带领」，点 m a 选「吗」；点一下「带领」后面，点 ⌫ 两下，打 d i a n l e 选「点了」：和上面一样算改选。后面的字变了、选着一段字、看不到后面的字的输入框、应用自己改过文字的，不算改选，只算用过。
- **共用**：Rust `a_word_gone_back_to_and_typed_again_is_learned_as_chosen_there`、`a_word_typed_where_the_field_is_not_surely_the_same_is_only_used`、`the_cursor_at_the_front_of_a_text_is_no_field_sent`；选着字打的词、删掉选中的字以后再删的词也照样算删掉：`a_word_typed_over_a_selection_and_deleted_is_not_used`、`only_the_first_backspace_takes_a_selection`。
- **鸿蒙**：harness `CommonHarness/aWordGoneBackToAndTypedAgainIsLearnedAsChosenThere`。
- **iOS**：PanelsHarnessTests.testAWordGoneBackToAndTypedAgainIsLearnedAsChosenThere、testWhatFollowsNotShownIsNotTakenForDeleted（输入框不给看光标后面的字时，挪光标不把后面的词当成删了）、testBackspacesAfterASelectionsAreCounted。

### PY-68 [P1] 删除、屏蔽、固定都能当场撤销
<!-- learning: U-82 -->
- **前提**：B0。
- **操作**：点 s h i，长按「是」选 **屏蔽**，确认；马上点键盘上方提示里的 **撤销**；点 ⌫ 删掉拼音，再点 s h i。再长按「是」选 **屏蔽**、确认，这次不点撤销，接着点 a。
- **预期**：选 **屏蔽** 后，**确定屏蔽** 不在刚才点的那一行（中间隔着 **取消**）；屏蔽后键盘上方（候选栏和拼音行以上，不盖候选）出现一条圆角提示"已屏蔽「是」"，右边是 **撤销**；撤销后候选里又有「是」，**屏蔽的词** 里没有它。第二次点了 a，提示马上收起（不等 3 秒）。
- **JVM**：`CandidateMenuUatTest.aBlockIsTakenBackOnTheSpot`（确定屏蔽不在屏蔽那一行（中间隔着取消）；提示「已屏蔽「是」」带撤销，撤销发出 Undo；再打字提示马上收起；图）；设备上不跑。

### PY-69 [P1] 为什么排在这
<!-- learning: U-81 D26 -->
- **前提**：B0。打「他」，点 d l 选「点了」；接着打「他」，点 d l 选「点了」；接着打「他」，点 d l，候选第一个是「点了」，第二个记作甲。
- **操作**：长按「点了」选 **为什么排在这**；点键盘上菜单外的地方关掉菜单（这一下只关菜单，不打字；不点键盘上面的网页空白，那一下归应用，网页会让框失去焦点），再长按甲选同一项；点里面的复制给开发者，到「长文本」框粘贴看。
- **预期**：「点了」写的是"在这个前文后面连着选过两次"；甲写的是"最近在这串键下用过 N 次"或"词库自带的顺序"；复制出的内容有 dl 的候选和次数，没有「他」这个前文的字，也没有别的词。
- **JVM**：`CandidateMenuUatTest.whyItIsThereAndTheReportCopied`（「为什么排在这」按引擎给的理由写；复制给开发者把引擎的报告放上剪贴板。报告里有什么是引擎的事）；设备上不跑。

### PY-361 [P1] 近几年的新词和常用词一起排，稍微靠前一点
- **前提**：B0，没有学过词。
- **操作**：点 f e n d i 看候选，长按「芬迪」选 **为什么排在这**；删掉拼音，点 c h e n g w e i 看候选。
- **预期**：`fendi` 是「粉底、芬迪、坟地」：新词加了一点分，排到不常用的同音词前面。`chengwei` 前两个照旧是「成为、称为」，新词「橙味」在它们后面：常用得多的词还在前。「为什么排在这」写"词库自带的顺序"，不分新词、常用词。
- **JVM**：`LexiconUatTest.newWordsGoAmongTheCommonOnesALittleAhead`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-363 [P1] [共用] 错字词没有了，它的编码给出对的词
- **前提**：B0，没有学过词。
- **操作**：依次打 z i y i、c u o b u j i f a n g、x u e f o l a n、g a n a、j i a n a，每次看完删掉；再打 p i、g a、e n、l e、w u；切到五笔 86 打 r c r g、r u r g；切到五笔拼音打 f e n g f u d u o c a i。
- **预期**：`ziyi` 的前五个里没有「自已」，后面几个的第一个依次是「猝不及防」、「雪佛兰」、「戛纳」、「戛纳」。错的写法还可能由单字拼出来，排在后面。五笔 `rcrg` 没有「拚搏」，`rurg` 有「拼搏」；五笔拼音里没有「丰富多采」。单字也一样：`pi` 没有「被」，`ga` 的「嘎」在「夹」前面；`en` 的「嗯」在「唔」前面，「唔」标 ńg、「嗯」不标；`le` 的「嘞」标 lei；`wu` 的「唔」不标。
- **JVM**：`LexiconUatTest.wrongFormsAreGoneAndTheirCodesGiveTheRightOnes`、`aCharactersReadingsAreTodays`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-72 [P1] 不再联想（前文是模型切出的最后一词：整词选的「你好」可能记在「好」后面）
<!-- learning: U-72 -->
- **前提**：B0。点 n i h a o 空格，记下联想里一个词 B。
- **操作**：长按 B，选 **不再联想**；点 **。**，再点 n i h a o 空格；点 **。**，点 B 的拼音看候选；打开 **用户词库** 的"屏蔽的词"，点页顶那一行。
- **预期**：「你好」后面的联想里不再有 B；打 B 的拼音时 B 照常在候选里；"屏蔽的词"页顶有"不再联想的搭配：1 个 ›"，点进去列着这一对，记在模型切出的最后一词下面：「你好」没被切开时是 你好 → B，列表写「不再跟在「你好」后面联想」；被切成 你|好 时是 好 → B，列表写「不再跟在「好」后面联想」。两种切法都算对，点一下能恢复；"不再联想的搭配"在用户词库里紧挨着"屏蔽的词"。
  因为选过又出现的联想（整词打出后选过、已掉出联想前 30 的）再关掉，手工难造，由 lib/engine-rs 的 parity/session 金样管。
- **JVM**：`PinyinUatTest.aWordNoLongerOfferedAfterAnother`（:lib:ime-eval:uatTest，真数据：联想里没了、照常能打、记下了一对）、`WordsPagesUatTest.aPredictionTurnedOffListedUnderBlockedAndTakenBack`（"屏蔽的词"页顶"不再联想的搭配：1 个 ›"，点进去写「不再跟在「你好」后面联想」，点一下恢复；用户词库里紧挨着"屏蔽的词"）；设备上不跑。

### PY-73 [P1] [共用] 框里原来就有的字也算前文
<!-- learning: U-50 -->
- **前提**：B0。在「句子」框打「他」，全选、复制；回「普通文本」框，长按粘贴「他」（粘贴不经过打字）。
- **操作**：点 d l 选「点了」；在框末尾再粘贴一次「他」，点 d l 选「点了」；再粘贴一次「他」，点 d l。
- **预期**：第一个是「点了」（粘贴进来的「他」和打出的一样当前文）。
- **JVM**：`PinyinUatTest.textAlreadyInTheFieldIsTheWordsBefore`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-75 [P1] 聊天框发出消息后，学习算没有前文
<!-- learning: U-53 -->
- **前提**：B0，点「聊天」框。在框里点 d l 选「带来」，点 **。**；这样做三次（「带来」用过，后面选两次的「大量」才不会按第 3 条到处排第一，见 docs/pinyin.md「候选怎么排」）。先不发出。
- **操作**：接着打「他」，点回车，连同前面的字一起发出；点 d l 选「大量」，发出；打「他」，发出；点 d l 选「大量」，发出；回到空的「普通文本」框打「他」，点 d l。
- **预期**：「普通文本」里「他 dl」下长按「大量」选 **为什么排在这**，不写"在这个前文后面连着选过两次"：发出消息后接着打的不算在「他」后面（两次「大量」都学在"没有前文"下）。「大量」排第一也可以（dl 下用过两次的词靠前），只要不是因为「他」后面学到的搭配。写好放了半小时以上才发出的也算发出，之后不管点什么键（⌫ 也好、接着打字也好）都不会把发出的字当成删掉、不学（只在 JVM 上断言）。
- **JVM**：Rust `a_field_emptied_of_what_was_written_is_cleared_and_has_no_context`（放多久都算发出，自己删光的不算）、`HostCasesUatTest.wordsSentFromAChatBoxAreLearnedWithNothingBefore`（整条操作，他 dl 下「大量」的排位原因不是「在这个前文后面选过」）；设备上不跑。

### PY-343 [P1] [共用] 照用的词让整句排前，同音的整句还在，单字最多往后挪 2 个；整串上固定的整句算那 2 条里的一条
- **前提**：B0。在「普通文本」框点 w o z h i d a o，记下候选里第一个单字排第几（展开后的第一页也算；表情不算单字），点 ⌫ 八下删掉拼音。
- **操作**：打「我」，点 z h i d a o 选「指导」，点 **。**；再做一次；点 w o z h i d a o 看候选（展开后的第一页也看）。长按候选栏上第一个不带「指导」的整句（记作 Y，多半是「我知道」），选 **固定首位**；点 ⌫ 八下删掉拼音，再点 w o z h i d a o。
- **预期**：两次之后第一个是「我指导」，「我知道」还在候选里（不是只剩带「指导」的整句）；第一个单字比开始时最多往后 2 个。固定 Y 以后前两个是 Y、「我指导」：整串上固定的整句算排在最前的 2 条里的一条（docs/pinyin.md「整句」）。
- **iOS、鸿蒙**：手工照做；排序在共用的 Rust 引擎里，`learning_ops.rs` 的 `two_with_the_word_go_first_the_rest_with_the_decoders_own`、`kept.rs` 的 `a_pin_over_the_whole_input_is_one_of_the_two` 断言（fixture 数据）。

### PY-344 [P1] [共用] 照用的词切分和本来的第一个不一样时不提前，用 ' 切成一样才排第一
- **前提**：B0。点 g u o x i a n，记下第一个候选，点 ⌫ 七下删掉拼音。
- **操作**：点 g u o，点 ⇧ 位置的 **分词**，点 x i，再点 **分词**，记下候选里的两字词（读 guo xi 的），删掉拼音。点 g u o x i，长按候选栏上第一个以外、也在刚才记下的那些里的第一个两字词（记作 X，读 guo xi，不是 guo xian 的前半），选 **固定首位**；点 ⌫ 五下；点 g u o x i a n 看第一个候选；点 ⌫ 七下；点 g u o，点 ⇧ 位置的 **分词**，点 x i，再点 **分词**，点 a n，看第一个候选。
- **预期**：`guoxian` 的第一个和固定 X 之前一样（按 guo xian 读的整句；带 X 的整句按 guo xi an 切，和它不一样，跟别的一起排）；`guo'xi'an` 的第一个以 X 开头（切分和本来的第一个一样了，提前）。docs/pinyin.md「整句」的「切分得和解码器第一一样才提前」。
- **iOS、鸿蒙**：手工照做；`kept.rs` 的 `a_sentence_with_the_word_split_otherwise_waits_until_typed_so` 断言（fixture 数据）。

### PY-345 [P1] 两个照用词（手动加的词、固定的词）、本来排第一的整句只带其中一个时，带另一个的整句也排进前 2 条
- **前提**：B0。**词库与短语 → 用户词库** → **手动添加的词** → +，加「油墨后」，拼音空着；再加「有膜」，拼音空着。
- **操作**：回测试页「普通文本」框点 y o u m o，长按候选里的「有膜」选 **固定首位**（手动加的「有膜」有同音的「幽默」「油墨」，不照用；固定了才照用）；点 ⌫ 五下，再点 y o u m o，看第一个候选；点 ⌫ 五下，再点 y o u m o h o u，看前两个候选。
- **预期**：y o u m o 的第一个是「有膜」（固定生效；不是的话是固定没成，不是下面的情形）。y o u m o h o u 的第一个是「油墨后」（手动加的「油墨后」在 youmohou 上没有同音词，照用；本来就排第一、带它的整句不动），第二个以「有膜」开头（如「有膜后」：带另一个照用词的整句排进前 2 条，不是排在「幽默后」等后面）。docs/pinyin.md「整句」的「有两个照用词……仍排进前 2 条」。
- **iOS、鸿蒙**：同样阻塞（共用的 Rust 引擎和文字包，见下面「设备」），不用手工照做；排序规则由 `enforced.rs` 的 `an_item_not_in_the_first_goes_in_where_another_sentence_takes_it` 断言（fixture 数据）。
- **设备**：阻塞（2026-12-15 在模拟器上跑过）：真实数据造不出这个情形。「油墨后」盖住整串，和固定的「有膜」重叠，按 you mo|hou 读的整句放照用词时都让给「油墨后」，结果是「油墨后、幽默后」，后面才是别的整句（和没固定一样）；换成不重叠的两个固定词（laoshizhongguoren 上的「老师」「过人」、laoshizhidaole 上的「老师」「到了」），解码器的候选里没有按第二个词切分的整句，列表不变。规则由上面的 Rust、JVM 测试在 fixture 数据上断言；脚本照做一遍，造不出时记阻塞。

## 14 键

前提 **B0-14键**：B0，然后在 **输入法 → 拼音** 里把 **键盘** 选成「14 键」，回测试页点「普通文本」框（README「基线状态」）。下面「点 BN」指点键面是 BN 的那个键。

### PY-84 [P0] 14 键的样子
- **前提**：B0-14键。
- **操作**：看键盘。
- **预期**：三行字母键，满宽：`QW ER TY UI OP` / `AS DF GH JK L` / `分词 ZX CV BN M ⌫`；键面是大写字母；角标上两行依次是 1–0，第三行 ZX `～`、CV `！`、BN `@`、M `？`（和全键盘的角标一样，中文里是中文标点，所以讯飞的 `~ ! @ ?` 这里是全角；`@` 没有中文标点，照旧）。底排依次是 符、123、，、空格、。、🌐、↵，没有中/英。没有 ⇧。
- **JVM**：`GroupedKeyboardUatTest.theFourteenKeysAsIFlytekLaysThemOut`（三行满宽、键面大写、角标 1–0 和中文标点下的 ～ ！ @ ？、底排 符 123 ， 空格 。 🌐 ↵、没有中/英和 ⇧，金图 keys14_chinese）；设备上不跑。

### PY-85 [P0] [共用] 14 键打一个词
- **前提**：B0-14键。
- **操作**：点 BN UI GH AS OP，看候选；点「你好」。
- **预期**：第一页有「你好」，点了框里是「你好」。
- **注**：首选不是「你好」：同一串键也读 bu'hao、bu'gao，模型给「不好」「不高」的分高（log10 −4.45、−5.06，「你好」−5.15；和全拼打 buhao、bugao、nihao 时的分一样，14 键的路没有另加减分）。点在键的正中时首选是「不好」；点在各字母那一半见 PY-100。
- **JVM**：`Keys14UatTest.atTheKeysCentresTheFirstIsTheModelsAndYourIsOnThePage`（第一页有你好、点了上屏，真数据）；设备上不跑。

### PY-86 [P0] 编码行的音节条
- **前提**：B0-14键。
- **操作**：先看编码行；点 BN UI，看编码行右边；点音节条上的 ni，看候选；点退格；清空，点 ZX GH UI AS BN GH（zhuang 这一类读音多的键开头），再接着点 BN UI GH AS OP JK UI OP BN UI GH AS OP BN UI GH AS OP（二十多个键，比编码行左边那段放得下的长）。
- **预期**：没打字时没有音节条。点 BN UI 后编码行右边出现音节按钮，有 ni、bu 等，每个按钮至少 40dp 宽、和编码行一样高（32dp）；点 ni 后音节条往后挪，预编辑以 ni 开头，候选都读 ni 开头；点退格后 ni 退回成键（预编辑回到点 ni 之前的样子），音节条又出现 ni。ZX GH UI AS BN GH 开头时音节多，音节条不超过编码行宽度的 60%（放不下的左右滑着看）；打一长串时左边的预编辑仍然滚到光标那里，看得见最后打的读音。
- **JVM**：`GroupedKeyboardUatTest.theCodeRowsSyllablesBesideTheCodeTheirWidthsAndTheirCap`、`KeyboardHalvesUatTest.aSyllablePickedLeadsTheCodeAndBackspaceGivesItBack`（没打字无音节条；按钮 ≥40dp、32dp 高、在编码行右端，点按钮发音节键；音节多时占 55–61%；长预编辑滚到光标（键盘半边）。点 ni 预编辑以 ni 开头、音节条往后挪、候选不读 bu；退格回原样、ni 又在；zhuang 开头 ≥6 个音节、第一个是 zhuang（引擎半边，App 数据））；设备上不跑。

### PY-87 [P1] 分词键
- **前提**：B0-14键。
- **操作**：没打字时点分词键；清空，点 ZX UI 分词 AS BN，看候选；点空格。鸿蒙再把拼音的 **键盘** 改成「18 键」同样做一遍（点 XC IO 分词 A BN）。
- **预期**：没打字时框里是「‘’」（和全键盘的 `'`，即 Z 的角标，在中文里打出的一样）。之后预编辑是 `xi'an`（或分开写的 xi an），候选第一个是「西安」，框里是「西安」。
- **JVM**：`GroupedKeyboardUatTest.theSeparatorWithNothingTypedIsPairedQuotes`（分词键发 `'`，引擎上屏的 ‘ 由应用配成「‘’」）、`Keys14UatTest.theSeparatorWithNothingTypedIsAQuoteAndWhileTypingSplitsXian`（:lib:ime-eval:uatTest，真数据；没打字是 ‘，打字时 xi'an 第一个是西安）；设备上不跑。
- **鸿蒙**：harness `theGroupedKeysDividerTypesQuotesWithNothingTyped`（14 键、18 键）。
- **iOS**：BoardsUatHarnessTests.testTheFourteenKeysDivider。

### PY-88 [P1] 滑动出角标
- **前提**：B0-14键。
- **操作**：没打字时在 QW 上往上滑；在 BN 上往上滑；清空框，点 BN UI，在 ER 上往上滑。
- **预期**：框里先后多出 `1`、`@`；打字中滑 ER 是 BN UI 的第一个候选上屏，后面跟着 `2`（0.8.1 起不再选第 2 个候选）。
- **JVM**：`GroupedKeyboardUatTest.aSwipeUpIsSentAsPicked`（上滑 QW、BN 送小键盘 1 和 @，打字中滑 ER 送小键盘 2，都带「滑出」标记）、`KeyboardHalvesUatTest.aCornersDigitTypesItselfAfterTheFirstWhileTyping`（uatTest，真数据：框里 1@，打字中首选上屏、后面跟着 2）；设备上不跑。

### PY-89 [P1] 长按分组键
- **前提**：B0-14键。
- **操作**：长按 QW 看弹出的一排；松开不选（往下滑走）。点 BN UI，长按 QW，滑到 q 松开。
- **预期**：最下面一行是 `1 Q W q w`（QW 在最左，见下），手指一开始在 1 上；上面几行是 q、w 在全键盘上长按出的符号（不含数字、字母和角标的 1）：q、w 长按只有数字和大写，所以 QW 上面没有别的行；长按 AS 时最下面一行是 `6 A S a s`，上面有 `@` `*`（a、s 在全键盘上长按出的符号）。打字中选 q：框里是第一个候选，后面跟着 q。所有键盘的长按都按全键盘的排法（用户 2026-11-10 定）：角标在手指下，其余按列出的顺序右、左、右……围着它排；靠屏幕边的键，角标在靠边那头、其余往里：QW 在最左是 `1 Q W q w`，L 在最右是 `l L 0`，只要往里滑就能选到每一个，往边上滑还是角标。
- **JVM**：`GroupedKeyboardUatTest.aLooseKeyAtTheLeftReachesItsFirstLetterAtTheEdge`（键缝宽的主题里 QW 在最左边：1 在最左，往右一步 Q、四步 w，滑到屏幕边还是 1）、`GroupedKeyboardUatTest.theLongPressIsTheGroupsLettersAroundTheCornerWithTheLettersSymbolsAbove`（QW 在最左是 `1 Q W q w`，原地松开打出 1；AS 最下 `6 A S a s`、上面 @ *；L 在最右 `l L 0`、左挪一步打出 L；打字中从长按选字母（测试选 w，和 q 同一路）：先 reset 再上字母）、`KeyboardHalvesUatTest.aLetterOfTheLongPressWhileTypingFollowsTheFirstCandidate`（uatTest，真数据：第一候选后跟字母）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testAGroupHeld。

### PY-89b [P1] 14 键靠屏幕边的键长按，只往里滑
- **前提**：B0-14键。
- **操作**：长按最右的 L，弹出后截图，手指往左挪约 22dp（大半个弹出键宽，一步）松手；再长按 L，往右挪到屏幕边松手；长按最左的 AS，往右挪约 22dp 松手。
- **预期**：L 的弹出一排是 `l L 0`（角标在最右，其余按全键盘的排法往左），手指一开始在角标上；往左一挪打出 L；往右挪到屏幕边打出的是角标（没有别的字在手指右边）。AS 的一排是角标在最左、`A S a s` 往右排，往右一挪打出 A。和全键盘靠边的键一个规矩（用户 2026-11-10 定：全部按全键盘的排法）。
- **JVM**：`GroupedKeyboardUatTest.theLongPressIsTheGroupsLettersAroundTheCornerWithTheLettersSymbolsAbove`、`PopupKeyboardUiTest.atAnEdgeTheKeysOwnIsAtThatEndAndTheRestInward`；设备上也跑（图）。

### PY-90 [P1] 14 键和全键盘分开学，学成的词两边都有
<!-- learning: qk: 和全拼各学各的；你的词共用 -->
- **前提**：B0-14键，**通用输入** 的 **在键上划** 里选 **滑行输入**。
- **操作**：
  1. 点 AS GH UI（shi），记下全键盘上 s h i 的首选应是什么（没学之前，两边首选相同）；选候选里第一个以外的一个字 W，点 **。**；再来一次；第三次点 AS GH UI，看候选。
  2. 清空，点 QW AS BN GH ZX UI AS OP M UI BN GH（wangxiaoming），在候选里依次选「汪」「小明」；清空再来一次。
  3. 回 **输入法 → 拼音** 把 **键盘** 改成「全键盘」，回测试页先划 n-i-h-a-o 一次看候选，清空；打 s h i 看候选；清空，打 w x m 看候选；打开 **用户词库** 的"自动学到的词"。
- **预期**：第三次 AS GH UI 的第一个是 W；换到全键盘后第一次滑行就画出轨迹，「你好」在前几个候选里（14 键上屏后的第一下滑行不丢）；全键盘上 shi 的第一个不是 W（14 键上学到的顺序不改全键盘）。「汪小明」成了你的词：全键盘上 wxm 的第一页有它，"自动学到的词"里有它。
- **JVM**：`Keys14UatTest.theFourteenKeysLearnApartFromTheFullKeyboardAndYourWordsAreBoths`（14 键学到的首选不串到全键盘，换键盘后第一次滑行，汪小明两边都有、在自动学到的词里，真数据）；设备上不跑。

### PY-91 [P0] 14 键没有中/英，用 🌐 到英文再回来
- **前提**：B0-14键。
- **操作**：看底排；点 🌐（切到拼音后面的那个输入法，B0 里就是英文），看键盘和底排；一直点 🌐 直到回到拼音；点「密码」框看键盘。
- **预期**：底排没有中/英；🌐 后是英文全键盘，底排也没有中/英；回到拼音时又是 14 键；密码框里是英文全键盘，不是 14 键。
- **JVM**：`GroupedKeyboardUatTest.theGlobeGoesToTheEnglishKeyboardAndBack`、`GroupedKeyboardUatTest.aPasswordOnTheFourteenKeysIsEnglishsFullKeyboard`（🌐 到英文全键盘、回来是 14 键、密码框是英文全键盘，都没有中/英）、`GroupedKeyboardTest.theBottomRowHasNoChineseEnglishKeyAndTheLanguageSwitchFollowsItsSetting`；设备上不跑。

### PY-92 [P1] [共用] 读不出来的键原样上屏是字母
- **前提**：B0-14键。
- **操作**：点 UI，点回车；清空框，点 BN UI GH，点 🌐。
- **预期**：第一次框里是 `u`；第二次换走时打的内容按编码行上的读音留下（字母）。两种情况框里都没有私用区字符（键盘内部的码）。
- **JVM**：`Keys14UatTest.keysWithNoReadingCommitAsTheirLetters`（回车上屏 u，换走留下编码行读音的字母，无私用区字符）；设备上不跑。

### PY-93 [P0] 网址框、邮箱框里用 14 键
- **前提**：B0-14键，点「网址」框。
- **操作**：点 BN UI，再点 **.com**；到「邮箱」框点 BN UI，再点 **@**。
- **预期**：网址框里是字母加 `.com`，邮箱框里是字母加 `@`，都没有私用区字符。底排没有中/英，空格至少占键盘宽的 15%（`button_space` 节点的宽度除以 `keyboard_view` 的宽度）。
- **JVM**：`GroupedKeyboardUatTest.anAddressFieldsDotComAndAtGoInAsTheyAre`（网址框 .com、邮箱框 @ 原样进框，没有私用区字符，没有中/英）、`KeyboardHalvesUatTest.inAnAddressFieldTheKeysGoInAsLettersBeforeDotComAndAt`（uatTest，真数据：BN UI 以字母上屏再跟 .com / @）、`GroupedKeyboardTest.theSpaceIsAtLeast15PercentOfTheRowInEveryField`；设备上不跑。

### PY-94 [P1] 已学条目里的 14 键
- **前提**：B0-14键。点 AS GH UI，长按第五个候选选 **固定首位**。
- **操作**：打开 **用户词库** 的"固定的词"。
- **预期**：那一条写着「14 键」，按键显示成 `as gh ui`，不是键盘内部的码（私用区字符）。码表在一键多字母的键盘上固定的写码表的名字和键盘（「五笔98 · 14 键」），按键一样写成字母；26 键上固定的照旧。
- **JVM**：`WordsUatTest.aPinOnTheFourteenKeysIsListedUnderItsKeys`（:lib:ime-eval:uatTest，真数据：AS GH UI 上固定首位，记成 14 键的码）、`WordsPagesUatTest.aPinOnTheFourteenKeysSaysSoAndShowsItsLetters`（"固定的词"那一条写「14 键」、按键 `as gh ui`）；码表的那几行 `LearnedItemsFragmentTest.aTablesKeyboardIsNamedAndItsKeysAreLetters`、鸿蒙和 iPhone 共用的 Rust `an_items_keys_are_shown_by_the_keyboard_they_are_typed_on`；设备上不跑。

### PY-95 [P1] [共用] 14 键上的自带短语和自定义短语
- **前提**：B0-14键。
- **操作**：点 ER QW（rq），看候选；清空，点 ER UI QW UI（riqi），看候选，选「日期」。
- **预期**：`rq` 的候选里有今天的日期（同 PY-48 的写法）；riqi 的候选里「日期」后面（第三个候选起）跟着今天的日期，选「日期」框里是「日期」。
- **JVM**：`Keys14UatTest.theBuiltInDatesUnderRqAndRiqi`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-96 [P1] TalkBack 读 14 键
- **前提**：B0-14键，打开 TalkBack（或用「无障碍检查」读键的说明）。
- **操作**：摸 QW 键、分词键；点 BN UI 后摸音节条上的 ni。
- **预期**：QW 读「Q W，1」；分词键读「分词」；音节按钮读「拼音 ni」，是按钮。

### PY-97 [P1] [共用] 定音节的顺序
- **前提**：B0-14键。
- **操作**：点 BN UI GH AS OP；在音节条上点 ni，再点 hao；点退格两次，每次后看预编辑；点预编辑里的 hao 那几个字母，看音节条；把光标移到中间后点退格；再在音节条上点 ni，把光标移到其后编码中间点退格。
- **预期**：先定 ni、再定 hao；第一次退格退回 hao，第二次退回 ni，都退回成键。点预编辑只移光标，音节条不变。光标不在末尾时退格删的是光标前的那个键，不退音节；定了 ni 后在其后编码里退格，ni 仍定着，只删光标前的键。
- **JVM**：`Keys14UatTest.syllablesTakenGoBackLastFirstAndATapInTheCodeOnlyMovesTheCursor`（定音节顺序、退格逐个退回、点预编辑只移光标、中间退格删键、定音节后在其后退格不退音节）；设备上不跑。

### PY-98 [P1] 14 键不滑行
- **前提**：B0-14键，**通用输入** 的 **在键上划** 里选 **滑行输入**。
- **操作**：回测试页，手指不离开屏幕，从 BN 划过 UI 到 GH 再松开。
- **预期**：键盘上没有滑行的轨迹，候选不是滑行猜出的词：滑动只按一个键的滑动处理（打出 BN 的角标 `@`，或者当作点了 BN）。
- **JVM**：`GroupedKeyboardUatTest.theFourteenKeysDoNotGlide`（滑行开着，从 BN 划过 UI 到 GH：没有 offerGlide，最多一个键的动作，金图 keys14_dragged 无轨迹）；设备上不跑。

### PY-100 [P0] 点在字母那一半，先出那个字母的读音
- **前提**：B0-14键。
- **操作**：打 nihao，每个字母都点在它那一半的中心：BN 右、UI 右、GH 右、AS 左、OP 左（O 是 OP 的左字母；键宽的 3/4 或 1/4 处）；其中 GH 那一下手指按下后挪 2 个像素再抬（一下带 MOVE 的点按，`input swipe x y x+2 y+1 60`）。
- **预期**：首选是「你好」，音节条第一个是 ni；带 MOVE 的那一下没有弹出长按的字母条。
- **注**：14 键按手指落下的位置给组里的两个字母加权，键的正中两个一样。引擎这一侧另由 uatTest 的 `KeyboardHalvesUatTest` 重放。
- **JVM**：`KeyboardHalvesUatTest.tappedOnTheLettersOfNihaoTheStripStartsWithNi`（uatTest，真数据：首选你好、音节条第一个 ni）；点位到码、挪几个像素仍是点按见 `GroupedKeyboardTapTest`；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testTheHalfTappedIsTheLetter。

### PY-101 [P1] [共用] 点在另一半，先出另一个读音
- **前提**：B0-14键。
- **操作**：打 buhao：BN 左、UI 左、GH 右、AS 左、OP 左。
- **预期**：首选是「不好」，音节条第一个是 bu。
- **JVM**：`KeyboardHalvesUatTest.tappedOnTheLettersOfBuhaoTheStripStartsWithBu`（uatTest，真数据：首选不好、音节条第一个 bu）；设备上不跑。

### PY-102 [P1] [共用] 点在哪不进学习；快速输入里点 BN 是字母
- **前提**：B0-14键。
- **操作**：五个键都点在正中，看首选；点「你好」上屏。清空，按 PY-100 的点法打，看首选；清空。然后长按「符」进快速输入，点 BN 的右半边，再按回车。
- **预期**：点在正中时首选「不好」（和 PY-85 一样）。按 PY-100 的点法打，首选「你好」。快速输入里框里是 `n`，没有私用区的字（键盘内部的码）。
- **注**：学到的那一条（`qk:` 的码）和点在哪无关，同一串键点在正中和点在字母那一半，学到的行一样；这一条由 uatTest 的 `Keys14UatTest` 核对学习记录，设备上看不到逐字节的记录。第二段是在选过一次「你好」以后打的，不管点在哪首选都是「你好」，只说明同一串键找回了学到的词，不当作点按的证据（点按由 PY-100、PY-101 管）。每条从干净的学习状态开始（`clean`）。
- **JVM**：`Keys14UatTest.whereTheKeysWereTappedIsNotLearnedAndQuickInputGetsTheLetter`（正中首选不好、字母那一半首选你好、学习记录与点位无关、快速输入里 BN 是 n）；设备上不跑。

### PY-119 [P1] 打得快：同一个键上两个手指叠着按
- **前提**：B0-14键。
- **操作**：用两个手指打 dui：点 DF，然后一个手指按住 UI 的左半边不放，另一个手指点 UI 的右半边，再先抬起第一个手指、后抬起第二个；看编码行和候选。
- **预期**：编码行读 dui，首选是「对」；两次按 UI 各算一个字母，第一下按它自己的落点（左半边 u），不按第二个手指的。
- **左右滑开着**：打开 **左滑**、**右滑** 再做一遍，两下也都在；以前第一下会被当成滑动或没有字。Rust：`key_touches/tests.rs` 的 `two_thumbs_on_one_wide_key_both_type_with_the_swipes_across_on`、`a_thumb_that_swipes_leaves_the_others_tap_on_that_key`、`a_swipe_that_lifts_first_leaves_the_others_tap_on_that_key`。一个手指滑动打出字，另一个手指的点按照样算（后两个测试：滑动的手指后抬、先抬）；在空格、退格上滑动时也一样（`a_slide_on_space_or_backspace_leaves_the_others_tap_on_that_key`）。
- **注**：0.6.0 beta1 里第一个手指抬起时用的是第二个手指的落点，两下都偏向 i（060-fast-typing）。`adb shell input` 不能两指叠按，设备上手动。
- **JVM**：`FastTypingTest.fourteenKeysTwoFingersOnOneKeyTypeEachItsHalf`（两下各发一个码，落点各是各的）；不同键叠按、三指滚按、同键快点两下见同一个类。

### PY-141 [P1] 14 键：点在键边上读成旁边的键
- **前提**：B0；**输入法 → 拼音** 的「键盘」选「14 键」。
- **操作**：点 `bn` 键靠右边缘（靠 `m`），再点 `e`、`bn`（想打 men），看候选；删光，三个键都点在正中再打一遍。
- **预期**：第一次候选里有「们」；第二次候选里没有把 `bn` 读成 `m` 的读法。
- **JVM**：Rust `the_fourteen_keys_read_a_key_as_the_one_next_to_it_and_weigh_its_letters`、`GroupedKeyboardTapTest.aTapCarriesWhereItFellAndTheKeysAroundIt`（键盘交出落点和旁边的键）；设备上不跑。

### PY-142 [P1] 18 键：点在键边上读成旁边的键
- **前提**：B0；**输入法 → 拼音** 的「键盘」选「18 键」。
- **操作**：同 PY-141（18 键上 `bn` 右边是 `m`）；再点 `sd` 键靠右边缘（靠 `fg`）打一个音节的开头，看候选。
- **预期**：同 PY-141；`sd` 那一次候选里有 `f`/`g` 开头的音节的字。两个字母的键点在哪一半见 PY-152。
- **JVM**：Rust `the_eighteen_keys_read_a_key_as_the_one_next_to_it`（18 键三种键宽）、`a_slip_up_or_down_goes_by_where_across_the_key_the_tap_fell`（落点换到想按的键上看）、`GroupedKeyboardTapTest.everyGroupedKeyboardsTapCarriesTheKeysAroundItAsTheEngineReadsThem`、`NeighbourTouchTest.aGroupKeysTapGoesWithTheGroupsAroundItAsTheEngineReadsThem`（18 键的码按引擎读的发）；设备上不跑。

### PY-167 [P1] [共用] 14 键音节条编码行读出的在第一，其余长的在前
- **前提**：B0-14键。
- **操作**：点 ZX UI AS BN（xian），看编码行和编码行右边的音节条（左右滑看完）。
- **预期**：编码行是 `xian`；音节条从左到右是 xian（编码行读出的）、xuan、zuan（四个键的），xia（三个键的），zi、xu、xi、zu（两个键的），然后是声母 z、x，最后是 ZX 键的字母 Z、X（PY-313）。
- **JVM**：`SyllableOrderUatTest.theBarListsTheCodeLinesThenTheLongerOnEveryKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上照跑。

### PY-168 [P1] [共用] 拼音 18 键音节条编码行读出的在第一，其余长的在前
- **前提**：B0-拼音18键。
- **操作**：点 XC IO A BN（xian），看编码行和音节条。
- **预期**：编码行是 `xian`；音节条从左到右是 xian（编码行读出的）、xia、ci、xi、x、c，最后是 XC 键的字母 X、C（PY-313）。
- **JVM**：`SyllableOrderUatTest.theBarListsTheCodeLinesThenTheLongerOnEveryKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上照跑。

## 笔画筛选

前提里的 **笔画筛选**：在 **通用输入** 的 **在键上划** 里选 **笔画/声调筛选**。一笔是在键盘上从按下到抬起划的一道：横向右（或向左），竖向下，撇向左下，点（捺）向右下，折是中途拐弯的一道；向上划不算。

### PY-103 [P1] [共用] 多笔按同一个字的笔顺筛：xi 画四笔出「曦」
- **前提**：B0，另外笔画筛选。
- **操作**：打 xi，看第一页；在键盘上划一竖，看编码行和第一页；再划折、横、横，看首选；点「曦」。
- **预期**：打完 xi，第一页没有「曦」。划一竖后编码行是 `xi 丨`，「曦」到了第一页。四笔后编码行是 `xi 丨乛一一`，首选「曦」。点了「曦」上屏，编码行清空。
- **JVM**：`StrokeFilterUatTest.xiThenFourStrokesOfXi`（uatTest，真数据，笔画按键盘发的码送进去）；怎么从一道划认出是哪一笔见 `cargo test` 的金样 `lib/engine-rs/parity/touch/stroke-shape.tsv`，键盘把划的一道发出去见 KB-42；设备上不跑。

### PY-104 [P1] [共用] 一笔「丶」把「灏」提上来；⌫ 先删笔画再删拼音；没打字时划不起作用
- **前提**：B0，另外笔画筛选。
- **操作**：什么都没打时在键盘上划一道向右下的点；打 hao，看第一页；划一点，看第一页；按 ⌫，看编码行和候选；再按 ⌫。再打 hao，划一点，看首选，点「，」。接着打 woxiangqushanghai，划一横，看首选，点「，」。
- **预期**：没打字时划了什么都不发生，框里没有字（划的一道当成普通的按键处理，不会打出私用区的字）。打 hao 第一页没有「灏」；划一点后「好」「号」不见了，「灏」在第一页。按一次 ⌫ 编码行回到 `hao`，候选和划之前一样；再按一次是 `ha`。最后划一点后点「，」：框里是筛完的首选加「，」（比如「灏，」，不是「好，」），编码行空。woxiangqushanghai 划一横后首选是一横起笔的单字（如「握」，只读了 wo）；点「，」后编码行是这个字加剩下的拼音（`握xiang qu shang hai`），候选是剩下的，框里没有多出「，」。
- **JVM**：`StrokeFilterUatTest.haoThenADotThenBackspace`（uatTest，真数据，含点「，」，只读了一部分的首选选定、剩下的留着）；没打字时划一道键盘发不发码见 KB-42；设备上不跑。

### PY-342 [P1] [共用] 笔画筛选和笔画输入用同一种笔顺
- **前提**：B0，另外笔画筛选。
- **操作**：打 chu，划一折（向右再向下拐），看第一页；按 ⌫ 删掉这一笔，划一竖，看候选。打 he 划 一 乛 丨 丿（横、折、竖、撇），看候选。
- **预期**：划折后第一页有「出」（大陆笔顺第一笔是竖折）；划竖后候选里没有「出」（竖起笔是台湾的写法）。he 划四笔后候选里有「𬌗」。笔画筛选留下的字，就是笔画输入打同样几笔列出的字；每个字一种笔顺，和字卡上的一样。
- **JVM**：`StrokeFilterUatTest.theFilterKeepsByTheOrderStrokeInputTypes`（uatTest，真数据：出 两种起笔；文字包的笔画表每个字只有一种笔顺，字卡有笔顺的 7,800 多个字和它一样）、youmo-eval 的 `data-check`（真数据：8,105 个字的每个前缀和每个岔开的一笔：筛选留不留和笔画输入列不列一致）、`aCharacterPastTheBmpIsKeptByItsStrokes`、core `stroke/filter` 的 `a_character_past_the_bmp_is_filtered_by_its_code_point`；设备上不跑。

### PY-135 [P1] [共用] 画一笔后，首选后面跟两个单字
- **前提**：B0，另外笔画筛选；**通用输入** 的 **首页至少几个单字** 是 2（默认）。
- **操作**：打 keyi，划一横，看前几个候选；点第二个候选；再把 **首页至少几个单字** 改成「关」，打 keyi，划一横，看前几个候选。
- **预期**：首选还是「可以」；紧跟在它后面的是两个一横起笔的单字（按 ke 读的字，如「可」「珂」，以候选里的实际字为准），原来排在它们前面的词挪到这两个字后面，次序不变，没有多出或少了候选。点第二个候选上屏那个字，编码行剩 yi 和笔画后面的部分。改成「关」后，候选的顺序和 0.6.0 一样：只按读音筛，不提单字。首选本身是单字时不算在两个里；前面本来就有单字也一样提（把首选后面两格给单字）。
- **JVM**：`StrokeFilterUatTest.keyiThenAHengPutsTwoCharactersAloneRightAfterTheFirst`（uatTest，真数据：「可以」第一，接着是筛完后最前面的两个单字，其余次序不变，「关」时不挪；全拼、九键、双拼各一行）；设备上不跑。

### PY-136 [P1] [共用] 提上来的单字照样能长按、置顶、屏蔽
- **前提**：同 PY-135。
- **操作**：打 keyi，划一横；长按第二个候选，看菜单；点 **置顶**；再打 keyi 划一横；长按第二个候选点 **屏蔽**（或删除），再打 keyi 划一横。翻到下一页再翻回来；按 ⌫ 删掉笔画。
- **预期**：长按菜单是这个单字自己的（字卡、置顶、屏蔽都对着这个字，不是挪走的词）。置顶后这个字照规则排上来；屏蔽后不再出现，第二格换成下一个单字。翻页、再划一笔、⌫ 删笔画后候选照样对（⌫ 后回到划之前的样子）。
- **JVM**：`EngineCasesUatTest.aCharacterBroughtUpIsItsOwnToPinAndBlock`；设备上不跑。

### PY-145 [P1] 展开候选底栏：全/单、调/笔、声调、笔画、×
- **前提**：B0（**在键上划** 关也行），底栏的筛选方式是 **调**（0.8.0 起默认 **笔**，点一下换）。
- **操作**：打 shi，点 ⌄ 展开候选，看表格下面那一排；点 ˋ；点 **调** 换成 **笔**，点 丿；点 **全**；点 ×；收起再展开；按 ⌫ 到拼音删完，再打 shi 展开。
- **预期**：底栏从左到右 全、调、ˉ ˊ ˇ ˋ、×，比候选的一行矮一点，横跨整页（右边一列上面）。全、调（和 单、笔）的字比候选的字小（14dp），不撑满键；ˉ ˊ ˇ ˋ 和换 **笔** 后的 一丨丿丶乛 按画出来的样子在键的上下正中，不偏在键的上半截（鸿蒙版、iPhone 版同一套画法）。点 ˋ 编码行成 `shi ˋ`，只留四声的（是、事、市…），这一页留着；换 **笔** 后同一处是 一丨丿丶乛，下次展开还是笔；点 丿 再筛（`shi ˋ丿`）。点 **全** 变 **单**（画成回车键的颜色），只列单字；× 清掉声调和笔画、**单** 还在；收起再展开 **单** 还在；拼音删完再打，又是 **全**。候选区上下拖翻页，点候选上屏，长按弹菜单。
- **再试**：打 changcheng 点 **单**：只列 chang 的字（长、常、场…）。打 chang 点 ˇ：「长」留着；点 × 再点 ˊ：「长」也留着（单字照所有声调）。打 yinhang 点 ˊ ˊ：「银行」在。打 de 点 ˉ：「的」留着（轻声哪个调都留）。设置 **笔画筛选方式** 选「逐字」，打 zhongguo 点 **笔**、丨 丨：「中国」在。
- **JVM**：`FilterBarUatTest.theBarsKeysFilterByToneStrokeAndLoneCharactersThePageStaying`、`loneCharactersLastTillWhatIsTypedEndsTheKindChosenAfterIt`、`aTableHasStrokesAndTonesStrokeTonesAloneAndEnglishNoBar`；筛的结果 typist `the_bar_lists_lone_characters_and_tones_till_the_input_ends` 等和 core `stroke/filter` 的测试（真数据的读音和笔顺）；底栏的字号和居中：场景快照 `expanded-bottom-tones` 和 `a_lone_tone_mark_or_stroke_is_centred_by_its_ink`（单个声调符号、笔画按墨迹居中，三个平台共用）。
- **设备**：`uat/tools/uat.py` 跑 shi ˋ、单、× 那几步，展开后截底栏的图看字号和声调居中（笔画那一排手工看）。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 TypingHarnessTests.testFilterBar（四声筛、× 后单只列单字、点照旧选）；`ffi-ios` 的 `the_expanded_page_has_the_bar_under_the_list_and_its_keys`。

### PY-146 [P1] 展开候选上：拖着翻页、点照旧选、长按照旧弹菜单
- **前提**：B0，**在键上划** 选笔画/声调筛选。
- **操作**：打 shi 展开候选，手指在右边（分区线右侧）从下往上拖过半页；点一个候选；再打 shi 展开，长按一个候选。
- **预期**：右边拖动翻页（左边划的是筛选，见 PY-356）；点的候选上屏；长按弹出这个候选的菜单。
- **JVM**：`FilterBarUatTest.aDragTurnsTheListATapPicksAndALongPressOpensTheMenu`（开着笔画/声调筛选：右边拖动照样翻页、不当成一笔，点按选词，长按出菜单）；设备上不跑。

### PY-356 [P1] 展开候选分左右：左边划一笔按筛选方式筛，点照旧选
- **前提**：B0，**在键上划** 选笔画/声调筛选，第一次的分区提示已看过。
- **操作**：打 hao 展开候选，在页面左边（约左 70%）从右上往左下划一撇；再点左边的一个候选。再长按左边一个候选，菜单出来后手指不松、往左下移一段再松手。收起再打 hao 展开，在右边往上甩一下让列表滑起来，没停就在左边划一撇。再打 hao 展开，在左边划一撇不松手，另一只手指按一下页面，两只手指都松开。
- **预期**：页面中间偏右有一条淡虚线；划的时候有一道轨迹，松手后编码行多一个 丿，只留首笔撇的字，列表不动；点的候选上屏，不会当成一笔。长按后移动不画线、不筛选，菜单还在（鸿蒙一样）。列表还在滑时划，列表当即停住，有轨迹，编码行照样多一个 丿。第二只手指按下时这一笔作废：两只手指松开都不上屏候选，编码行不多笔画，接着再划一撇照常筛（鸿蒙一样）。
- **JVM**：`ExpandedZonesUatTest.aLineOnTheLeftFiltersByStrokeTheListStayingAndATapThereStillPicks`；长按后移动不画线 `ExpandedLineTouchTest.aDriftAfterTheLongPressFiltersNothing`、列表还在滑时划 `ExpandedLineTouchTest.aLineBegunWhileTheListSettlesFilters`；第二只手指 `ExpandedLineTouchTest.aSecondFingerDuringTheLineEndsIt`、`ExpandedLineTouchTest.aSecondFingerBeforeTheLineEndsIt`（鸿蒙在设备上手工看）。
- **Rust**：`expanded_zones` 的测试（左右按 0.70 分、划的笔按筛选方式读、过了筛选灵敏度才算一笔）。
- **设备**：模拟器和 Pura 90 上手工看，截图在 dev/shots/gestures/。

### PY-357 [P1] 展开候选右边：拖动翻页，不筛
- **前提**：同 PY-356。
- **操作**：打 hao 展开候选，在右边（分区线右侧）从下往上拖。
- **预期**：列表往下翻，编码行不多笔画。
- **JVM**：`ExpandedZonesUatTest.theRightPartScrollsAndFiltersNothing`。

### PY-358 [P1] 展开候选选了 调 时左边划的是声调
- **前提**：同 PY-356，展开页底栏点成 **调**。
- **操作**：打 hao 展开候选，在左边从左上往右下划一笔。
- **预期**：读成四声 ˋ，只剩四声的字（好 hào、号…）；轨迹是键上文字的颜色（笔画时是强调色）。
- **JVM**：`ExpandedZonesUatTest.tonesChosenTheLeftReadsTones`。

### PY-359 [P1] 不分左右的时候：没开笔画/声调筛选、英文、联想、读屏
- **前提**：B0。
- **操作**：**在键上划** 选关，打 hao 展开；改回笔画筛选，切英文打字展开；切回拼音，上屏一个词后在联想上展开；开读屏（TalkBack、VoiceOver、鸿蒙的屏幕朗读）打 hao 展开。
- **预期**：这几种都不分左右：没有虚线、没有提示，整页拖动翻页。
- **JVM**：`ExpandedZonesUatTest.notSplitWhereStrokesAreNotDrawnNorForEnglishNorWhileOffering`（读屏由 `expanded_zones` 的 Rust 测试管）。

### PY-360 [P1] 分区提示：第一次打开时闪一下，点哪都照常；太快点掉下次再来一次，最多两次；手势页能再显示一次
- **前提**：B0，**在键上划** 选笔画/声调筛选，没看过分区提示（新装，或 设置 → 按键 → 手势 →「再显示一次候选页分区提示」）。
- **操作**：打 hao 展开候选，看；马上（半秒内）点一个候选。再打 hao 展开，等它自己消失。再打一次展开。到 设置 → 按键 → 手势 点「再显示一次候选页分区提示」，回来打 hao 展开。
- **预期**：第一次展开时左右两块蒙版写着「✎ 划笔画筛选（丿 → 只剩首笔撇的字）」「↕ 滑动 翻页」（选了 调 时写声调），淡入、停约 2 秒、淡出；蒙版不挡手指，点的候选照常上屏，蒙版跟着消失。半秒内点掉的，下次展开再显示一次；第二次后不再显示；点了「再显示一次」后又显示。关了动画时不淡入淡出，读屏开着时不显示。
- **JVM**：`ExpandedZonesUatTest.theMaskShowsTheFirstTimeATouchStillPicksAndOnceMoreWhereTouchedAtOnce`。
- **Rust**：`expanded_zones` 的 `ZonesHint` 测试（几次、半秒内算太快、颜色对比度不够时换白底黑字）。
- **鸿蒙**：`Settings.test.ets` 的 the_split_pages_mask_is_the_keyboards_and_shown_again_from_the_apps_row（键盘记几次、手势页的「再显示一次」让它重新算）。
- **设备**：模拟器和 Pura 90 上手工看，截图在 dev/shots/gestures/；iOS 在模拟器上看。

### PY-149 [P1] 展开候选上筛得一个不剩：这一页留着，× 或 ⌫ 撤回
- **前提**：B0。
- **操作**：打一个候选很少的拼音（如 nve），展开，点声调、笔画直到候选筛空；点 ×；再筛空，点右边的 ⌫；一直按 ⌫ 到拼音删完。
- **预期**：筛空时这一页留着，候选的地方写着「没有符合的候选」；× 清掉全部、⌫ 撤回最后点的一个，候选回来、那句话没了；拼音删完时收起，回到键盘。
- **JVM**：`FilterBarUatTest.filteredAllAwayThePageSaysSoAndStaysForTheBarOrBackspaceToTakeItBack`（那句话、× 发清空、⌫ 发退格）；筛的结果由 typist 测。
- **设备**：`uat/tools/uat.py` 跑 nve ˊ ˊ 换 **笔** 丶 筛空、看那句话、× 撤回。

### PY-186 [P1] 上屏后的联想展开：底栏没有键
- **前提**：B0。
- **操作**：打 ni，按空格上屏，联想出来后点 ⌄ 展开；再打 hao 展开。
- **预期**：联想的展开页底栏一个键都没有（没有可筛的，不会点了没反应）；打 hao 再展开，**全**、**调**、声调、× 都在。
- **JVM**：`FilterBarUatTest.whileOfferingWhatComesNextTheBarHasNoKey`。
- **设备**：`uat/tools/uat.py` 跑。
- **iOS、鸿蒙**：同一份底栏（`composing` 为假时不画键），iOS 的 harness 测试 testFilterBar 只测打字时。

### PY-187 [P1] 键上画的笔画和底栏点的叠在一起；逐字时打词
- **前提**：B0，**在键上划** 选笔画/声调筛选。
- **操作**：打 zhongguoren，在键上划一竖；点 ⌄ 展开，点 **调** 换成 **笔**，点 丨；收起。设置 **笔画筛选方式** 选「逐字」，回来打 zhongguoren，在键上划 丨，展开点 丨 丿。
- **预期**：「首字」时键上的一竖和底栏的 丨 接着筛同一个字（编码行 `zhong guo ren 丨丨`，留下的第一个字都是 丨丨 起笔的）；收起再展开还是这样，⌫ 先撤底栏点的。「逐字」时三笔依次对三个字的第一笔，「中国人」留着。
- **JVM**：typist `the_bar_lists_lone_characters_and_tones_till_the_input_ends` 等和 core `stroke/filter` 的逐字测试（`StrokeMode::PerChar`）；键上画和底栏进的是同一个筛选，设备上手工看。

### PY-347 [P1] 逐字时只选前面几个字：后面的字的笔画留着接着筛
- **前提**：B0，**在键上划** 选笔画/声调筛选；**笔画筛选方式** 选「逐字」。
- **操作**：打 zhongguoren，在键上划 丨 丨 丿；点候选「中国」；看编码行和候选；按 ⌫ 四下；再按 ⌫ 两下。删光重打，划同样三笔，点「中」，再点「国」，再点「人」。删光再打 zhongguoren，展开，点 ˉ ˊ ˊ，点「中国」。双拼（乱序17）再打 段长室（D X Zh Zh Sh JK）、划 丿 丿 丶，点「段长」。
- **预期**：划完「中国人」「中国」都在。点「中国」后编码行是 `中国ren 丿`，只列撇起笔的字（人、任、仁，没有「认」「忍」），不用重画；⌫ 第一下撤掉 丿，接着三下删 ren，删完「中国」退回拼音、它用掉的两笔也回来（`zhong guo 丨丨`）；再 ⌫ 两下撤掉这两笔。一个一个选时每选一个字少一笔（`中guo ren 丨丿`、`中国ren 丿`），三个字上屏后再打字没有笔画。声调一样：点「中国」后剩 `中国ren ˊ`（「首字」时声调也这样）。双拼点「段长」后剩 `段长shi 丶`，列「市」「试」「室」…；这时（或再画到一个候选都没有时）长按逗号键选一个符号，「段长」和后一个字先上屏，再是符号。
- **Rust**：`runtime::partial_picks` 的测试（`a_pick_uses_a_stroke_a_character_and_the_rest_filter_what_is_left_to_the_end`、`backspace_takes_the_kept_strokes_then_the_keys_and_the_used_return_with_the_pick`、`tones_go_a_character_each_in_either_mode_and_the_last_chosen_first`、`every_keyboard_keeps_the_rest_strokes` 等：九键、14 键、18 键、双拼、乱序17、码表的反查都一样）；typist `a_stroke_a_character_outlasts_the_picks_of_the_characters_before_it`、`committing_the_first_puts_in_what_was_picked_and_all_that_is_left`。
- **JVM**：`AsIsPunctuationTypedTest.whatWasPickedGoesInWithAllThatIsLeft`。
- **设备**：键上画的几笔手工看。

### PY-157 [P1] [共用] 笔画把第一个筛出第一页后点候选：上屏的就是点的那个
- **前提**：B0，另外笔画筛选。
- **操作**：打 nizai，在键上划一横（「拟」开头的留下，原来第一个的「你在」筛掉），看候选；翻到第二页，点一个候选；停 2 秒再看候选。重复几次，每次点不同位置。
- **预期**：点哪个就上屏哪个，不会上屏一个没显示过或笔画不符的词（0.6.1 用户实录：九键微软双拼 gj 划折，点「好看」上屏「估计」、点「敢」上屏「参加」）；停顿后候选不变。
- **JVM**：`EngineCasesUatTest.theCandidateTappedPastTheFirstPageIsTheOnePutIn`；设备上只做冒烟。

### PY-162 [P1] [共用] 高档打一长句后停下：首选和次序都不变
- **前提**：B0；**通用输入 → 性能档位** 选高档。
- **操作**：打一长句（如 womenjintianxiawuquyinhangbanshi），看候选；停 2 秒再看；退格一个字母再打回去，再看。
- **预期**：停顿前后、退格打回前后，首选和整页的次序都一样；同样的上文和按键总给出同样的候选。
- **JVM**：`EngineCasesUatTest.theSameKeysAndContextGiveTheSameListHoweverTheyCame`；设备上只做冒烟。

### PY-105 [P1] 拼音 18 键
- **前提**：B0，在 **输入法 → 拼音** 里把 **键盘** 选成「18 键」，回测试页点「普通文本」框。
- **操作**：看键盘；点 N（BN 键）I（IO 键）H（H 键）A（A 键）O（IO 键），看编码行和候选；点「你好」。
- **预期**：三行键：`Q WE RT Y U IO P` / `A SD FG H JK L;` / `分词 Z XC V BN M ⌫`（和双拼 18 键同一套分组，拼音的 L 键只写 L，长按里没有双拼才用的 `:`（`;` 是一般的符号，还在，见 KB-84）；角标和别的键一样，打中文时显示中文标点，读屏读出 L 和角标；从 L 起笔滑行照样算在键上），键面大写；编码行 32dp，右边有音节条；候选第一页有「你好」，点了框里是「你好」，没有私用区字符。双拼的键盘不受影响，仍是自己选的那个。
- **JVM**：`ImKeyboardsUatTest.pinyinsEighteenKeysShowTheGroupsAndSendTheirOwnCodes`（键面是 G18 的分组，BN 发拼音 18 键自己的码不是双拼的，编码行 32dp，双拼仍是全键盘；图）、`GroupedKeyboardTest.talkBackReadsAGroupLetterByLetterWithItsCorner`（L 键也是分组键：角标、读屏、起笔）；准确率见 dev/m2/i1-report.md（ime-eval `t9 --keys 18`）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testPinyinOnEighteenKeys。

### PY-106 [P1] 完整打过 3 次的一段话，打出开头就接着联想剩下的
<!-- learning: U-73 -->
- **前提**：B0。
- **操作**：在空框里打 n i h a o y a q i n a i d e 空格上屏「你好呀亲爱的」，清空框，重复共 3 次；每次之后打 n i 选「你」看联想。再打 n i h a o 选「你好」看联想，点第一个。长按「好呀亲爱的」选 **不再联想**，点提示上的 **撤销**；再选一次 **不再联想**，看"不再联想的搭配"，点它恢复；最后长按它选 **删除**，再整段上屏 3 次。
- **预期**：前两次之后「你」的联想里没有「好呀亲爱的」，第三次之后它排第一；「你好」后面第一个是「呀亲爱的」，点了框里是「你好呀亲爱的」，联想换成它后面的词。不再联想后不出，撤销后回来；列表里写着"整段：哪里都不再联想"，恢复后回来；删除后不出，再整段上屏 3 次又回来。
- **JVM**：`PhraseUatTest.aWholeSentenceTypedThreeTimesGoesOnAfterItsStart`、`PhraseUatTest.aPhraseTurnedOffOrDeletedIsNoLongerOffered`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### PY-107 [P1] [共用] 分几次上屏的不算一段
<!-- learning: U-73 -->
- **前提**：B0。
- **操作**：在空框里分别选「你」「好呀」「亲爱的」上屏，清空框，共 3 次；再打 n i 选「你」。
- **预期**：联想第一个是「好呀」（一个词一个词联想，和以前一样），没有「好呀亲爱的」这样的整段。
- **JVM**：`PhraseUatTest.piecesCommittedApartAreNoPhrase`；设备上不跑。

### PY-108 [P1] 不学的框不学整段，码表里也接着联想
<!-- learning: U-73, U-87 -->
- **前提**：B0。
- **操作**：在无痕标签页（不学习的框）里整段上屏「你好呀亲爱的」3 次；回普通框整段上屏 1 次，打 n i 选「你」；再整段上屏 2 次；切到五笔，打 w q i y 选「你」。
- **预期**：普通框只打过 1 次时「你」后面没有「好呀亲爱的」（无痕框里的不算）；五笔里「你」后面第一个是「好呀亲爱的」。网址、邮箱、数字框和搜索框和普通框一样学整段；整段里有数字、标点的不学由 Rust `a_phrase_is_three_to_twelve_letters_not_a_number_nor_with_punctuation` 管。
- **JVM**：`PhraseUatTest.noPhraseWhereNothingIsLearnedAndOneInATable`；设备上不跑。

### PY-109 [P1] 注音全键盘（大千）：打声调，空格当一声，回车上屏注音
- **前提**：B0-注音全键盘。
- **操作**：看键盘；点 ㄋ ㄧ ˇ ㄏ ㄠ ˇ，看码行和候选，点「你好」；点 ㄇ ㄚ，按空格，看码行和候选，再按空格；点 ㄉ ㄜ ˙，看候选，按空格；点 ㄅ ˇ，按回车。
- **预期**：大千排列，第一行是 ㄅ ㄉ ˇ ˋ ㄓ ˊ ˙ ㄚ ㄞ ㄢ ㄦ，ˇ ˋ ˊ ˙ 按画出来的样子在键的上下正中（不偏在键的上半截）；码行 `ㄋㄧˇ ㄏㄠˇ`，首选「你好」；ㄇㄚ 后按空格码行是 `ㄇㄚˉ`、首选「妈」，再按空格上屏「妈」；ㄉㄜ˙ 首选「的」；回车上屏 `ㄅˇ`。框里最后是「你好妈的ㄅˇ」。
- **JVM**：`ZhuyinSceneGesturesTest`（`everyKeyGestures`、`dachenOnTheKeysAsShown`）、`PinyinUatTest.aNeutralToneTypedOrNotPutsTheWordFirst`（真数据：ㄓㄨㄛㄗ、ㄉㄨㄥㄒㄧ 打 ˙、打本调、不打声调，「桌子」「东西」都排第一，大千和注音九键都是）；设备上照跑。

### PY-161 [P1] [共用] 注音键盘：打不打声调学的是同一份
- **前提**：B0-注音全键盘，**用我的输入习惯** 开着，没在 ㄋㄧ 下学过。
- **操作**：点 ㄋ ㄧ，看第一个候选，删光；点 ㄋ ㄧ ˇ，选「拟」；点 ㄋ ㄧ，选「拟」；再点 ㄋ ㄧ、点 ㄋ ㄧ ˇ、点 ㄋ ㄧ ˊ，各看第一个候选。长按「拟」选 **删除**（忘掉），再点 ㄋ ㄧ 看候选。换到注音九键照做一遍（声调用左边的 ˇ、ˊ 键）。
- **预期**：一开始第一个不是「拟」；带声调和不带声调各选一次以后，ㄋㄧ 和 ㄋㄧˇ 下第一个都是「拟」（声调不算键，两次学在同一串键下）；ㄋㄧˊ 下第一个不是「拟」（「拟」读三声，打了对不上的声调，学到的第一不提前）；忘掉以后 ㄋㄧ 的第一个回到原来的。注音九键一样。0.6.3 以前带着声调学到的顺序和固定不再起作用，也不会出错。
- **JVM**：`EngineCasesUatTest.aWordTypedWithAToneAndWithoutLearnsAsOne`；设备上不跑。

### PY-110 [P1] 候选词注音一律标本调，不标轻声
- **前提**：B0，**候选词注音** 选「拼音」。
- **操作**：打 zhuozi，看「桌子」上方；清空，打 dongxi，看「东西」上方；清空，打 women，看「我们」上方。把 **候选词注音** 换成「注音」，再打一遍。
- **预期**：拼音是 zhuō zǐ、dōng xī、wǒ men；注音是 ㄓㄨㄛ ㄗˇ、ㄉㄨㄥ ㄒㄧ、ㄨㄛˇ ˙ㄇㄣ。轻声的字按它的本调标（子 zǐ、西 xī），只有本身只读轻声的字（的 了 吗 呢 们 么）标轻声（用户 2026-11-02 定）。注音键盘上照台湾习惯打 ˙（ㄗ˙、ㄒㄧ˙）不算错，「桌子」「东西」照样排第一，见注音键盘那条线的 PY-109。
- **JVM**：`PinyinUatTest.aReadingIsInItsCharactersOwnTones`（真数据，拼音和注音两种）、`CandidateReadingsUatTest.portrait`/`landscape`（拼音和注音、20 和 28sp 的图，东西 标 dōng xī）；设备上不跑。

### PY-346 [P1] 候选词注音：一个词的拼音连成一行，字不被拉开
- **前提**：B0，**候选词注音** 选「拼音」。
- **操作**：打 houxuanci，看「候选词」上方；清空，打 houxuancheng，看候选里的三字词（如「后宣称」）；清空，打 xuanci，看「选词」；清空，打 chuang，看「床」「窗」。把 **候选字号** 调到最大，再打 houxuanci 看一次；字号调回默认，打 womenjintianxiawuquyinhang，看第一页里有没有被截成「…」的长候选。
- **预期**：词里的字和不开注音时一样一个挨一个，不因为哪个音节长就在字中间空出一截（不是「后宣 称」）；拼音在字的上方连成一行，音节之间空得一样宽、互不相碰（不是 hòuxuǎn 挤在一起），每个音节尽量在自己那个字的正上方。拼音比字宽时（chuāng 比「床」宽），整个候选左右两边一样加宽，拼音在字的正上方居中，和旁边的候选不重叠。字号最大时一样。被截成「…」的候选，拼音只标在留下的字上方，「…」上不标（第一页没有截短的候选时这一步不算）。
- **JVM**：`ReadingSpanTest.aWordsCharactersStayEdgeToEdgeUnderWiderPinyin`（后宣称 的字一个挨一个）、`ReadingSpanTest.aWordsSyllablesAreOneGapApart`（候选词、后宣称 的音节间隔一样，不小于读音字号的 0.3）、`ReadingSpanTest.aCutWordsSpansStopBeforeItsEllipsisAndTheirCellsAreItsLine`（截短的词）；排法 ime-core `ReadingLineTest`（比字窄、比字宽时居中、只有一个读音、有的字没读音）。
- **设备**：`uat/tools/uat.py` 跑 houxuanci、xuanci、chuang 三张图；houxuancheng、字号最大、截短的手工看。
- **iOS、鸿蒙**：同一套排法（iOS `ReadingLine.swift` 的 `ReadingLineTests`，鸿蒙 `ReadingLine.ets` 的 `ReadingLine.test.ets`），照上面的操作手工截图看。

### PY-111 [P1] 读音提示标在字上方，候选栏不变高
- **前提**：B0，**候选词注音** 是「关闭」。
- **操作**：点 j i a o s e，看候选栏；清空，点 u n v z i；清空，把 **候选字号** 依次调成最小、最大，各打一次 j i a o s e；横屏再打一次；打开悬浮候选窗再打一次。字号调回默认，竖屏打 j i a o s e 点 ⌄ 展开候选网格看「角色」那格；把 **候选词注音** 选「拼音」再看一次，候选字号最大时再看一次。**候选词注音** 仍是「拼音」，清空，打 u c h i c h u（彳 chi、亍 chu 拆「行」），看「行」。
- **预期**：「角色」字的上方标着 jué sè，字体、颜色、居中和拼音注音一样，只是字小一些；它和旁边没有提示的候选字在同一条水平线上；候选栏的高度和不打字时一样，提示出现、消失时栏不跳。拆字出的「好」上方标 hǎo。字号最小时提示不小于 7sp，可能略碰到字顶。悬浮窗里每个候选一样高。码表的编码提示仍在候选右边。展开的网格里「角色」那格放得下上方的 jué sè，读音不截断、不和相邻格重叠（注音关、开拼音、字号最大三种都是）。拆出的「行」是多音字，开着注音时上方只标一个带调的读音 xíng，候选右边没有 `xing/hang` 这样的提示。
- **JVM**：`CandidateHintsUatTest`（栏高、和旁边候选的基线一样、悬浮窗候选同高；浅色深色、竖屏横屏、14/20/28sp 的图）、`CandidateBarHeightTest.aHintsReadingFillsTheRoomBetweenItsBounds`；多音字的提示变成上方一个读音（按前面选定的字成词，否则最常见的）、`PolyphoneReadingUatTest.aPolyphoneIsReadOnceAboveAsItsWordHasIt`（真数据：了 le、能 néng、行 xíng，银之后 háng；好了、了解、银行、行走按词标）；展开网格的格宽按画出来的量 `GridReadingWidthTest.aWordWithReadingsIsMeasuredAsItIsDrawnInEachStyle`；设备上不跑。
- **iOS**：展开的候选：`ExpandedLooksHarnessTests.testTheirSizeIsTheBars`（字号 14、28，字宽和栏上一样、行高跟着变）；读音提示看图。

### PY-118 [P1] 笔画查字、拆字出的多音字只标一个读音，在字上方
- **前提**：B0，**候选词注音** 选「拼音」。
- **操作**：点 u z（第一笔是折的字），看候选里的「了」「能」；清空，点 u c h i c h u（彳亍拆「行」），看「行」；清空，点 y i n u c h i c h u，点「银」，看「行」。
- **预期**：「了」上方是 le，「能」上方是 néng，拆出的「行」上方是 xíng，先选了「银」以后的「行」上方是 háng；每个多音字只标一个带调的读音，在字的上方，和单音字（也 yě、好 hǎo）一样；候选右边没有 le/liao、neng/nai、xing/hang 这样用「/」连起来的读音（用户 2026-11-06 截图里的问题）。
- **JVM**：`PolyphoneReadingUatTest.aPolyphoneIsReadOnceAboveAsItsWordHasIt`（真数据：拼音、关闭、注音三种；了 le、能 néng、行 xíng，银之后 háng；好了、了解、银行、行走、能按词标）；设备上照跑（看图）。

### PY-112 [P1] 注音全键盘的快捷键：按键位套用全键盘的
- **前提**：B0-注音全键盘，上滑、下滑是默认（下滑快捷键），测试页输入框里有字。
- **操作**：看键角；ㄇ 下滑；ㄋ 下滑。
- **预期**：ㄇ（a 的位置）、ㄏ（c）、ㄌ（x）、ㄒ（v）、ㄈ（z）、ㄗ（y）的左上角（**滑动图标位置** 里下滑的默认）画着全选、复制、剪切、粘贴、撤销、重做的图标，别的键没有；ㄇ 下滑全选；ㄋ 没有快捷键，下滑打出 ㄋ。**按键 → 按键字符和快捷键** 的「注音全键盘」页能改。
- **JVM**：`ZhuyinShortcutsUatTest.dachensKeysTakeTheFullKeyboardsShortcutsByPlace`、`ZhuyinKeyboardTest.theSymbolKeysAreNamedForTheirShortcuts`；设备上不跑。

### PY-113 [P1] 多音字按所打的读音注音
- **前提**：B0，**候选词注音** 选「拼音」。
- **操作**：打 h a n g，看「行」上方；清空，在 **通用输入** 的 **在键上划** 里选 **笔画/声调筛选**，打 h a n g 再在键盘上画一撇（「行」的第一笔），「行」留在候选里，看「行」上方；清空，把 **候选词注音** 换成「注音」，再打 h a n g。
- **预期**：三次「行」上方都是 háng（注音是 ㄏㄤˊ），从不是 xíng（ㄒㄧㄥˊ）。
- **JVM**：`EngineCasesUatTest.aCharacterOfTwoReadingsIsReadAsTypedFilteredByStrokesToo`；设备上不跑。

### PY-120 [P1] [共用] 多行框里回车换行后，不接着前面的字联想
- **前提**：B0，点「句子」框（多行、空着，回车换行，框不清空；「普通文本」是单行框，回车不换行）。
- **操作**：点 h a o，点空格；点回车；点 n i 看候选。
- **预期**：框里是「好」加换行；ni 的候选和在空框开头打 ni 一样，不按「好」接下去排（回车交给 App 后，前面上屏的字不再当上文）。聊天框发出去以后也不接着前面的字，见 PY-11。
- **JVM**：`EngineCasesUatTest.enterPassedOnToTheAppDropsWhatWasCommittedBefore`；设备上不跑。

### PY-121 [P1] 候选词注音：查不到声调的生僻字标不带调的读音，没读音的候选和别的对齐
- **前提**：B0-设置；在 **通用输入** 里把 **候选词注音** 选「拼音」，回测试页（脚本从这里开始，自己选）。
- **操作**：打 lo，看候选栏里有没有 囖（通常排在前几个），点 ⌄ 展开候选（栏里没有就找到有它的那页），都截图；清空，打 haha，看候选栏里的表情和汉字候选。清空，接上实体键盘（脚本用模拟器的 USB 键盘），按 h a h a，看光标旁悬浮候选窗里的表情和汉字候选，截图；按 Esc，按 i p h o n e，看悬浮候选窗里的「iPhone」和别的候选，截图；按 Esc，拔掉实体键盘。（悬浮候选窗这两步在 Android 10 的 youmo29 上另跑一次，见 PY-121a：测试页在那里打不开。）把 **候选词注音** 换成「注音符号」，再打 lo，看同样两处。
- **预期**：拼音下 囖 上方是不带声调的 lo（它的声调查不到：词典把它收在 lo 下，声调表里没有这个读音），别的字照旧带声调；每一行里所有字的底边在一条线上，没有哪个格子的字比旁边高；表情这种没读音的候选也和有读音的候选底边对齐。注音符号下这个字不标（不带调的注音会被读成一声），字仍和旁边对齐；拆字、笔画查字出的这类字，注音符号下读音提示同样不标。悬浮候选窗（实体键盘）里没读音的候选（表情、「iPhone」这种英文）和有读音的一样高、底边对齐：看图（JVM 上悬浮候选窗只断言没读音的汉字「好」和有读音的「你」，表情、英文只在设备的图上看）。用户 2026-11-14 定。
- **JVM**：app `CandidateReadingsUatTest.aCandidateOfNoReadingStandsOnItsNeighboursBaseline`（候选栏，拼音和注音；图 `unread_pinyin_port`）、`ReadingBaselineTest.aGridCellOfNoReadingStandsOnItsNeighboursBaseline`（展开候选）、`ReadingBaselineTest.aFloatingCandidateOfNoReadingIsAsTallAndOnTheSameBaseline`（悬浮候选窗：只排没读音的汉字「好」和有读音的「你」，SDK 29 和 35 各跑一次，只守住算法：Robolectric 的字体没有不同高度的回退字体，撤掉修复也照过，Android 10–12 上的实际效果看 youmo29 上的截图，见 PY-121a；表情、英文不在里面，看设备的图）；真数据里的读音见 `:lib:ime-eval:uatTest` 的 `PinyinReadingUatTest.aCharacterOfNoKnownToneReadsToneless`（打 lo：拼音 囖 是 lo、春 是 chūn；注音 囖 不标、春 是 ㄔㄨㄣ）；读音本身已在 JVM 上用真数据断言，设备上照跑只看对齐（截图：每行的字底边在一条线上，没读音的候选和旁边的一样高；悬浮候选窗里的表情和英文只有这里看）。
- **iOS**：展开的候选：`ExpandedLooksHarnessTests.testTheirReadings`（拼音、注音都标，拼音时高一行）；没读音的和旁边对齐看图。

### PY-121a [P1] 候选词注音：Android 10 上悬浮候选窗里没读音的候选和别的对齐（输入测试台，手工）
- **前提**：youmo29 模拟器（Android 10，API 29），B0-设置，手工做到（运行器做 B0 时要打开测试页，这台上打不开）：系统语言简体中文、竖屏、不接实体键盘；`uat/tools/uat.py packs --port <youmo29 的端口> --no-voice`（装 debug 包、设为当前键盘、导入文字包）；装过、用过的再按 uat/README.md「重置」那三条 adb 命令重置（不要 `pm clear`，它连资源包一起删）；打开幽默输入法应用，停在设置首页。再装好输入测试台（`ANDROID_SERIAL=<youmo29> ./gradlew :testbed:installDebug`，uat/TESTBED.md）；在 **通用输入** 里把 **候选词注音** 选「拼音」。PY-121 的测试页要 API 34+，在这台上打不开，所以这一遍用测试台、手工做。
- **操作**：打开测试台 `types` 页（`adb shell am start -n org.fcitx.fcitx5.android.testbed/.MainActivity --es page types`），点 `text` 框；接上实体键盘（`ANDROID_SERIAL=<youmo29> uat/tools/emu-keyboard.sh up`），按 h a h a（`emu-keyboard.sh type haha`），看光标旁悬浮候选窗里的表情和汉字候选，截图；按 Esc（`emu-keyboard.sh key ESC`），按 i p h o n e，看悬浮候选窗里的「iPhone」和别的候选，截图；按 Esc，拔掉实体键盘（`emu-keyboard.sh down`）。
- **预期**：同 PY-121 的悬浮候选窗部分：没读音的候选（表情、「iPhone」这种英文）和有读音的一样高、底边对齐。Android 13 以下表情由它自己的回退字体排，有读音的字的行按汉字的行排，这两张图是这件事在 Android 10–12 上唯一的证据（JVM 上 Robolectric 没有不同高度的回退字体）。
- **JVM**：`ReadingBaselineTest.aFloatingCandidateOfNoReadingIsAsTallAndOnTheSameBaseline`（SDK 29 和 35 各跑一次，只守住算法，见 PY-121）；设备上看图，手工跑。

### PY-122 [P1] 编码行在输入框里：点框里的编码移光标
- **前提**：B-IF，输入测试台 `types` 页的 `text` 框，点 n i h a o。
- **操作**：点框里「ni hao」中间（不是两头）；点 a；点空格。
- **预期**：点了之后框里还是带下划线的「ni hao」，光标停在点的地方（点到的音节标出来，见 PY-430）；点 a 后 a 插在光标处（点在 n 后面就是「nai hao」），候选跟着变；空格后框里是选定的字，没有留下字母。
- **JVM**：`CodeInFieldUatTest.aTapInsideTheCodeListsItsSyllableAndMarksIt`（点进编码，引擎的光标跟着移，音节标出来）；设备上照跑。

### PY-123 [P1] 编码行在输入框里：在编码里选字，编码留下成为文字
- **前提**：B-IF，在「普通文本」框点 n i h a o。
- **操作**：在框里双击编码（或长按后拖选）。
- **预期**：「ni hao」留在框里成为普通文字（没有下划线）并被选中，候选栏清空；接着打字替换的是选中的这段，和选中任何文字时一样。
- **JVM**：`CodeInFieldUatTest.aSelectionMadeInTheCodeLeavesItAsTextAndTheEngineReset`。

### PY-124 [P0] 长按拼音打出的词：最上面一行是读音，点开是词卡，菜单项照旧
- **前提**：B0，「普通文本」框。
- **操作**：打 yinhang，长按候选「银行」；点最上面一行；点「行」那一行；点「‹ 银行」；点 **上屏**。
- **预期**：菜单第一行是「银行　yín háng　›」，下面 **屏蔽**、**固定首位**、**为什么排在这** 和以前一样多、一样的顺序；点开后是词卡：大字「银行」、yín háng、ㄧㄣˊ ㄏㄤˊ，银、行各一行（读音、注音、部首、笔画、›），下面 **上屏**、**复制**；点「行」是行的字卡，háng 在第一行（强调色），最上面「‹ 银行　yín háng」，下面只有 **复制「行」**；返回后又是词卡；点上屏，框里是「银行」。
- **JVM**：app `CandidateMenuUatTest.aHeldWordShowsItsReadingThenItsCardAndEachCharacters`（图 `reading_line`、`word_card_port`、`char_of_word`）、`CandidateMenuUatTest.copyFromAWordCardAndFromItsCharacter`、`CandidateMenuUatTest.theSameFromTheExpandedGrid`（展开的候选网格）；`:lib:ime-eval:uatTest` 的 `WordCardUatTest`（真数据：银行的读音和部首；聊天词前 100 个和全部常读错的词，卡上读音 == 候选栏读音，拼音、注音两种）；设备上照跑。
- **iOS**：`ios/tools/sim-test.sh` 的 testWordCard（你好：读音行 → 词卡 → 「你」的字卡 → ‹ 返回 → 上屏）。

### PY-144 [P1] 词卡点字、返回：整张卡在原处换，不闪、不从候选重新长出来，弹窗贴候选栏的边不动
- **前提**：B0，「普通文本」框。
- **操作**：打 yinhang，长按候选「银行」，点读音行；点「行」那一行；点「‹ 银行」。录屏或盯着看换卡的那一下。竖屏做一遍，横屏再做一遍。
- **预期**：点「行」，词卡在同一个弹窗里一帧换成字卡：不先消失、不变淡、不从候选那里缩小再长大；弹窗贴着候选栏的那条边不动（竖屏弹窗在候选栏上面，是下边；横屏在下面，是上边）、左右不变，只有另一条边随卡的高度变，不滑过去，也不压到候选栏上（卡比地方高时，菜单照旧能往下滑着看下面的项）。点「‹ 银行」换回词卡也一样。点读音行展开时照旧从候选那里长出来。字卡比词卡高、放不下而换到候选另一边时（悬浮键盘挪到中间偏下能见到），在新的那一边从候选重新长出来。Android 14 以下也不滑。
- **JVM**：app `CandidateMenuUatTest.aCharacterOfTheWordAndBackStayInTheSameWindow`（同一个弹窗、宽度不变、只在展开时从候选长出来、没变淡没缩小、系统的挪动动画关着，SDK 29 也跑）；设备上照跑（竖屏、横屏：弹窗的左右和贴候选栏的边，不压候选栏）；逐帧录屏见 `dev/design/061-wordcard-shots/`。

### PY-166 [P1] 词卡上下滑过以后，点字照样打开字卡
- **前提**：B0，「普通文本」框；词卡比弹窗能占的地方高、要滑着看（七个字的词卡一般放不下；放得下的屏幕上脚本记阻塞，靠 JVM 那条）。
- **操作**：打 zhonghuarenmingongheguo，长按候选「中华人民共和国」，点读音行；在词卡的字行上往上滑到底，点「和」那一行；点「‹ 中华人民共和国」返回，（回来时词卡若在最上面，先往上滑到底）往下滑到顶，点「华」那一行。
- **预期**：两次滑动字行都跟着动；两次都打开那个字的字卡（最上面「‹ 中华人民共和国」）；滑动停下后第一次点就打开，不用点两下。
- **JVM**：app `WordCardScrollUatTest.aWordCardScrolledToItsEndStillOpensARowOnTheFirstTap`（查过词卡确实能滚）。

### PY-125 [P1] 多音字由词定读音：行业的行读 háng，行走的行读 xíng；字卡里那个读音排第一
- **前提**：B0，「普通文本」框。
- **操作**：打 hangye，长按「行业」，点读音行，点「行」；清空，打 xingzou，长按「行走」，点读音行，点「行」。
- **预期**：行业 读音行是 háng yè，行的字卡第一行是 háng；行走 读音行是 xíng zǒu，行的字卡第一行是 xíng（强调色）；两个字卡别的读音照旧都在。
- **JVM**：`WordCardUatTest.theExamplesReadAsTheDesignHasThem`（真数据：行业、行走）；设备上不跑。

### PY-126 [P1] 长按单字：读音行「行　háng / xíng…」，点开是完整字卡，上屏、复制都在
- **前提**：B0，「普通文本」框。
- **操作**：打 hang，长按候选「行」；点最上面一行。
- **预期**：第一行是「行　háng / xíng…」（打的读音在前）；点开是和手写一样的完整字卡（读音、例词、部首、笔画、拆字、笔顺），háng 在第一行，下面 **上屏**、**复制**，再下面菜单项照旧。
- **JVM**：app `CandidateMenuUatTest.aHeldCharacterOpensToItsFullCard`；设备上不跑。

### PY-127 [P1] 错音打的词：jiaose 出的「角色」读音行是 jué sè，和候选栏标的一样
- **前提**：B0，「普通文本」框；**候选词注音** 关。
- **操作**：打 jiaose，长按「角色」。
- **预期**：读音行是「角色　jué sè」（真读音，不是打的 jiao se），和候选栏上方的提示一样。
- **JVM**：`WordCardUatTest.theExamplesReadAsTheDesignHasThem`、`WordCardUatTest.theCardReadsAsTheBarOnTheChatWordsAndTheMisreadings`（全部常读错的词）；设备上不跑。

### PY-128 [P1] 混着字母、数字的候选只给汉字成行；表情候选和英文没有读音行
- **前提**：B0，「普通文本」框。
- **操作**：打 kalaok，长按「卡拉OK」；打 haha，长按表情候选；长按英文候选（打 hello，长按「hello」）。
- **预期**：卡拉OK 的读音行是 kǎ lā OK，词卡只有卡、拉两行；表情、英文候选长按第一行是候选本身（没有读音、没有 ›），菜单项和以前一样。
- **JVM**：app `CandidateMenuUatTest.noReadingLineWhereTheEngineHasNoCard`（快速输入的条目也没有）；设备上不跑。

### PY-129 [P1] 联想词长按也有读音行，不再联想、屏蔽照旧在下面
- **前提**：B0，「普通文本」框；**联想下一个词** 开。
- **操作**：打 nihao，点空格上屏，长按联想里的一个词。
- **预期**：第一行是这个词的读音行，点开是词卡；下面 **不再联想**、**屏蔽** 照旧。
- **JVM**：app `CandidateMenuUatTest.aPredictionHasItsReadingLineOverItsLines`（读音行在不再联想、屏蔽上面）；设备上不跑。

### PY-130 [P2] 查不到声调的字：拼音样式写 lo（不带调），注音样式留空，字卡第一行是 lo
- **前提**：B0，「普通文本」框。
- **操作**：打 lo，展开候选找到「囖」，长按它；点读音行。
- **预期**：读音行是「囖　lo / …」（不带调）；字卡第一行是 lo；注音键盘上读音行不写注音。
- **JVM**：`WordCardUatTest.theExamplesReadAsTheDesignHasThem`（真数据）；设备上不跑。

### PY-131 [P1] 繁體输出下长按「銀行」也出词卡，字是銀、行，读音 yín háng；手写的字也有字卡了
- **前提**：B0，「普通文本」框；简繁切换到繁体。
- **操作**：打 yinhang，长按「銀行」，点读音行；切到手写，写一个字，长按它。
- **预期**：读音行「銀行　yín háng」，词卡里是銀、行两行，部首按繁体字（銀 金）；手写的字长按直接是字卡（以前繁体输出时没有）。
- **JVM**：`EngineCasesUatTest.traditionalOutputHasTheCardOfItsCharactersAsShown`；设备上不跑。

### PY-132 [P1] 编码写进输入框时长按看词卡、复制，框里的拼音不动、不被留下
- **前提**：B-IF，「普通文本」框。
- **操作**：打 yinhang，长按「银行」，点读音行，点「行」，点 **复制「行」**。
- **预期**：框里一直是带下划线的「yinhang」，长按、展开、点字、复制都不变；剪贴板里是「行」；接着点候选照常上屏，不留拼音。
- **JVM**：app `CandidateMenuUatTest.withTheCodeInTheFieldTheCardLeavesItAsItIs`；设备上不跑。

### PY-133 [P1] 超过 8 个字的候选只有读音行：读音折行，没有 ›，点了不展开，菜单项照旧；8 个字以内照常有词卡
- **前提**：B0，「普通文本」框。
- **操作**：打一整句（比如 womenjintianxiawuquyinhangbanshi），长按整句候选；点第一行。
- **预期**：第一行是整句，下面是它的读音，折行，最多 4 行；没有 ›，点了不变；读屏读成文字，不是按钮；菜单项照旧。8 个字以内的候选照常有词卡。
- **JVM**：app `CandidateMenuUatTest.aLongCandidateHasItsReadingAloneWrapped`（图 `long_line`）；设备上不跑。

### PY-184 [P1] 鸿蒙：长按候选的菜单，固定首位、屏蔽和撤销
- **前提**：B0，鸿蒙。
- **操作**：打 shi，长按第二个候选；点 **固定首位**，点提示里的 **撤销**；再长按第二个，点 **屏蔽**，点 **确定屏蔽**，点 **撤销**。
- **预期**：菜单有固定首位、往后排、屏蔽、为什么排在这；固定后它排第一，码行右边提示「已固定「…」」和撤销，撤销后次序照旧；点屏蔽先说范围，确定后它不再出现，撤销后回来。

### PY-200 [P1] iOS：长按候选的菜单，展开候选
- **前提**：B0，iOS。
- **操作**：打 shi，长按第三个候选，点 **固定首位**，点提示里的 **撤销**；再长按它，点卡片旁边；点 ⌄，长按表格里第一个；点卡片旁边；长按表格第五个，点 **屏蔽**、**确定屏蔽**，再点这一格；再打 shi，长按第一个候选，点栏上的第二个；点 ⌄，点「事」；再打 shi，点 ⌄，点右边的向下翻页，点一个词；再打 shi，长按 ⌄。
- **预期**：菜单盖在键上；固定后栏上提示带撤销，撤销后次序照旧；点旁边菜单收起，什么也没上屏；⌄ 展开前后在同一处，表格从栏上的候选之后接着排，在最上面时向上翻页是灰的；屏蔽后这一格马上换成下一个词，点它上屏的就是它；菜单开着时点栏上的候选只关菜单，不上屏；移了光标菜单也收起；点的词上屏，键盘回来，后面有联想时也一样；长按 ⌄ 收起键盘。
- **iOS**：`ios/tools/sim-test.sh` 的 testCandidateMenu、testMenuGoes、testExpanded、testExpandedBlocked，testExpandedPredicting（`unit` 的 harness 测试）；长按 ⌄ 手工看。
### PY-185 [P1] 鸿蒙：长按候选的读音行，点开是词卡、字卡
- **前提**：B0，鸿蒙。
- **操作**：打 yinhang，长按「银行」；点第一行；点「行」；点最上面的「‹ 银行」；点 **上屏**。清空，打 yinhang，长按第二个候选，点第一行，点 **上屏**。清空，打 yinhang，点 ⌄ 展开，长按候选栏上没有的一个（多是单字），点第一行，点 **上屏**。
- **预期**：菜单第一行是「银行　yín háng　›」，下面的菜单项照旧；点开是词卡（拼音、注音，银、行各一行）；点「行」是行的字卡，háng 在第一行（强调色），下面是部首、笔画、拆字、笔顺和 **复制「行」**；返回是词卡；上屏后框里是「银行」，菜单关了。后两次上屏的是长按的那个（第二个候选；展开页里的单字上屏后拼音行以它开头，剩下的拼音接着打），不是第一个。不学习的框里只有读音行和卡片，没有菜单项（脚本不测）。

### PY-301 [P1] 鸿蒙：展开候选底栏点声调：筛候选，这一页留着
- **前提**：B0，鸿蒙。
- **操作**：打 shi，点 ⌄ 展开候选；点底栏的 **笔** 换成声调；点 ˋ；再点「是」。
- **预期**：同 PY-145：拼音行后面多一个 ˋ，候选按声调筛（「十」没了，「是」还在），这一页还开着，没有选上候选；候选区上下拖翻页。之后点候选照常上屏。

### PY-302 [P2] 慢起笔是长按（0.7.3 不修，照现状）
- **前提**：笔画开。
- **操作**：打 hao，按住 q 不动超过长按时间（默认约 0.3 秒，长按列表弹出），再往下划；松手。
- **预期**：弹的是 q 的长按列表，不画笔画、编码行末尾没有笔画；松手打出列表里选中的字符并结束拼音（和 docs/pinyin.md § 笔画筛选「慢起笔是长按」一样）。按下就划才是笔画。
- **JVM**：`StrokeUatTest.aSlowStartWhileTypingIsTheLongPressNotAStroke`（按住过了长按延迟再划，不发笔画）；Rust `key_touches/tests.rs` 的慢起笔（打字时超过长按延迟才移动 → 交还长按）；设备上跑一遍。
- **iOS、鸿蒙**：手工照做（规则在共用的 Rust 触摸里，两边还没有 harness 测试）。

### PY-303 [P2] 灵敏度三档在竖屏、横屏、悬浮各画一次短撇
- **前提**：笔画开。
- **操作**：**筛选灵敏度** 分别设「高」「中」「低」；竖屏、横屏、悬浮键盘下各打 hao，在 o 上往左下画约半个键高（0.48 个键高）的撇。
- **预期**：「高」三种都认出撇；「中」刚好过 0.48 个键高时认出；「低」都当点按 o。横屏、悬浮时键矮，同样按那时的键高算（不短于 16dp）。
- **JVM**：`StrokeUatTest.theSensitivityIsReadAtEachTouch`（竖屏全键盘、九键按键高）；三档 × 三种键高见 Rust `stroke_lift.rs`、`key_touches/tests.rs`；横屏、悬浮设备上跑。
- **iOS、鸿蒙**：手工照做（同 PY-302；iOS 没有悬浮键盘）。

### PY-310 [P1] [共用] 分词一按就显示，退格删它看得见
- **前提**：B0（全拼，全键盘）。
- **操作**：点 x i，点 ⇧ 位置上的「分词」，看编码行；再点一次分词，看编码行；点 ⌫，看编码行；再点分词、a n，看编码行和候选。另在空的编码行里先点一下分词（没打字时那里是 ⇧，换成 14 键或在九键上点 1）。
- **预期**：点了分词编码行马上是 `xi'`（修好前还是 `xi`，看不出按了）；紧接着再点分词什么都不变，仍是 `xi'`；⌫ 删掉这个 `'`，编码行回到 `xi`；再点分词、a n 后是 `xi'an`，候选有「西安」。光标前什么都没有时点分词什么都不打出来。
- **JVM**：`PinyinSeparatorUatTest.aSeparatorShowsAtOnceAndOneIsEnough`（真数据：xi' 显示 xi'，再按一次不变，退格回 xi，接着 an 有西安），Rust 的同一套由 parity/session 金文件对齐；设备上照跑（编码行画出来的样子）。

### PY-311 [P1] [共用] 符号候选：打符号的名称出符号
- **前提**：B0；另外在 **通用输入** 里打开 **符号候选**（默认关）。
- **操作**：打 s h e s h i d u，看候选；点「℃」。再打 b u d e n g y u，看候选；清空，打 d a y u，看候选。最后把 **符号候选** 关掉，再打 sheshidu。
- **预期**：sheshidu 的第一个是「摄氏度」，第三个候选起有「℃」（还有「°C」），点了框里是「℃」；budengyu 第一个是「不等于」，第三个起有「≠」；一个名称最多三个符号，排在这个词的表情前面。名称不用是第一个候选，在前五个里就出：dayu 第一个是「大雨」、「大于」在前五个里时也有「＞」；几个名称都有符号时按候选的排位给，合起来最多三个。关掉后 sheshidu 不再有「℃」。
- **JVM**：`AsideNamesUatTest.aSymbolNameNotFirstStillBringsIt`（app，经 Rust 宿主的小数据：大雨第一、大于第二，出 ＞；关掉不出）；Rust `phrase::symbols` 的测试（表的格式、加号给 + ＋、摄氏度给 ℃ °C）、`phrase::aside` 的测试（符号在表情前、最多三个、不重复、已在候选里的不再给；前五个候选的名称按排位给、第六个不算、只读了一部分的不算）、`phrase::symbols::no_symbol_is_letters_one_types_anyway`（不收 km、USD 这样的字母组合）；会话：`session_parity.rs` 的 `a_symbol_named_is_offered_never_learned_and_blockable`（拼音：排在第三个起、只能屏蔽、选了不学、屏蔽后不再给）和 `a_symbol_name_among_the_first_five_is_offered_by_rank`（第三、第五个候选的名称也给，几个名称按排位、合起来最多三个）、`table_session_parity.rs` 的 `a_symbol_named_follows_its_word_and_after_a_word_put_in_alone_leads_the_predictions`（五笔：候选里和自己上屏后的联想里都有，点了替换刚上屏的字）；设备上照跑。

### PY-312 [P1] 鸿蒙：符号候选
- **前提**：B0，鸿蒙；另外在设置 → 通用输入 · 中文输入法里打开 **符号候选**（默认关）。
- **操作**：同 PY-311。
- **预期**：同 PY-311。

## 辅助码

### PY-340 [P1] 自然码辅助码：zhen 点 形 打 j v，「镇」第一；⌫ 先删字母再退出
- **前提**：B0；**通用输入 → 拼音 → 辅助码** 选「自然码」。
- **操作**：打 zhen，看候选栏 ⌄ 左边；点 **形**；打 j；再打 v；按 ⌫ 三下；再点 **形**、打 j、按空格。
- **预期**：打 zhen 后 ⌄ 左边有 **形**（没开辅助码时没有）：一块圆角小方块，底色和字色与 分词、⌫ 一样，字比候选小，不像又一个候选。点了 形 它点亮（换成回车键的颜色），编码行 `zhen ·`，候选上方小字是每个字的码（「镇」上 `jv`）。打 j 只留第一个字码头是 j 的（「镇」「针」在，「真」uj、「侦」rv 没了），编码行 `zhen ·j`；打 v 后「镇」第一，`zhen ·jv`。⌫ 一下回到 `zhen ·j`，两下 `zhen ·`（候选回到原样，形 还亮），三下 形 熄了、编码行 `zhen`，拼音还在。最后空格上屏的是 j 留下的第一个（「镇」或「针」），不是原来的首选「真」。
- **JVM**：`FilterBarUatTest.theAuxCodeButtonIsShownAndLitAsTheEngineSaysAndATapIsTheHostsKey`（形 照引擎的回答出现、点亮，点了发 `FILTER_AUX`）、`BarToolbarThemeTest.theAuxCodesButtonIsAFunctionKeysBlockUnlessTheToolbarHasAFill`（底和字是 ⌫ 键的颜色，点亮是回车键的；主题给工具栏按钮设了底色或圆角时照主题画，和别的工具栏按钮一样）。
- **Rust**：`typist` 的 `an_aux_code_keeps_the_candidates_whose_first_character_fits_and_space_picks_the_first_kept`（fixture 数据，cargo test）；码表的读法 `stroke::aux_code`，筛法 `stroke::filter` 的 aux 测试。
- **设备**：脚本（点 形 前后各截一张图看它的样子）。
- **iOS、鸿蒙**：形 的样子手工看，同上（iOS `CandidateBar.swift`、鸿蒙 `CandidateBar.ets` 同一套颜色）。

### PY-341 [P2] 18 键上键上哪个字母都算；注音没有 形
- **前提**：B0；辅助码选「自然码」。
- **操作**：换 18 键打 zhen，点 **形**，点 18 键上 j 所在的键（jk）。换成注音九键，打 ㄓㄣ，看 ⌄ 左边。
- **预期**：18 键上有 **形**；点 jk 那个键，候选里留下第一个字码头是 j 或 k 的，编码行 `zhen ·j`（显示键上第一个字母）。注音上没有 **形**。九键见 PY-384，乱序17 见 SP-95。
- **Rust**：`a_grave_starts_and_ends_an_aux_code_and_some_keyboards_have_none`（注音）、`an_aux_code_typed_on_the_18_keys_takes_any_letter_of_a_key`（18 键上打拼音和辅码，xc 的 c、bn 的 b 都算）、`aux_codes_are_typed_on_the_26_18_14_and_nine_keys_and_luan17s`。
- **设备**：脚本（18 键）；注音手工。

### PY-431 [P1] 内置的辅助码：魔然、墨奇码、鹤形、虎码首末、五笔 86/98 前两码各按自己的码筛
- **前提**：B0；文字包 v5。
- **操作**：**通用输入 → 拼音 → 辅助码** 依次选「魔然」「墨奇码」「鹤形」「虎码首末」「五笔 86 前两码」「五笔 98 前两码」，每次打 zhen，点 **形**，再打「镇」的码：魔然 `jv`，墨奇码、鹤形 `jb`，虎码首末 `zh`，五笔 `qf`。换到双拼乱序17，再各选一遍，打 Z S 看候选栏。
- **预期**：每种打完两个字母「镇」都在，点了 形 后「镇」上方写的就是这个码。乱序17 上魔然、墨奇码、鹤形有 **形**，虎码首末和两种五笔没有。文字包是 v4 时：**自然码** 照样能用；选项里另六种后面写着「需要文字包 v5」，点了提示「这份码表需要文字包 v5」、选择不变；从备份恢复成其中一种时照常打字，没有 **形**，不报错。iPhone 的选项里没有「魔然」（v4 时是另五种写着「需要文字包 v5」）；恢复选了魔然的安卓备份，**辅助码** 显示「关」、下面没有 **辅助码方式**，打字没有 **形**、不报错，再从 iPhone 备份、恢复到安卓上仍是「魔然」；在 iPhone 上导入 moran_chai.txt 后打 zhen 点 **形** 打 `jv`，「镇」在。
- **JVM**：`InputMethodSettingsTest.anAuxCodeOfTheTextPacksNeedsItsTable`。
- **Rust**：`typist` 的 `an_aux_code_of_the_text_packs_is_offered_where_the_pack_has_its_table`；`ffi-ios` 的 `a_choice_the_iphone_has_no_table_for_is_off`；转换 `youmo-dict` 的 `aux_codes` 测试。
- **设备**：手工（要 v5 的文字包）。

### PY-384 [P1] 九键的自然码辅助码：点 形 后按字母所在的键，候选上方写着字母
- **前提**：B0-九键；辅助码选「自然码」。
- **操作**：打 9436（zhen），看 ⌄ 左边；点 **形**；按 5（JKL），再按 8（TUV）；按 ⌫ 三下。再点 **形**、按 5，点左边一列的一个音节；再打一遍、点 **形**、按 5，按 1（分词）。换九键双拼（方案自然码）打 83（zhen 的 vf），点 **形**，按 5、8。
- **预期**：九键上有 **形**。点了以后候选上方写的是字母（「镇」上 `jv`），不是数字。按 5 后留下第一个字码头是 j、k、l 的，「镇」「针」在，「真」uj 没了；编码行写留下的第一个候选的字母。再按 8 后「镇」在最前面几个里，编码行 `zhen ·jv`。⌫ 先删字母再退出。点音节、按 1 都先退出辅码（**形** 熄掉），再照常定音节、分词。九键双拼一样。
- **Rust**：`typist` 的 `an_aux_code_on_the_nine_keys_takes_any_letter_of_a_key`、`…_takes_a_letter_pressed_again_as_its_key`（连按选字母）、`…_goes_by_the_users_own_letters`（按键字母改过的、哪个键上都没有的字母）、`an_aux_code_on_shuangpins_nine_keys_takes_any_letter_of_a_key`。
- **设备**：脚本（九键 9436、形、5、8，截图看候选上方的字母）；左列、1、九键双拼手工。横屏也看一眼候选上方的字母放得下。
- **iOS**：`ios/tools/sim-test.sh` 的 testAuxCodeOnTheNineKeys。
- **鸿蒙**：`harmony/tools/harness.sh` 的 anAuxCodeOnTheNineKeysIsInLetters。

### PY-385 [P1] 辅助码方式：逐字一个字一个字母，任意字哪个字对上都行
- **前提**：B0；辅助码选「自然码」。
- **操作**：**辅助码方式** 选「逐字」，打 zhending，点 **形**，打 j、b，看候选和上方的字母；点单字「镇」，看编码行；按 ⌫ 到「镇」退回拼音。选「任意字」，打 zhending，点 **形**，打 b、p。选回「首字」，打 zhending，点 **形**，打 b。九键、「逐字」下打 9426，点 **形**，按 2、2，再按一次 2。
- **预期**：逐字：没打字母时「镇」上方写 `j`、「定」上方写 `b`；打 jb 后「镇定」在最前面，编码行 `zhen ding ·jb`。选「镇」后剩 `镇ding ·b`，只列码头是 b 的（「定」在）；⌫ 退回后字母也回来。任意字：没打时候选上方把每个字的码都写出来，打 bp 后「镇定」留着，只有「定」上方写 `bp`。首字：打 b 后「镇定」没了（和 0.7.3 一样）。九键：按 2、2 后「西安」留着，不管它原来在第几页；再按的 2 不算，候选和编码行不变。
- **Rust**：`typist` 的 `an_aux_code_a_character_each_goes_on_past_a_pick`；`partial_picks` 的 `a_letter_each_goes_on_for_a_word_past_the_first_page`（9426 形 2 2）；`stroke::filter` 的 aux、任意字测试。
- **设备**：脚本（三种各一遍，截图看候选上方的字母）；选「镇」以后和九键那一步手工。
- **iOS**：`ios/tools/sim-test.sh` 的 testAuxCodeALetterACharacter。
- **鸿蒙**：`harmony/tools/harness.sh` 的 anAuxCodeALetterACharacter。

### PY-386 [P1] 笔画、声调也能选首字、逐字、任意字；几种一起用各算各的
- **前提**：B0。
- **操作**：打 yinhang，展开候选，底栏点 ˊ ˊ（默认）；点 ×。**通用输入 → 声调筛选方式** 选「首字」，同样点 ˊ 再点 ˇ；选「任意字」，打 zhongguo 点 ˊ。**笔画筛选方式** 选「任意字」，打 zhongguo，底栏点 丨 乛 一 一。再把 **辅助码** 选「自然码」、**辅助码方式** 选「任意字」，打 zhending，展开候选选 **调** 点 ˋ，收起，点 **形** 打 b、p。
- **预期**：默认（逐字）ˊ ˊ 留「银行」，和以前一样。首字：点 ˇ 换掉 ˊ，只留第一个字读三声的。任意字：点 ˊ「中国」留着（国是二声）；点 丨 乛 一 一「中国」留着（国是这样起笔）。一起用时「镇定」留着：各按自己的方式对上。只选了前面几个字时，「首字」「任意字」的筛选跟着清掉。
- **Rust**：`stroke::filter` 的任意字、声调首字、几种方式一起用的测试。
- **设备**：手工。

### PY-313 [P2] [共用] 拼音 14 键：UI 键的音节条列出 U I，逐个定字母打出 ing
- **前提**：B0，拼音的 **键盘** 选「14 键」。
- **操作**：点 UI，看编码行上面的音节条；点条上的 **I**；再点 BN、GH，条上依次点 **N**、**G**；看候选。
- **预期**：点 UI 后音节条最后是 **U I**（以前 UI 一项都不列）；定完 I N G 候选第一个是 `ing`。18 键一样。
- **JVM**：`EngineCasesUatTest.theFourteenKeysUiOffersItsLettersOneByOne`。

### PY-362 [P2] [共用] 滑行输入：移动光标以后点另外的读法，整个换掉
- **前提**：B0-拼音，**在键上划** 选 **滑行输入**。空框。
- **操作**：划 n-i-h-a-o；点编码行 i 和 h 之间；点第一个候选后面的「鸟」（或别的读法）。再划一次，把光标移到最前面，再点。九键、五笔（划 w-q-i-y）各来一遍。
- **预期**：每次框里只有点的那个词，编码行收起，不留 `hao`。
- **JVM**：Rust `another_reading_of_a_glide_replaces_it_wherever_the_cursor_is`。

### PY-366 [P2] 候选词注音：小女儿、幸运儿的「儿」读 ér，孙女儿、哪儿照旧是儿化
- **前提**：B0-拼音，**候选词注音** 选拼音。空框。
- **操作**：依次打 xiaonver、xingyuner、shiguanyinger、sunnver、naer，看候选上的注音；长按「小女儿」看词卡。
- **预期**：小女儿 xiǎo nǚ ér、幸运儿 xìng yùn ér、试管婴儿 shì guǎn yīng ér；孙女儿 sūn nǚ r、哪儿 nǎ r。词卡和候选上的一样。
- **JVM**：`WordCardUatTest.aWordAChildWordEndsIsReadErOnTheBarAndTheCard`（:lib:ime-eval:uatTest，真数据）；Rust `a_word_a_child_word_ends_is_read_er_apart_and_the_rest_keep_their_r`。

### PY-368 [P2] 几个词连成的词，声调跟着里面的词
- **前提**：B0-拼音，**候选词注音** 选拼音；装的是新的文字包。空框。
- **操作**：依次打 duoshaonian、liuliangji、gongyingshang、haoqiguai、zhengyinwei 看注音；打 zhengyinwei，声调筛选依次点 ˋ ˉ ˋ。
- **预期**：多少年 duō shǎo nián、流量计 liú liàng jì、供应商 gōng yìng shāng、好奇怪 hǎo qí guài、正因为 zhèng yīn wèi；筛选后「正因为」还在。
- **JVM**：Rust `a_word_has_the_tones_of_the_listed_words_it_is_made_of`（youmo-dict）。

### PY-367 [P1] [共用] 18 键、14 键、九键的简拼：z、c、s 也当 zh、ch、sh
- **前提**：B0-拼音18键，**简拼** 开，**模糊音** 全关。空框。
- **操作**：依次打 z g、z d、s j、s m 对应的键，看第一页候选；换 14 键打 z d；换九键依次打 7 5、2 9。
- **预期**：18 键第一页分别有中国、知道、时间、什么；14 键有知道；九键 7 5 有时间，2 9 有出现。
- **JVM**：`AbbreviationsUatTest.onGroupedKeysZCAndSStandForZhChAndShToo`（:lib:ime-eval:uatTest，真数据，三种键盘的候选）；Rust `a_z_c_or_s_key_mid_input_stands_for_zh_ch_or_sh_too_as_an_initial`。

### PY-420 [P1] 点编码行中间的音节，只改这一个音节
- **前提**：B0-九键。空框。
- **操作**：打 6442662，点编码行里的 `hao`；在左边一列点 `gao`；点编码行末尾右边的空处。再点 `gao`，点候选里的一个字；按空格。
- **预期**：点了以后 `hao` 标出来，左边一列是 hao、gao、gan、han 等同样几个键的读法，候选都是单字，这几个读音的都有，第一个是原来那个字；点 `gao` 后编码行是 `ni gao'ma`，候选回到整句；点字后编码行中间是这个字，前后仍是拼音；空格上屏的整句里这个位置是选的字。标着时在同一个音节里点别的位置只挪光标，在光标处再点一下就放开。18 键、14 键、乱序17 上点编码行时，编码和右边的音节条之间不多出空处，点最后一个字母的右半边回到整句。横屏、悬浮一样；编码行选「输入框里」时见 PY-430。
- **JVM**：core `pinyin_typing::marked`、`runtime::luan17_bar`（辅助码），typist `a_syllable_listed_is_filtered_and_the_pick_is_its_own`（笔画、单字）；光标、点击位置见 board `code_row`。

### PY-430 [P1] 编码行在输入框里：点框里的一个音节，只改这一个音节
- **前提**：B-IF，输入测试台 `types` 页的 `text` 框（鸿蒙：App 的输入测试框）。
- **操作**：点 n i h a o m a，点框里的 `hao`；点候选里另一个单字；再点 `ma`，点拼音末尾；按空格。
- **预期**：点了以后框里还是「ni hao ma」，带下划线；键盘上方的小条也显示这行编码、标着 `hao`；安卓框里的 `hao` 还有底色（Compose、Flutter 的框不画）。候选都是 hao 的单字。点字后只有中间变成这个字，候选回到整句，小条收起。点末尾回到整句的候选。空格上屏三个字，中间是选的字，框里没有留下字母，也没有多打一份。网页、Compose 的框一样，在同一个地方再点一下只有原生框会放开。
- **JVM**：`CodeInFieldUatTest.aTapInsideTheCodeListsItsSyllableAndMarksIt`、`aTapAtTheCodesEndIsTheWholeCodes`、`aTapAtTheFieldsCursorIsWhereTheStripPutIt`，board `code_row`；鸿蒙 `PanelsHarness/aTapInTheFieldsCodeListsItsSyllable`、`PanelsHarness/aCommitToldAfterTheNextCodeIsNoTap`（上屏的字和下一段编码一起写进框里）、`PanelsHarness/aTapToldTwiceIsOne`、`PanelsHarness/aFieldTheAppEmptiedIsNotTapped`。

### PY-421 [P1] [共用] 改过以后按退格撤销，光标照旧能插字母
- **前提**：B0-九键。空框。
- **操作**：打 6442662，点 `hao`，点 `gao`，再点 `ma` 选一个字，按 ⌫ 两次；点 `hao` 中间，按 ⌫。
- **预期**：两次 ⌫ 依次撤销选的字和 `gao`，回到 `ni hao ma`，一个数字都不少；最后一次删的是光标前面的数字，标出来的音节放开。
- **JVM**：core `pinyin_typing::marked` 的 `a_change_is_one_syllables_and_one_backspace_takes_it_back_on_every_keyboard`（九种键盘随机打）。

### PY-422 [P2] 转屏后定下的音节和打的键都还在
- **前提**：B0-九键。空框。
- **操作**：打 6442662，点 `hao` 选一个字，转屏。
- **预期**：编码行和转屏前一样，中间还是选的字，前后的拼音一个字母都不少。

### PY-423 [P2] 读屏时每个音节单独能点
- **前提**：B0-九键，TalkBack 开（鸿蒙、iPhone 用各自的读屏）。
- **操作**：打 6442662，手指在编码行上移动，在 `hao` 上双击；在最后一个音节 `ma` 上双击；再移到行末尾双击。再接着打，直到编码行右边没有空处，同样摸最后一个音节和行末尾。
- **预期**：念「hao，第 2 个音节，共 3 个」，双击后候选是它的字；`ma` 念「ma，第 3 个音节，共 3 个」，双击后候选是它的字；末尾念「整句」，双击后回到整句候选。编码行右边没有空处时，最后一个音节照样念得到、点得了，「整句」在它最后一个字母的右半边，不把整个音节盖住。

### PY-424 [P2] [共用] 改过音节再按分词，退格一次只撤一样
- **前提**：B0-九键。空框。
- **操作**：打 6442662，点 `ma`，点 `na`；再点 `na`，选「那」；按 1（分词）；按 ⌫ 三次。
- **预期**：分词按下后末尾显示 `'`；第一次 ⌫ 只撤「那」（`ni hao na'`），第二次撤 `na`（`ni hao ma'`），第三次才删 `'`；字母一个都不少。
- **JVM**：core `pinyin_typing::marked` 的 `one_backspace_takes_back_the_character_and_the_next_its_reading`、`a_separator_typed_after_a_change_stays_when_the_reading_is_given_back`。

### PY-425 [P2] [共用] 选的还是原来那个读法或字，不多占一次退格
- **前提**：B0-九键。空框。
- **操作**：打 6442662，点 `hao`，点 `gao`；再点 `gao`，左边一列还点 `gao`，点编码行末尾右边的空处；按 ⌫。点 `hao` 选「号」，再点「号」还选「号」；按 ⌫。
- **预期**：两回都是按一次 ⌫ 就回到 `ni hao ma`。
- **JVM**：core `pinyin_typing::marked` 的 `what_is_chosen_or_taken_already_costs_no_backspace_again`。

### PY-426 [P2] 整框的字删掉、剪切、清除以后，联想和选字不再接着它
- **前提**：B0，空框；q 的上滑设成 **清除**。
- **操作**：打「你好」上屏，全选，点 **剪切**，看候选栏，再打 s h i j i e；清空，再打「你好」上屏，全选后按 ⌫，同样看；再打「你好」上屏，上滑 q，同样看。
- **预期**：三遍都一样：框空了以后栏上不再列「你好」后面的联想，shijie 的候选和在刚点进来的空框里打的一样。
- **JVM**：`ContextAfterEmptyingTest.allSelectedAndCut`、`ContextAfterEmptyingTest.allSelectedAndDeleted`、`ContextAfterEmptyingTest.clearedByASwipe`；设备上不跑。

### PY-427 [P2] [共用] 点选了前面的字，再改后面的音节，前面选过的字还记着
- **前提**：B0-九键。空框。
- **操作**：打 6442662，点编码行里的 `ni` 选「泥」，再点候选里的「泥」；点 `hao` 选「号」；再按 2；在空格上往左滑，光标停在「泥」后面，按 ⌫。
- **预期**：点候选「泥」后编码行以「泥」开头、后面是 `hao ma`；按 ⌫ 撤销的只是点选，编码行还以「泥 」开头（带空格），没有变回 `ni`。
- **JVM**：core `pinyin_typing::marked` 的 `a_change_after_a_piece_picked_leaves_what_was_chosen_under_it`（后面的音节选字、换读法各一遍）。

### PY-428 [P1] [共用] 全键盘点编码行选一次字，下次只排到前面，选两次才第一
- **前提**：B0（全键盘），学习记录是空的。空框。
- **操作**：打 nihaoma，点编码行里的 `hao` 选「号」，空格上屏「你号码」；再打 nihaoma，看第一个候选；照样再选一次、上屏，再打 nihaoma。
- **预期**：选过一次第一个仍是「你好吗」，两次以后是「你号码」。双拼一样。
- **JVM**：core `pinyin_typing::marked` 的 `a_character_chosen_on_letter_keys_is_recorded_against_what_stood_first`；九键见 T9-119。

### PY-437 [P1] [共用] 点一个音节，直接选别的读音的字
- **前提**：B0-九键；**在键上划** 选 **笔画/声调筛选**。空框。
- **操作**：打 6442662，点编码行里的 `hao`，看候选；点「高」，再点编码行里的「高」，看左边一列；按 ⌫。再点 `hao`，在键上画一横，看候选；⌫ 撤掉这一笔。点左边第一个 `hao`，看候选；再点声调 ˇ，看候选，⌫ 撤掉；点左边的 `gao`。清空，打 9494，点第一个音节选「蜥」，再点「蜥」，按空格。换 14 键、18 键、乱序17、注音九键、双拼九键和自己分组的键盘，各点一个音节选一个别的读音的字；最后换全键盘打 nihaoma 点 `hao`。
- **预期**：第一个是「好」，后面「高」「号」「感」这些不同读音的混着排；点「高」后只有中间变成「高」，前后的拼音不动，再点它左边第一个是 gao；⌫ 一次回到 `ni hao ma`。画一横后只留一横起笔的字，几个读音的都可以有。点左边的 `hao` 以后还停在这个音节上，编码行不变，候选只剩 hao 的字，点了声调只剩其中这个声调的；点 `gao` 后回到整句，编码行是 `ni gao'ma`。再点「蜥」它排第一，按空格还是「蜥」。注音九键上一个键的音节（是 ㄕ）也排在左边第一个。全键盘只列 hao 的字。
- **JVM**：core `pinyin_typing::mixed`。

### PY-438 [P2] [共用] 点音节选了平时不主动列的字，后面照样是拼音
- **前提**：B0-九键。空框。
- **操作**：打 6422662，点编码行里的 `cao`，展开候选选「艹」；看编码行。
- **预期**：编码行是 `ni 艹 ma`，「艹」后面还是一个个音节，没有数字；还能接着点后面的音节改。
- **JVM**：core `pinyin_typing::mixed` 的 `a_character_held_off_the_first_page_chosen_leaves_the_rest_as_it_reads`。

### PY-436 [P2] [共用] 按笔画查出的字也能按声调筛
- **前提**：B0；**在键上划** 选 **笔画/声调筛选**。
- **操作**：点 u p s h，看候选；⌄ 展开，底栏点 ˋ；⌫，点 ˇ。拆字（u 后打各部分的拼音）再做一遍。
- **预期**：点了声调只留读这个声调的字（ˋ 留「段」，ˇ 留「使」），不会一个都不剩；⌫ 撤掉声调，字都回来。
- **JVM**：Rust `a_tone_keeps_what_a_look_up_by_strokes_found_that_is_read_in_it`；设备上不跑。

### PY-429 [P1] 鸿蒙：编码行还小时第一下就点中音节，底色正在它下面
- **前提**：B0-九键，再换 B0（全键盘）。空框。
- **操作**：打 6442662（全键盘打 nihaoma），编码行还没放大时点里面的 `ni`；看底色和候选；选第二个候选，看编码行；空格上屏，清空。重打，第一下点 `hao`，再重打，第一下点 `ma`，都照样看。
- **预期**：每次第一下就标出点的那个音节，编码行放大，候选都是它的单字；底色正好盖住这个音节的字母，左右不偏到别的音节上。选字后编码行缩回原来大小，这个位置是选的字，底色没有了，不留在别处；上屏的整句里这个位置是选的字。
- **鸿蒙**：盖住 PY-420 点编码行和选字的部分；左边一列换读法、点末尾回整句、长编码、横屏、编码行嵌在键盘里、14 键和 18 键、悬浮键盘没盖住。点在哪个字母、底色在哪：`CodeRow.test.ets`。
