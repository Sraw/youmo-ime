# 10 码表：五笔、二笔、仓颉、自然码、五笔拼音；笔画

区域代号 `TBL`。前提里的 **B0-五笔**（其他码表同理）：B0，然后在设置的 **输入法** 里添加"五笔"，回测试页点「普通文本」框，点地球键直到空格键上写着"五笔"。

### TBL-01 [P0] 五笔一级简码
- **前提**：B0-五笔。
- **操作**：点 q，点空格；再点 w，点空格。
- **预期**：框里是「我人」。
- **JVM**：`OtherInputMethodsUatTest.wubiFirstLevelShortCodes`（:lib:ime-eval:uatTest，真数据）；设备上留作冒烟（看胶水）。

### TBL-02 [P0] [共用] 五笔打满四码只有一个字时直接上屏
- **前提**：B0-五笔。
- **操作**：点 f t j b（「都」的全码，码表里只有这一个字）。
- **预期**：第四码后「都」直接上屏，不用按空格。
- **JVM**：`OtherInputMethodsUatTest.wubiFourCodesWithOneCharacterCommitIt`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### TBL-03 [P1] [共用] 满码后再打一个键，自动上屏第一个
- **前提**：B0-五笔。
- **操作**：点 w q i y（满四码，候选是「你」「仰泳」），再点 w；再点 q 和空格。
- **预期**：点第五个键 w 时第一个候选「你」自动上屏，w 开始新的编码；最后框里是「你你」。
- **JVM**：`TablesUatTest.fullCodeThenAnotherKeyCommitsTheFirst`（:lib:ime-eval:uatTest，真数据）（wqiy 后再点 w：「你」上屏、编码是 w，最后「你你」）；设备上不跑。

### TBL-04 [P1] [共用] 关掉自动上屏
- **前提**：B0-设置，添加五笔，在五笔设置里关掉 **打满码只有一个字时直接上屏**。
- **操作**：回测试页切到五笔，点 f t j b。
- **预期**：「都」留在候选里，没有上屏；点空格才上屏。
- **JVM**：`TablesUatTest.autoCommitOff`（:lib:ime-eval:uatTest，真数据）（关掉自动上屏后 ftjb 的「都」留在候选，空格才上屏）；设备上不跑。

### TBL-91 [P1] [共用] 五码顶字：打满码不自动上屏，下一码的第一个键把它顶上屏
- **前提**：B0-设置，添加五笔，在五笔设置里关掉 **打满码只有一个字时直接上屏**，**再按接不上的键时顶第一个上屏** 保持开（默认开）。
- **操作**：回测试页切到五笔，点 f t j b；再点 w；再点空格。
- **预期**：打完 ftjb「都」留在候选里，没有上屏；点 w 时「都」上屏，w 开始新的编码；空格上屏 w 的第一个「人」，框里是「都人」。两项都关时点 w 什么也不上屏。
- **JVM**：`TablesUatTest.aLoneFullCodeWaitsForTheNextCodesFirstKey`（:lib:ime-eval:uatTest，真数据）；设备上不跑（设置页两项开关见 ST-33）。

### TBL-05 [P1] [共用] 空码被下一个键丢掉
- **前提**：B0-二笔（添加"二笔"并切到它）。二笔和五笔一样四码，码表里没有以 `ea` 开头的编码。（五笔里打不出空码：下一个键打不出东西时，前面编码的第一个候选先上屏，见 TBL-03。）
- **操作**：点 e a a a（码表里没有的编码），再点 q。
- **预期**：打 eaaa 时编码行是 `eaaa`，没有候选，不上屏；点 q 后 eaaa 被丢掉，只剩 q 的候选（「起」在第一个），框里没有字母。
- **JVM**：`TablesUatTest.anEmptyCodeIsDroppedByTheNextKey`（:lib:ime-eval:uatTest，真数据）（二笔 eaaa 没有候选、不上屏，点 q 后只剩 q，「起」第一）；设备上不跑。

### TBL-06 [P1] 编码提示
- **前提**：B0-五笔（五笔默认开提示）。
- **操作**：点 w。
- **预期**：候选旁边显示每个字还要按的键（例如「代」旁边是 a：代的简码是 wa；「你」不在 w 的第一页）。
- **JVM**：`TablesUatTest.codeHintsByDefault`（:lib:ime-eval:uatTest，真数据）（w 的候选旁有编码提示，「代」旁是 a）；设备上不跑。
- **iOS**：BarUatHarnessTests.testTheWholeListHasTheCodeHints（展开的候选里也有）。

### TBL-07 [P1] 关掉编码提示
- **前提**：B0-设置，添加五笔，五笔设置里关掉 **显示编码提示**。
- **操作**：回测试页切到五笔，点 w。
- **预期**：候选旁没有编码。
- **JVM**：`TablesUatTest.codeHintsOff`（:lib:ime-eval:uatTest，真数据）（关掉提示后候选旁没有编码）；设备上不跑。

### TBL-08 [P1] 五笔 z 键拼音反查
- **前提**：B0-五笔。
- **操作**：点 z，再点 n i。清空，点 z w o d e，选「我」（编码行「我de」），把光标移到「我」后面点 ⌫，再把光标移回最后，点一下 ⌫。
- **预期**：候选是读 ni 的字（「你」「泥」…），旁边显示各自的五笔编码（「你」是 wqiy）。第一下 ⌫ 只撤销「我」这次选择，编码行又是 wo de；移回最后的那一下只删掉 e，剩 wo d。
- **JVM**：Rust `a_backspace_that_takes_a_lookups_pick_back_leaves_every_key_for_the_ones_after`（撤销选择的 ⌫ 不多删字母，回车上屏的字母也一个不少）、`TablesUatTest.wubiZLooksUpByPinyin`（:lib:ime-eval:uatTest，真数据）（zni 第一页有「你」，旁边是 wqiy）；设备上不跑。

### TBL-09 [P1] [共用] 五笔 z 是万能键
- **前提**：B0-五笔。
- **操作**：点 w z i y。
- **预期**：候选里有「你」（z 代替了 q；「你」的全码是 wqiy）。
- **JVM**：`TablesUatTest.wubiZIsAWildcard`（:lib:ime-eval:uatTest，真数据）（wziy 的候选里有「你」）；设备上不跑。

### TBL-10 [P0] [共用] 词组
- **前提**：B0-五笔。
- **操作**：点 k h l g，看候选。
- **预期**：候选里有「中国」，排在第一位。
- **JVM**：`OtherInputMethodsUatTest.wubiAWord`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### TBL-11 [P0] 逐字打出的词不点也学，没有提示条
<!-- learning: U-28 C46 -->
- **前提**：B0-五笔。空框。
- **操作**：
  1. 点 s b 空格、j e 空格（李、明），手离开键等 2 秒，看键盘上方（截图）；点 `，`，清空，点 s b j 看候选。
  2. 清空，逐字打「今天徐静」（w y n b、g d 空格、t w t 空格、g e q 空格），点 `，`，清空，点 t w g e 看候选。
  3. 清空，逐字打「赣江公」（每个字打全码，没自动上屏的点它），点 `，`，清空，点 u i w，展开候选翻到最后；长按「赣江公」点 **删除**，确认；再照样逐字打一遍、点 `，`，清空，再点 u i w。
  4. 切到拼音打 liming，长按「李明」看菜单。
- **预期**：
  1. 停下后键盘上方没有提示条（不问记不记住），候选栏照旧是联想；设置里码表页没有「逐字打出后给出组词」。断开后五笔 s b j 的候选里有「李明」（词库里有、码表里没有的词，一次就学）。
  2. 「徐静」是词库按单字切开的，也是一次就学：t w g e 的候选里有它。
  3. 「赣江公」词库切成「赣江」和「公」，单独打一次就整个学：u i w 的候选里有它（排在码表自己的词后面；接着点 c 直接上屏，码表里这个码没有别的）；删掉后再打一遍，候选里没有它。
  4. 拼音里「李明」也是你的词（菜单里有 **删除**）。
- 删掉以后不再记回来见 TBL-101；无痕、密码框、终端里打的不记见 TBL-100。
- **JVM**：`TablesUatTest.aCharacterAtATimeIsLearnedWithoutATap`（:lib:ime-eval:uatTest，真数据，「李明」）、Rust `a_run_gives_the_models_words_and_its_stretches_of_single_characters`、`a_short_run_with_no_words_against_it_is_alone`、`a_run_typed_alone_is_learned_whole_at_once`、`a_learned_word_the_user_deleted_is_not_learned_back_however_it_is_typed_after_but_added_by_hand_is_theirs`；设备上跑（看没有提示条、看候选）。
- **iOS**：FlowsUatHarnessTests.testWordsTypedApartAreLearned。
- **鸿蒙**：`harmony/tools/harness.sh` 的 `MethodsHarness.aTableWordTypedApartIsLearnedWithoutAWord`（五笔逐字打「王红」，没有提示条，再打码就在候选里）。「徐静」「赣江公」和拼音里的那几步没有测试。

### TBL-12 [P1] 你的词进码表的唯一码，这个码不再自动上屏
<!-- learning: D8 -->
<!-- learning: U-28 -->
- **前提**：B0-设置，**词库与短语 → 用户词库** 里手动加「鲸园」，拼音 `jing yuan`；回测试页切到五笔。
- **操作**：点 q g l f，看候选；点空格。然后打开用户词库，看「鲸园」那一行。
- **预期**：打满四码不上屏，候选「昏天黑地」「鲸园」；空格上屏「昏天黑地」。用户词库里「鲸园」那一行不写"打不出"（五笔打得出）。拼音里打 jingyuan 照样有它。少数词更短的几码就自己上屏了，码表打不出，那一行写着「二笔：打不出，前面几码就上屏了 工」（二笔的「八国联军」，JVM）。
- **JVM**：`TablesUatTest.aPinyinWordJoinsATablesOnlyCode`（qglf 不上屏、候选昏天黑地 鲸园、空格上屏昏天黑地、拼音里有）+ `TablesSettingsUatTest.aWordATableCannotTypeSaysWhichWordCommitsFirst`（真引擎下二笔的八国联军写着打不出，鲸园不写）。

### TBL-12b [P1] [共用] 导入用户词库的词，码表里排在码表自己的第一个后面，成你的词以前不进唯一码
<!-- learning: U-101 D8 -->
- **前提**：B0-设置，按 WD-09 的做法把 `dict-words.txt` 并入"用户词库"（五个词都成了导入的词）；添加五笔，回测试页切到五笔。
- **操作**：点 j b y s，看候选，不选（导入的词在后台编成码表的码，还没出现就删光再打，最多等约 10 秒）；删光；点 r k o q。
- **预期**：j b y s 是码表自己的第一个「电子计算机」在最前，接着是导入的「量子计算机」「量子文化村」，再是码表其余的「电子文档」「临阵磨枪」；r k o q 在码表里只有「打嘴炮」，打满四码它直接上屏，候选里没有导入的「氪喵糖铺」。在拼音里打 kemiaotangpu 选「氪喵糖铺」两次（成了你的词）以后，r k o q 不再上屏，候选「打嘴炮」「氪喵糖铺」；在五笔里打 j b y s 选「量子计算机」两次，它也成了你的词（JVM）。
- **JVM**：`TablesUatTest.importedWordsAfterTheTablesFirstNotOnItsOnlyCode`（:lib:ime-eval:uatTest，真数据）（dict-words.txt 导入用户词库后 jbys 码表的第一个在前、导入的其次、码表其余的在后；rkoq 直接上屏「打嘴炮」；拼音里选两次后 rkoq 有它，五笔里选两次的也成你的词）；设备上不跑。

### TBL-12c [P1] 基础词库里有上百万词时用码表打字
<!-- learning: U-28 -->
- **前提**：B0-设置，按 WD-14d 把雾凇拼音的 `frost_dict_for_fcitx5.txt` 并入"基础词库"，并按它量过导入前的 Java 堆；添加五笔，回测试页切到五笔，等约半分钟（导入的词在后台编成码表的码）。
- **操作**：点 j b y s，看候选，删光；再打 g g、w q（不打满四码，看候选）；等 Java 堆不再往下掉（导入的词编完码；编码时会多出约 100 MB），再按 [README](README.md#量-java-堆) 的做法量 Java 堆 5 次。
- **预期**：不崩、不卡；j b y s 是码表自己的「临阵磨枪」「电子文档」「电子计算机」在前（三个之间的先后不论），只有雾凇里有的词都在它们后面；Java 堆和导入前差不多（后 4 次读数的中位数多不到 64 MB）。
- **注**：发版时用发布包脚本跑（`UAT_BUILD=release`），平时不跑（用户 2026-10-30 定：要雾凇拼音，一条三四分钟）。

### TBL-14 [P1] 新装就按选用排：连着选两次排第一
<!-- learning: U-28 D7 -->
- **前提**：B0-五笔。
- **操作**：点 f g h y，记下候选顺序（码表顺序是「雨」「寸」「圷」）；点「寸」上屏，点 **。**；再点 f g h y，点「寸」，点 **。**；再点 f g h y。
- **预期**：顺序成了「寸」「雨」「圷」（和拼音一样）；五笔的设置页没有「调频」「恢复码表顺序」。
- **JVM**：`TablesUatTest.aNewInstallOrdersByPicks`（:lib:ime-eval:uatTest，真数据）（新装连着两次选「寸」后 fghy 是 寸 雨 圷）；设备上不跑。

### TBL-15 [P1] [共用] 码表里选一次、连着选两次的先后；不改拼音；忘掉学到的回到码表顺序
<!-- learning: U-28 D28 -->
- **前提**：B0-五笔。切到拼音，点 c u n，记下候选顺序，删光；切到五笔。
- **操作**：点 f g h y，点「寸」上屏，点 **。**；再点 f g h y，看候选，点「寸」，点 **。**；再点 f g h y，看候选，删光。切到拼音，点 c u n，删光。切到五笔，点 f g h y，长按「寸」点 **忘掉学到的**，确认；再点 f g h y。
- **预期**：第二次第一个仍是「雨」；第三次「寸」排第一。拼音 cun 第一个是「村」，和开始时一样（「寸」不因码表里选过而提前）。忘掉后顺序回到「雨」「寸」「圷」。
- **JVM**：`TablesUatTest.picksReorderATableNotPinyinTillForgotten`（:lib:ime-eval:uatTest，真数据）（选一次「雨」仍第一、两次「寸」第一；拼音 cun 不变；忘掉后回到 雨 寸 圷）；设备上不跑。

### TBL-16 [P1] [共用] 码表上屏后联想
- **前提**：B0-五笔。
- **操作**：点 k h l g，点空格上屏「中国」（khlg 不是唯一的全码，第四码不自动上屏），看候选栏。
- **预期**：栏上出现联想词（例如「人民」「的」）；点一个两个字的联想词（例如「人民」）上屏。
- **JVM**：`TablesUatTest.aTablesCommitPredicts`（:lib:ime-eval:uatTest，真数据）（khlg 空格上屏「中国」后有联想，点两个字的联想词接在后面）；设备上不跑。

### TBL-52 [P1] [共用] 拼音反查出的字能屏蔽
<!-- learning: U-82 -->
- **前提**：B0-五笔。
- **操作**：点 z，再点 n i，长按「你」看菜单，选 **屏蔽**，确认；清空，再点 z n i；然后在 **词库与短语 → 用户词库 → 屏蔽的词** 里恢复「你」，再点 z n i。
- **预期**：菜单里有 **屏蔽**，没有 **固定首位**；屏蔽后反查 ni 没有「你」（全拼里也没有）；恢复后又有。
- **JVM**：Rust `a_word_looked_up_is_blocked_by_the_pinyin_that_found_it`（屏蔽交给拼音）、`cargo test` 的金样 `lib/engine-rs/parity/engine`（菜单给哪几项、屏蔽的范围）；设备上跑过（2026-11-08，emulator-5574）。

### TBL-18 [P1] 二笔的 [ 拼音反查
- **前提**：B0-二笔（添加"二笔"并切到它）。
- **操作**：用长按某个字母键弹出的字符打出 `[`（哪个键有它见 **按键 → 按键字符和快捷键**；没有就先给 p 键加上 `[`），再点 n i。
- **预期**：候选是读 ni 的字，旁边显示二笔编码。
- **JVM**：`TablesUatTest.erbiBracketLooksUpByPinyin`（:lib:ime-eval:uatTest，真数据）（二笔 [ni 第一页有「你」并带编码；长按哪个键打出 [ 是键盘的事，KB 的长按用例管）；设备上不跑。

### TBL-19 [P0] [共用] 仓颉打字
- **前提**：B0-仓颉。
- **操作**：点 o n f（「你」：人弓火），点空格。
- **预期**：框里是「你」。
- **JVM**：`OtherInputMethodsUatTest.cangjie`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### TBL-45 [P1] [共用] 仓颉、二笔的 * 是万能键
- **前提**：B0-仓颉；再添加 **二笔**、**五笔**。
- **操作**：仓颉里点 a b，点 L 右边的 * 键（也可以长按 S），看候选，点空格；清空，打 o * f（「你」是 onf），看候选；清空，只打 *，看候选，点空格。切到二笔，打 d a * q，看候选。切到五笔，打 *。
- **预期**：仓颉 ab* 编码栏是"日月*"（字根键盘，见 TBL-46），候选只有「冒」（abu），空格上屏「冒」；o*f 的候选里有「你」；单打 * 列出所有一码字，按码表顺序「日」「月」「金」「木」「水」「火」「土」开头，空格上屏「日」。二笔 da*q 的候选里有「点赞」（dazq）。五笔的 * 不是万能键（五笔用 z，见 TBL-09），直接上屏「*」。* 是编码，不被当成标点「×」。实体键盘按 Shift+8 也一样。
- **JVM**：`TablesUatTest.cangjieAndErbiStarIsAWildcard`（:lib:ime-eval:uatTest，真数据，整个宿主连标点模块）（ab* 只有「冒」并上屏；*nf、o*f 有「你」；* 单打以 日 月 金 木 水 火 土 开头、空格上屏「日」；实体键盘 Shift 加 * 同样；二笔 da*q 有「点赞」；五笔 * 上屏「*」）；设备上不跑。

### TBL-21 [P1] [共用] 码表式自然码
- **前提**：B0-自然码（添加"自然码"码表，不是双拼）。
- **操作**：点 n i h k（你 ni、好 hk 的双拼码组成的词码）。
- **预期**：候选里有「你好」；没有整句，长串打不出整句。
- **JVM**：`TablesUatTest.ziranmaTable`（:lib:ime-eval:uatTest，真数据）（nihk 有「你好」，长串没有整句）；设备上不跑。

### TBL-22 [P0] 五笔拼音混打
- **前提**：B0-五笔拼音（添加"五笔拼音"并切到它）。
- **操作**：点 w q i y，看候选；点 ⌫ 清掉；再点 h a o，看候选。看 Shift 的位置。
- **预期**：wqiy 不自动上屏，候选第一个是「你」（五笔）；hao 的候选里既有「好」「号」（拼音），也有「虚」（五笔的 hao），不用切换。没有拼音反查：Shift 的位置是 ⇧，不是「拼」。
- **JVM**：`OtherInputMethodsUatTest.wubiAndPinyinMixed`（:lib:ime-eval:uatTest，真数据）+ `TablesUatTest.theLookUpKeyLooksUpByPinyinTillPressedAgain`（五笔拼音按反查键不反查）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testWubiAndPinyinMixed。

### TBL-24 [P1] 点编码那一行，改中间打错的一码
- **前提**：B0-五笔。
- **操作**：点 w v i（想打「你」的 w q i y，第二码按成了 v）；点编码行里 v 和 i 之间；点 ⌫；点 q；点编码行最右边；点 y；点空格。
- **预期**：打 w v i 后编码停在那里（有候选，不会自动上屏）；点完后 v 后面出现竖线光标；退格删掉 v、补上 q 后编码是 `wq|i`，光标在 q 后面，期间没有自动上屏；点最右边后光标回到末尾，补上 y 后编码是 `wqiy`，候选第一个是「你」；空格后框里是「你」。
- **JVM**：`HostCasesUatTest.aCodeMistypedInTheMiddleIsFixedWhereTheRowIsTapped`（点 v 和 i 之间、退格、补 q 得 wq|i 不自动上屏，点最右边补 y 得 wqiy、第一个「你」）；设备上不跑。

### TBL-27 [P1] [共用] 五笔表情候选：点赞、选表情上屏
- **前提**：B0-五笔。
- **操作**：点 k w k w 看候选，点 ⌫ 删光；点 f t h a 看候选，点 ⌫ 删光；点 h k t f 看候选，点「👍」。
- **预期**：kwkw 第一个是「哈哈」，第三个起有 😃；ftha 第一个是「考虑」、第二个是「老虎」，第三个起有 🐅（表情看前五个候选里的词，不只看第一个）；hktf 第一个是「点赞」，第三个起有「👍」；点后框里是「👍」。
- **JVM**：`TablesUatTest.wubiEmoji`（:lib:ime-eval:uatTest，真数据）（kwkw 第一个「哈哈」第三个起有 😃，ftha 第一个「考虑」第三个起有 🐅，hktf 第一个「点赞」，点 👍 上屏）；设备上不跑。

### TBL-28 [P1] [共用] 每个码表都有表情候选，切换、重启后照样有
- **前提**：B0（全拼）。
- **操作**：先在全拼里点 h a h a（有 😃）删光；在设置的 **输入法** 页一次添加五笔、五笔拼音、二笔、自然码（每加一个回到这一页，接着点 **添加**，不回设置首页），回测试页用地球键切到每一个：五笔 k w k w、五笔拼音 j q p v，看候选，删光；二笔 d a z q，看联想，点「👍」，删光；再点 d a z q，点联想里表情后面的词（如「的」），看接着的联想，删光；自然码 h a h a，看联想，点「😃」，删光。最后强行停止应用，重新打开测试页切到二笔，再点 d a z q 和「👍」。
- **预期**：五笔「哈哈」、五笔拼音「晚安」后第三个候选起有 😃 / 😴。二笔 dazq（点赞唯一的编码）照旧直接上屏「点赞」，联想栏第一个是「👍」，点它后框里只剩「👍」（替换了点赞）；自然码 haha 同样上屏「哈哈」，联想最前是 😃 😄，点后框里是「😃」。二笔 dazq 后点联想里表情后面的词（如「的」），框里是「点赞的」，接着的联想里没有 👍。重启后二笔照样。仓颉的码表只有单字，没有表情候选。
- **JVM**：`TablesUatTest.everyTableHasEmojiAfterASwitchAndARestart`（:lib:ime-eval:uatTest，真数据）（五笔、五笔拼音第三个是表情；二笔、自然码直接上屏后联想第一个是表情，点它替换；联想里表情后面的词接着打不再有 👍；重启后照样；仓颉没有表情）；设备上不跑。

### TBL-36 [P1] 码表里屏蔽只管这串码；列出、恢复
<!-- learning: U-28 U-80 -->
- **前提**：B0-五笔。
- **操作**：点 f g h y，长按「寸」，选 **屏蔽**，读菜单里的范围，点 **确定屏蔽**；再点 f g h y；切到拼音，点 c u n。打开 **用户词库 → 屏蔽的词**，看页顶；点 **码表里按码屏蔽的：1 个 ›**；点「寸」，选 **恢复显示**；回测试页切到五笔，点 f g h y。
- **预期**：范围写着"打这串码不再出现「寸」；别的编码、别的输入法照旧。"；之后 fghy 下没有「寸」；拼音 cun 里「寸」照常在。屏蔽的词页顶有"码表里按码屏蔽的：1 个 ›"；下一页里「寸」写着在 fghy 下不显示；恢复后列表空了，fghy 下「寸」回到第二（码表顺序「雨」「寸」「圷」）。
- **JVM**：`TablesUatTest.aBlockInATableIsForThatCodeListedAndRestored`（:lib:ime-eval:uatTest，真数据）（屏蔽范围是这串码（UNDER_CODE）；fghy 没有「寸」、cun 照常；按码屏蔽的列出 1 个、恢复后为空、fghy 回到 雨 寸 圷。屏蔽的词页的样子不在内）；设备上不跑。
- **iOS**：XCUITest testTableBlockGivenBack（五笔里屏蔽一个字，在 App 的 **码表里按码屏蔽的** 里恢复，再打出来还是第一个）。

### TBL-43 [P1] 从 0.4.0 的备份恢复：开着调频时学到的第一个跟着回来
<!-- learning: U-28 F3098 F3123 -->
- **前提**：装着 v0.4.0，在里面添加 **五笔**，打开它的 **调频**，在 fghy 下选两次「寸」；在 **设置** 里把全部数据备份成 .zip 存到"下载"。（0.3.0 的备份这一版不收，见 PR-35。）
- **操作**：重置设备，安装要测的这一版，从这个 .zip 恢复；回测试页切到五笔，点 f g h y；先打「白」再点 f g h y。
- **预期**：恢复结果里没有「没恢复的设置」；fghy 第一个是「寸」，前面打了什么都一样；五笔的设置页没有「调频」。这一条在发版时用 v0.4.0 的安装包跑。

### TBL-46 [P1] 仓颉字根键盘：键上和编码栏都是字根
- **前提**：B0-仓颉。
- **操作**：看键盘（截图）；点 o n f，看编码栏和候选；点 ⌫ 删光。打开仓颉设置，关掉 **字根键盘**，回测试页再点 o n f。
- **预期**：默认字母键上大字是字根（A 日、B 月、C 金……X 難、Z 重），字母小字在角上；L 右边有 * 键（仓颉的万能键）；没有 Shift，那里是「拼」键（TBL-47）。onf 编码栏是"人弓火"，候选里有「你」。关掉后键上回到字母，编码栏是"onf"。
- **JVM**：`TablesUatTest.cangjiesCodeIsShownInItsRoots`（:lib:ime-eval:uatTest，真数据，整个宿主）（onf 编码栏"人弓火"、有「你」，⌫ 后"人弓"；关掉后"onf"）+ `TablesKeysUatTest.cangjieKeysShowItsRoots`（键上字根、角上字母、* 键，Roborazzi 金图）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testCangjiesRoots。

### TBL-47 [P0] 二笔、仓颉、自然码的「拼」键：拼音反查一直开着，再按关掉
- **前提**：B0-二笔；再添加 **仓颉**、**自然码**、**五笔**。
- **操作**：二笔里点「拼」键（在 Shift 的位置），看键（截图）；点 h a o，看编码栏和候选，点「好」；点 n i，选「你」；再点「拼」，点 w c h。清空，点 h a o 再点「拼」。清空，自然码里点「拼」，点 n i h a o，选「你」（只选了前半），再点「拼」。清空，点「拼」，点 x i ' a n，再点「拼」。切到仓颉，点「拼」再点 h a o。切到五笔，看 Shift 的位置，点 z h a o。
- **预期**：「拼」打开后键变深色；h a o 编码栏前面有「拼」，候选里有「好」，旁边是它的二笔编码；选完「拼」还开着，n i 照样反查，框里是「好你」。再点「拼」键恢复浅色，wch 第一个是「汪」，编码栏前面没有「拼」。先打 hao 再点「拼」：这几码转成拼音反查。nihao 选了「你」再关「拼」：「你」上屏，编码栏是编码 hao（不加「拼」），不自动上屏，nihao 不学成全拼。xi'an 再关「拼」：什么也不上屏，编码栏是 xian，`'` 去掉。仓颉同样能反查出「好」。五笔没有「拼」键，那里是 ⇧（TBL-47a）；z 引导的反查照旧一次一个词，编码栏前面也有「拼」。切走再切回来，「拼」的开关保持。
- **JVM**：`TablesUatTest.theLookUpKeyLooksUpByPinyinTillPressedAgain`（:lib:ime-eval:uatTest，真数据，整个宿主）（二笔开着时 hao 有「好」、编码栏以「拼」开头、选后还开着、关后 wch 第一个「汪」；先打码再开转成反查；自然码 nihao 选「你」后关，「你」上屏、编码栏 hao；xi'an 关后不上屏、编码栏 xian；五笔 z 反查一次一个词；仓颉反查出「好」；五笔、五笔拼音按反查键不反查）+ `TablesKeysUatTest.theLookUpKeyIsInShiftsPlaceAndDarkWhileOn`（二笔「拼」代替 Shift，点它发出反查键，开着时是深色，Roborazzi 金图） + /+ Rust `expand.rs`、`snapshots.rs`（`table-lookup` 标记）；设备上不跑。

### TBL-47a [P1] 五笔、五笔拼音的 ⇧
- **前提**：B0-五笔。空框。
- **操作**：看 Shift 的位置；点 ⇧，看键（截图），点 a。点 i g，看 ⇧ 还在不在，点 ⇧，点 a。
- **预期**：那里是 ⇧ 不是「拼」。⇧ 亮着时字母键显示大写字母；点 a 框里进「A」，⇧ 自己熄掉。打着 ig 时 ⇧ 仍在；点 ⇧ 再点 a，先上屏「汪」，再进「A」，框里是「A汪A」。
- **JVM**：`TablesKeysUatTest.wubiHasShiftWhereTheLookUpKeyWas`（五笔有 ⇧ 没有「拼」，打编码时也在，亮着时键上是大写字母，Roborazzi 金图）+ Rust `an_older_packs_look_up_key_shows_where_the_apps_does`、`the_file_of_060_becomes_the_apps_own_two_places_changed`（以前的主题包也是 ⇧，二笔、仓颉是「拼」）、`TextBoardSceneTest`；设备上跑。
- **iOS**：BoardsUatHarnessTests.testWubisShift。

### TBL-48 [P1] 码表打字时回车键写「确定」
- **前提**：B0-五笔。
- **操作**：看回车键；点 g g g，看回车键（截图）；折叠或展开手机，再看回车键；点回车。切到拼音，点 n i，看回车键。
- **预期**：没打字时是 ↵；打了 ggg 回车键写「确定」，折叠后还是「确定」，点它框里是"ggg"（照旧按原码上屏）。拼音里打字时还是 ↵。
- **JVM**：`TablesKeysUatTest.returnSaysConfirmWhileATableHasACode`（五笔打字时「确定」、点它发回车，拼音不变，Roborazzi 金图）、`confirmStaysThroughAFoldWithTheCode`（折叠后还是「确定」）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testATablesEnterSaysSo。

### TBL-49 [P2] 五笔按键显示键名或全部字根，长按看大图
- **前提**：B0-五笔；再添加 **仓颉**。
- **操作**：打开五笔设置，**按键显示** 选 **键名（王土大木工…）**，回测试页看键盘（截图），切到仓颉看键盘，再切回五笔；再选 **全部字根**，看键盘（截图），长按 G（王）。
- **预期**：默认键上是字母。选键名后 G 王、F 土、D 大、S 木、A 工……X 纟，字母在角上，Z 照旧是 Z。选全部字根后每个键是 86 版的全部字根（如 G「王龶戋五一」），长按弹出这些字根的大字，松手消失，不打出东西。五笔键名时切到仓颉，键上是仓颉的字根（日月金…），不是五笔的键名。
- **JVM**：`TablesKeysUatTest.wubiKeysShowNamesOrAllRoots`（键名、全部字根、长按弹出字根，Roborazzi 金图）+ `TablesKeysUatTest.anotherTablesRootsRelabelTheKeys`（五笔键名后仓颉先告知再切换，键上是仓颉字根）；设备上不跑。

### TBL-50 [P1] 二笔码表里的 ; 键在键盘上
- **前提**：B0-二笔。
- **操作**：看 L 右边（截图）；点 h l，点那个 `;` 键；再按住它一会儿，手指轻轻动一下，松手。
- **预期**：L 右边有 `;` 键（二笔的编码里有 ;，原来只能按实体键盘）；点 `;` 后「号」直接上屏（hl; 是「号」唯一的编码）；按住的那次没有字可弹，松手也打出 `;`。五笔、拼音的键盘没有这个键。
- **JVM**：`TablesKeysUatTest.erbisSemicolonHasAKey`（; 键出现、点它发出 ;；五笔没有，Roborazzi 金图）、`aKeyOfNoListHeldTypesItself` + `TablesUatTest.erbisSemicolonTypesItsCode`（:lib:ime-eval:uatTest，真数据，hl; 上屏「号」）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testErbisSemicolon。

### TBL-51 [P2] 紧凑高度时五笔「全部字根」显示成键名
- **前提**：B0-五笔，**按键显示** 选 **全部字根**。
- **操作**：**键盘 → 键盘高度** 选 **紧凑**，回测试页看键盘（截图），长按 G（王），A 上滑；再选 **标准**，看键盘。
- **预期**：紧凑时键上是键名（G 王、F 土……），和选「键名」时一样：字母在右上角，快捷键标记也照键名的规则画；长按 G 弹出的是平常的字符，不是字根大图；A 上滑照样全选。改回标准后又是全部字根，设置里一直是「全部字根」。设置里「全部字根」这一项写着紧凑时显示键名。
- **JVM**：`TablesKeysUatTest.wubisAllRootsAreItsNamesAtCompact`（紧凑时和键名一样、长按不是字根、回到标准是全部字根，Roborazzi 金图）+ ime-core `TableKeyboardTest.atCompactAllTheRootsAreShownAsTheirNames`；设备上不跑。
- **鸿蒙**：harness `BoardsHarness/wubisAllRootsAreItsNamesAtCompact`；高度从设置里改手工照做。
- **iOS**：harness 测试 testWubisAllRootsAreItsNamesAtCompact（KeysUatHarnessTests）。

### TBL-53 [P1] 五笔、仓颉候选长按：读音按词典最常见读法，仓颉繁体字按简体读，候选旁的编码提示不变
- **前提**：B0，五笔。
- **操作**：打 tadd，长按「长大」，点读音行；切到仓颉，打一个繁体字，长按。
- **预期**：读音行「长大　zhǎng dà」，词卡照常；仓颉的繁体字按简体字的读音；候选旁的编码提示和长按前一样。
- **JVM**：`WordCardUatTest.theExamplesReadAsTheDesignHasThem`（五笔 长大，真数据）；设备上不跑。

### TBL-54 [P1] [共用] 仓颉按偏成空码时按旁边的键读
- **前提**：B0-仓颉，**纠错** 里的 **错拼和按偏的键** 开（默认）。
- **操作**：打 h d（禾），再按 `e`，手指落在 `e` 靠 `r` 的右边上；按空格。再打 y y m，同样按偏 `e`；再按 `x`。
- **预期**：`hde` 是空码，按偏读成 `hdr`：编码栏是 竹木口，第一个候选「和」，空格上屏「和」。`yyme` 也是空码，读成 `yymr`：只有一个候选「这」，按原样它会自己上屏，这时先不上屏；按 `x`（接不上 `yymr`）时「这」上屏，`x`（難）开始新的编码。点在 `e` 的中间时照旧是空码，空格丢掉。
- **JVM**：`TableSlipUatTest.cangjiesEmptyCodeIsReadAsTheKeyTheTapLeansTo`、`cangjiesLoneCodeReadFromASlipWaitsForTheNextKey`（:lib:ime-eval:uatTest，真数据）；设备上不跑（点在键边上的落点要模拟）。

### TBL-55 [P1] [共用] 顶字的键只在键边上才读成邻键；读过的码先不上屏
- **前提**：B0-五笔，**纠错** 里的 **错拼和按偏的键** 开（默认）。
- **操作**：打 e t n（「乃」的整码），再按 `j`，手指落在 `j` 靠 `h` 那边、离边至少五分之一键宽（比边更靠近键的正中）；再来一次，手指落在 `j` 最靠 `h` 的边上，然后按空格；第三次同第二次，然后按 `w`。
- **预期**：`etnj` 没有编码。离边五分之一键宽以上时照旧顶字：「乃」上屏，`j` 开始新的编码。落在边上时读成 `etnh`（首选「用」不是「乃」、也不比它少见）：什么也不上屏，第一个候选「用」，打满且只有这一个字也不马上上屏，空格上屏「用」；或者按下一个编码的 `w`，「用」上屏一次，`w` 开始新的编码。打到想要的字排第一（编码没打完）再按下一个字的键，也一样只在键边上才改读，而且邻键打出的首选是同一个字时不改读。按原样有字的编码、编码第一个键、打满后的键、万能键 `z` 都不改。
- **JVM**：`TableSlipUatTest.wubisToppingKeyIsReadOnlyAtTheEdge`（真数据）；设备上不跑（点在键边上的落点要模拟）。

### TBL-56 [P2] [共用] 关掉纠错时码表不纠按偏
- **前提**：B0-仓颉；**通用输入** 里关掉 **纠错** 里的 **错拼和按偏的键**。
- **操作**：打 h d，再按 `e`，落点同 TBL-54；按空格。
- **预期**：`hde` 照原样是空码，没有候选，空格丢掉，什么也不上屏。
- **JVM**：`TableSlipUatTest.slipsOffLeaveTheEmptyCodeToBeDropped`（真数据）；设备上不跑。

### TBL-88 [P1] 编码栏上按偏改读的键颜色淡一些
- **前提**：B0-仓颉，**纠错** 里的 **错拼和按偏的键** 开（默认）；编码行嵌在键盘里或浮在键盘上方（默认）。
- **操作**：同 TBL-54 打 h d，再按 `e`，手指落在 `e` 靠 `r` 的右边上，看编码栏；按 ⌫；再按 `r`（点在中间）；清空，切到五笔，同 TBL-55 打 e t n 再按 `j` 落在最靠 `h` 的边上，看编码栏。
- **预期**：`hdr` 显示 竹木口，「口」的颜色比 竹木 淡（主题里候选注释的颜色，和拼音编码行上纠过的音节一样）；⌫ 后再按对的 `r`，「口」不再变淡；五笔 `etnh` 的最后一个键变淡，前面三个不变。编码行放在输入框里时不变色。
- **JVM**：Rust `a_tap_into_an_empty_code_is_read_as_the_key_beside_it_and_marked_unless_slips_are_off`（改读的键有标记）；画法同 PY-183（App `PreeditCorrectedTest`）；设备上看一眼颜色。

### TBL-57 [P1] [共用] 唯一码上你的词按选用排
<!-- learning: U-28 D8 -->
- **前提**：B0-设置，用户词库里手动加「鲸园」，拼音 `jing yuan`；回测试页切到五笔。
- **操作**：点 q g l f 选「鲸园」，再点 q g l f 看候选；再选一次「鲸园」，再看；然后连着两次点 q g l f 选「昏天黑地」，每次后看。
- **预期**：选一次后「鲸园」排第二（「昏天黑地」第一）；连着选两次后「鲸园」排第一。之后选一次「昏天黑地」它还在第二，连着选两次回到第一（和拼音一样：选一次排到没用过的前面，连着两次排第一）。全程 q g l f 都不自动上屏。
- **JVM**：`TablesUatTest.theUsersWordOnAnOnlyCodeGoesUpAndDownByPicks`（真数据）。

### TBL-58 [P1] [共用] 唯一码上选成第一的你的词，接着打顶它上屏
<!-- learning: U-28 D8 -->
- **前提**：B0-设置，用户词库里手动加「鲸园」；回测试页切到五笔。
- **操作**：点 q g l f 选「鲸园」，重复两次；再点 q g l f 看候选，接着点 q。
- **预期**：两次以后「鲸园」排第一、「昏天黑地」第二；打 q 时「鲸园」被顶上屏，编码栏是 q。
- **JVM**：`TablesUatTest.theUsersWordOnAnOnlyCodeRisesByPicksAndTheNextKeyTopsIt`（真数据）。

### TBL-59 [P1] 前缀接不下去的词也学，学到后打满码直接上屏
<!-- learning: U-28 -->
- **前提**：B0-五笔。空框。
- **操作**：逐字打「李明」（s b 空格、j e 空格），点 `，`，再点 s b j e。
- **预期**：没有提示条；s b j e 打满四码直接上屏「李明」（码表里这个码只有它），框里「李明，李明」。
- **JVM**：`TablesUatTest.aWordWhosePrefixLeadsNowhereIsLearnedAndThenCommitsItself`（真数据）。

### TBL-60 [P2] [共用] 前几码时选过的更长编码的词一起排
<!-- learning: U-28 -->
- **前提**：B0-设置，用户词库里手动加「鲸园」；回测试页切到五笔。
- **操作**：点 q g l，在候选里找到「鲸园」（往后翻）选它；再点 q g l 选它一次；再点 q g l 看候选。
- **预期**：选两次以前「鲸园」在 qgl 自己的字词后面；选两次以后打 q g l，「鲸园」排第一。
- **JVM**：`TablesUatTest.aLongerWordPickedUnderAPrefixComesFirstThere`（真数据）；设备上不跑。

### TBL-62 [P1] [共用] 码表没有中英混输，五笔反查也没有
- **前提**：B0-设置，**通用输入** 里 **中英混输** 开着。
- **操作**：在五笔、仓颉、自然码、二笔、五笔拼音里各点 i p h o n e 和 h e l l o；五笔里再点 z i p h o n e（z 反查）。
- **预期**：候选和上屏的都没有「iPhone」「Hello」，码表照原来的编码出字。
- **JVM**：`ShuangpinLatinUatTest.tablesOfferNoLatinWords`（:lib:ime-eval:uatTest，真数据，五个码表）；设备上不跑。

## 笔画

前提里的 **B0-笔画**：B0，然后在设置的 **输入法** 里添加"笔画"，回测试页点「普通文本」框，点地球键直到空格键上写着"笔画"。键盘是九键框：一 丨 丿 / 丶 乛 * / 、 ， 。，右列 ⌫ 重输 0，？ 在左边的标点列里。

### TBL-63 [P0] 笔画打单字；空闲时 、 和 * 打出自己，打字时是分词和通配；0 结束输入再打 0
- **前提**：B0-笔画。空框。
- **操作**：看键盘；点 丨 乛 一 丨，看候选和键盘；点空格。再点 `、` 和 `*`。再点 一 丨，点 重输。点 0；再点 丨 乛 一 丨，点 0；再点 丨 乛 一 丨 分词 通配 丿 乛 丨，看候选，点 0。
- **预期**：空闲时第 3 行左边的键是「、」、第 2 行右边是「*」；点了 丨 以后这两个键变成「分词」「通配」。丨乛一丨 后第一个候选是「中」，空格上屏「中」；空闲时 、 和 * 打出「、」「*」，框里「中、*」。重输清掉打的笔画，候选消失，框里不变。空闲时 0 打出「0」；打着笔画时点 0，先上屏第一个候选再打「0」（框里「中、*0中0」），不当笔画、不选第 10 个候选；打词没出词时（后一段以通配开头，句子模型不拼词，第一个候选是单字「中」）每个字都上屏第一个候选再打「0」（「中」后面还有 *丿乛丨 的第一个候选（孕），不只「中0」；*一一一、*乛乛乛 会出 中建、螺丝 这些词）。
- **JVM**：`StrokeInputUatTest.aCharacterByItsStrokesAndTheTwoKeysIdleTypeThemselves`（:lib:ime-eval:uatTest，真数据）+ app `StrokeKeyboardTest`（键码、两种键面、截图；`zeroIsStrokesOwnCode` 空闲、打字时都把 0 当笔画自己的键码发给引擎）；设备上留作冒烟（看键盘）。

### TBL-64 [P1] [共用] 分词打词：每个字打头几笔
- **前提**：B0-笔画。空框。
- **操作**：点 丨 乛 一，点 分词，再点 丨 乛 一；点空格。换到拼音打 n i h a o 点空格，再换回笔画，点 丨 乛 一，分词，丨 乛 一。
- **预期**：编码栏是「丨乛一'丨乛一」这样分开的两段，第一个候选「中国」，空格上屏「中国」。换走再换回后打的第一个候选仍是「中国」（换走时放掉的分词表回来时重新造好）。
- **JVM**：`StrokeInputUatTest.aWordByTheFirstStrokesOfEachCharacter`（:lib:ime-eval:uatTest，真数据，换走再换回也查）；设备上照跑。

### TBL-65 [P1] [共用] 记不清的一笔点通配
- **前提**：B0-笔画。空框。
- **操作**：点 丨，点 通配，再点 一 丨；在候选里点「中」。
- **预期**：第一页有「中」，点了上屏「中」。
- **JVM**：`StrokeInputUatTest.aStrokeNotKnownIsAWildcard`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### TBL-66 [P1] 分词打出的词上屏两次就是你的词，和拼音一样，拼音里也能打
- **前提**：B0-笔画。空框。
- **操作**：打「日」的笔画（丨 乛 一 一），按分词，再打「王」的（一 一 丨 一），点候选「日王」；停一下，切到拼音打 r i w a n g，长按「日王」看菜单。清空，回笔画照样再打一遍、点「日王」，再到拼音打 r i w a n g，长按「日王」。
- **预期**：第一次打时候选里「日王」是第二个（词典的「呈现」第一）。框里「日王」；停下后键盘上方没有提示条（不问记不记住）；上屏一次还不是你的词（菜单里没有 **删除**），再打时「日王」是第一个；上屏两次以后，拼音里打 riwang 第一页有「日王」，长按它是你的词（有 **删除**）；五笔里 j j g g 也打得出。另打一次：逐字打「日」「王」（各自点候选）不成词，拼音里长按「日王」不是你的词。
- **JVM**：`StrokeInputUatTest.aWordTypedSplitTwiceIsTheUsersAndPinyinTypesIt`（:lib:ime-eval:uatTest，真数据）、Rust `a_short_word_the_dictionary_lacks_is_learned_as_pinyin_learns_it_put_in_twice`（整个选、一段段选、符号带上屏，中间重启，拼音笔画各一次，删字撤销）、`a_short_word_deleted_from_the_users_is_not_theirs_again_put_in_twice_as_in_pinyin`、`what_enter_puts_in_after_picks_is_no_word_as_in_pinyin`、`a_word_put_in_once_in_pinyin_then_in_strokes_is_the_users_as_pinyin_read_it`；设备上照跑。

### TBL-67 [P1] 笔画：选一次排到没用过的前面，连选两次排第一；没有「调频」开关
- **前提**：B0-笔画。空框。
- **操作**：点 丨 乛，记下候选的前三个；点第三个；换到空框（不用 ⌫ 删：刚选的字马上删掉，这次选择就收回、不算），再点 丨 乛 看候选，再点同一个字；再换到空框，再点 丨 乛 看候选。然后点 **输入法 → 笔画** 的齿轮。
- **预期**：选一次后这个字排第二（第一个不变），连着选两次后排第一；笔画的设置页只有「通用输入设置」一行，没有「调频」。
- **JVM**：`cargo test` 的金样 `lib/engine-rs/parity/stroke-session`（候选的顺序）、`SettingsUatTest`（设置页）、Rust `a_pick_under_a_wildcard_is_not_learned_under_it`；设备上照跑。

### TBL-68 [P1] 笔画中间九个键的长按、上滑、角标和九键同一位置的键一样；打字时上滑先上屏首选
- **前提**：B0-笔画。空框。
- **操作**：看键盘；长按 丨 看弹出，松开；上滑 丨。再点 丨 乛 一 丨，记下第二个候选，上滑 丨。最后长按右列的 0。按住 一 往右滑到 丨 的左部松手（不到一个键远）；按住右列的 0 往左滑到 。 上松手。
- **预期**：一 丨 丿 / 丶 乛 * / 、 ， 。 角上依次是 1–9，丨 ， 。 另一角是复制、粘贴、撤销的图标（九键 2、8、9 的下滑）；长按 丨 弹出 A B C 2 a b c 和九键 2 的符号；空闲时上滑 丨 打出「2」；打着笔画时上滑 丨 上屏第一个候选，再打出「2」（0.8.1 起不再选第二个候选）；打着笔画时长按 。 选 `'`、长按别的键选 `*`，也是先上屏首选再打出（分词、通配用点按的键）。长按里选的字母原样上屏（选 h 是 h，不是横）。0 没有角标，长按什么都不弹（和九键的 0 一样）。滑出不到一个键远的 一 照样打出 一（和九键 T9-85 一样，分词、通配也是）；0 滑出键就取消，什么也不打（和九键的 0 一样）。
- **JVM**：app `StrokeKeyboardTest.theThreeByThreeHoldsAndSwipesAsTheNineKeysOfItsPlaces`（角标 1–9、长按字母原样上屏、打字时上滑/长按数字是带「滑出」标记的小键盘数字）、`StrokeKeyboardTest.aHeldStarOrQuoteWhileTypingIsSentAsPicked`（打着笔画时长按选的 `*`、`'` 带同样的标记，首选先上屏）、ime-core `SwipeSlotsTest.theCommaAndTheFullStopTypeACharacter`（笔画 3×3 同九键 1–9、笔画 0 同九键 0）；设备上照跑。

### TBL-69 [P1] 笔画的键有自己的设置卡片，只在添加了笔画时出现
- **前提**：B0-笔画。
- **操作**：设置 → 按键 → 按键字符和快捷键，看顶上的卡片；点 **笔画**，点 丨。然后在 **输入法** 里把英文拖到第一个，再看 **笔画** 卡片。最后去掉笔画，再看卡片；在设置搜索里搜「笔画」。
- **预期**：添加了笔画时 **功能键** 前面有 **笔画** 卡片，画着 一 丨 丿 / 丶 乛 * / 、 ， 。 和右列的 0：卡片和标签页的小图都按键盘上的列排，、 ， 。 在 一 丨 丿 正下方，0 单占右边一列，这一行不比上两行宽出去（不是各行居中）；丨 的对话框列表是 A B C 2 a b c…（和九键 2 一样）。英文排第一时卡片上仍是 、 ， 。，不是半角。在这里改不影响九键，改九键也不影响这里。去掉笔画后卡片不见；搜索「笔画」能找到这张卡片，没添加时结果写「未添加」。
- **JVM**：ime-core `KeyShortcutPagesTest.strokesTabIsItsThreeByThreeAsTheKeyboardShowsIt` + app `PopupOverridesLayoutTabTest.strokeHasATabOfItsOwnKeysWhileItIsAdded`（只在添加时有卡片、， 。 画成中文标点、列表和九键同、改的是 `stroke/n`）、`PopupOverridesLayoutTabTest.withEnglishTheFirstTheChineseKeyboardsKeysAreDrawnWithTheHostsMarks`（英文第一，标点由真的 host 给）、`KeyCapsBoardTest.theCapsPunctuationIsTheKeyboardsOwn`（各键盘的标点键、九键的 1 和键角都和键盘画的一样，英文是半角）、`SettingsIndexTest.strokesKeysTabIsFoundAndSaidNotAddedWhileItIsNot`、`SettingsPagesTest.strokesTabIsRevealedOnceStrokeIsAdded`（添加后搜索能翻到这张卡片）；设备上照跑（卡片和对话框，再把英文排到第一看一次卡片）。

### TBL-70 [P1] 升级时九键 1～9 和 0 改过的设置复制给笔画一次
- **前提**：0.6.3 里改过九键几个键的长按或上下滑（比如关掉 2 的长按、给 0 设上滑），升级到 0.7.0。
- **操作**：打开笔画键盘长按对应的键；到 **按键字符和快捷键 → 笔画** 看这几个键。再改九键的 2，回来看笔画的 丨。恢复一个改过九键设置（还没有笔画设置）的旧备份。
- **预期**：笔画上对应位置的键和九键改过的一样；笔画上已经改过的键不被盖掉；之后改九键不再影响笔画（只复制一次，重启也不再复制）。恢复的旧备份（还没有笔画自己的设置）同样复制一次，新备份里笔画的设置照原样。
- **JVM**：app `KeyListsUpgradeTest.aBackupCopiesTheNineKeysToStrokesOnceOrKeepsStrokesOwn`（备份恢复后复制一次，新备份照原样；只有 3×3 标记的复制 0）；设备上不跑（要旧版本的数据）。

### TBL-71 [P1] [共用] 分词打词：词典里没有的说法由句子模型拼出，中间的字打一笔也行；词后面跟着第一个字
- **前提**：B0-笔画。空框。
- **操作**：点 乛 丶 丨 乛，点 分词，点 一，点 分词，再点 乛 丶 丨 乛，看第一页；往后翻到单字，点「能」，看编码栏和候选，点「不能」。重输后再点 丨 乛 一，分词，一，分词，丨 乛 一。
- **预期**：「能不能」排第三（在词典里的词「熊本熊」「观云台」后面）；这些词后面是单字「能」等，点了「能」留在编码栏里（「能一'乛丶丨乛」），框里还是空的，候选第一页有「不能」，点了框里是「能不能」。丨乛一'一'丨乛一 第一个候选是「是不是」。
- **JVM**：`StrokeInputUatTest.aWordTheDictionaryHasNotWholeIsComposedAndTheFirstCharacterFollowsTheWords`、`StrokeInputUatTest.aWordTheModelMostlySplitsStillLeadsItsStrokes`（:lib:ime-eval:uatTest，真数据）；设备上跑（打、看第一页、点单字接着打）。

### TBL-80 [P0] 五笔选 98 版：按 98 版编码出字，键名、字根换成 98 版
- **前提**：B0-五笔，导入的是文字包 v2 以上。五笔设置的 **版本** 选 **98 版**；**按键显示** 选 **键名**。
- **操作**：看字母键；点 t r n y，按空格；再点 t g j，看候选。回设置把 **版本** 换回 **86 版**，回来再点 t r n y。
- **预期**：键上是 98 版的键名（X 键「幺」，其余王土大木工…照旧）；trny 第一个是「我」，空格上屏「我」；tgj 的候选里有「年」。换回 86 版后 trny 第一个不是「我」（86 版「我」是 trnt），键名 X 是「纟」。
- **JVM**：`TablesWubi98UatTest.wubi98TypesItsOwnCodes`（:lib:ime-eval:uatTest，真数据）、Rust `wubi98_has_its_own_key_names_and_roots`（98 版键名、每键字根）。

### TBL-81 [P1] 文字包是 v1 时选不了 98 版，恢复来的 98 版先按 86 版打
- **前提**：装着文字包 v1（0.7.0 的）。
- **操作**：打开五笔设置的 **版本**，看列表，点 **98 版**。再从一份选着 98 版的备份恢复，回测试页用五笔点 t r n t；然后导入现在的文字包，再点 t r n y。
- **预期**：列表里写「98 版（需要文字包 v2）」，点了提示「98 版需要文字包 v2」，仍是 86 版。恢复后 **版本** 下面写着「98 版（需要文字包 v2）」，五笔先按 86 版打（trnt 出「我」）；导入 v2 后不用再改设置，trny 出「我」。
- **JVM**：app `InputMethodSettingsTest.wubisVersionIsOneChoiceAnd98NeedsTheTextPacksTables`（两页同一项、没有 98 码表时拒绝）、`EngineBridgeTest.wubi98ReachesTheEngineOnlyWithItsTables`（没有 98 码表时引擎打 86 版）+ ime-core `InputMethodCatalogTest.aTextPackHas98WithBothItsTablesOnly`（按文件列表判断）；设备上手工跑（要 v1、v2 两个文字包和一份备份）。

### TBL-82 [P1] 98 版的 z 拼音反查，提示的是 98 版编码
- **前提**：B0-五笔，文字包 v2 以上，**版本** 选 98 版。
- **操作**：点 z n i a n，看「年」旁的编码；选它。
- **预期**：「年」旁写 `tgj`（86 版时写 `rh` 开头的 86 码）；选了上屏「年」，按全拼学。
- **JVM**：`TablesWubi98UatTest.wubi98LooksUpByPinyinWithItsCodes`（:lib:ime-eval:uatTest，真数据）。

### TBL-83 [P1] [共用] 86 版、98 版学到的各记各的
- **前提**：B0-五笔，文字包 v2 以上。
- **操作**：98 版下在一个重码上选第二个两次；换 86 版，在一个重码上长按 **屏蔽**；再换回 98 版看这两个编码。
- **预期**：98 版里学到的顺序在 86 版里没有，86 版按码屏蔽的字在 98 版的同一编码下还在；换回去各自学到的都在。
- **JVM**：`EngineCasesUatTest.whatIsLearnedUnderACodeIsEachWubis`。

### TBL-84 [P1] [共用] 一个版本里学到的词两个版本都能打
- **前提**：B0-五笔，文字包 v2 以上，**版本** 选 98 版。空框。
- **操作**：逐字打出「方明」（y y ␣ 方、j e ␣ 明），点 `，`（不点任何提示，自动学）；清空，打 y y j e；换 86 版再打 y y j e；到用户词库的「自动学到的词」看这一条。
- **预期**：两个版本 y y j e 第二个候选都是「方明」（第一个「文明」；各按自己的码表组码，这个词两版一样）；词库里只有一条「方明」。
- **JVM**：`EngineCasesUatTest.aWordLearnedIn98IsTheUsersIn86Too`。

### TBL-85 [P1] 五笔拼音跟着选 98 版
- **前提**：B0-五笔拼音，文字包 v2 以上。五笔拼音设置的 **版本** 选 98 版。
- **操作**：看五笔设置的 **版本**；回来点 t r n y，空格；再打 n i a n。
- **预期**：五笔设置里也是 98 版（同一项）；trny 第一个是「我」；nian 照常按拼音出「年」等。
- **JVM**：`TablesWubi98UatTest.wubiPinyin98MixesPinyinIn`（:lib:ime-eval:uatTest，真数据）+ app `InputMethodSettingsTest.wubisVersionIsOneChoiceAnd98NeedsTheTextPacksTables`（两页同一项）。

### TBL-86 [P1] [共用] 五笔重码往后排：空格上屏新的第一个，选了恢复
- **前提**：B0-五笔。
- **操作**：打一个有好几个重码的编码（如 `aaaa`），长按第一个候选 A 选 **往后排**；看候选栏，按空格；再打同一编码，展开点 A；再打同一编码。最后打另一个编码、打 `z` 拼音反查，长按候选看菜单。
- **预期**：往后排后 A 排到第一页后面（重码不满一页时排最后），空格上屏的是新的第一个；点 A 上屏 A，之后 A 回到第一个。只管这个编码：别的编码不受影响；含万能键 `z` 的、拼音反查出的候选菜单里没有 **往后排**。
- **JVM**：`DemoteUatTest.tablesAndStrokesDemoteTillPicked`、`DemoteUatTest.underThoseKeysAloneTheRestMovesUpAndAPickPutsItFirstAgain`、`DemoteUatTest.aWildcardOrALookupOffersNoDemoting`；设备上不跑。

### TBL-87 [P1] [共用] 笔画往后排
- **前提**：B0-笔画。
- **操作**：打 丨乛（`sz`），长按第一个候选 A 选 **往后排**；看候选；再打 丨乛，展开点 A；再打 丨乛。然后工具栏 ⋯ 里点 **简繁** 切到繁体，打 台 的笔画 乛丶丨乛一（`znszh`），长按「臺」选 **往后排**；展开找到它，长按选 **固定首位**；再打一次，长按「臺」看菜单。最后点 **简繁** 切回简体。
- **预期**：A 排到第一页后面，第一页其余往前补；再打一样；点了 A 以后 A 回到第一个。含通配的笔画没有 **往后排**。繁体时往后排的「臺」固定首位后排第一，再打仍第一，长按菜单里没有 **取消往后排**（固定就解除了往后排）。
- **JVM**：`DemoteUatTest.tablesAndStrokesDemoteTillPicked`、`DemoteUatTest.underThoseKeysAloneTheRestMovesUpAndAPickPutsItFirstAgain`、`DemoteUatTest.aWildcardOrALookupOffersNoDemoting`；设备上不跑。

### TBL-89 [P1] 并入基础词库的词，五笔打满四码时排在码表自己的词后面
- **前提**：B0-设置，按 WD-09 的做法把 `dict-words.txt` 并入「基础词库」；添加五笔，回测试页切到五笔。
- **操作**：点 j b y s，看候选（并入的词在后台编成五笔的码，还没出现就删光再打，最多等约 10 秒）；删光；点 r k o q，看框和候选。
- **预期**：j b y s 是码表自己的「临阵磨枪」「电子文档」「电子计算机」在前，基础词库的「量子计算机」「量子文化村」在后。r k o q 四码唯一，「打嘴炮」直接上屏（框里是「打嘴炮」）。
- **JVM**：`cargo test` 的金样 `lib/engine-rs/parity/engine`（码表按合并词库建的索引 `merged.<im>.ymc`）；设备上照跑。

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
- **预期**：五笔的底栏和拼音的一样：**全**、**笔**、一 丨 丿 丶 乛、×（0.8.1 起），点 **笔** 换成 **调** 和 ˉ ˊ ˇ ˋ；**全** 的字比候选的字小，五个笔画（乛 丶 也是）在键的上下正中。笔画的是 **全**、一个空位、ˉ ˊ ˇ ˋ、×（打的就是笔画，不放 **调/笔** 和笔画键），各键和五笔换成声调时在同一处；点 **全** 只列单字，点 ˊ 只留有二声读音的字。
- **JVM**：`FilterBarUatTest.aTableHasStrokesAndTonesStrokeTonesAloneAndEnglishNoBar`（键和左右两头的位置）；场景快照 `expanded-bottom-tones`、`expanded-bottom-stroke`。
- **设备**：`uat/tools/uat.py` 跑五笔那半；笔画的那半看 JVM。

### TBL-90 [P0] 笔画：丨乛一 分词 丨乛一 出「中国」，三个平台都跑
- **前提**：B0-笔画。
- **操作**：点 丨 乛 一 分词 丨 乛 一（键名 s z h split s z h），按空格。
- **预期**：首选「中国」，空格后框里是「中国」（笔画的词在切到笔画时另起线程建，没建好时先等）。

### TBL-95 [P1] [共用] 笔画只认大陆笔顺：台湾的写法打不出这个字
- **前提**：B0-笔画。空框。
- **操作**：点 乛 丨 丨 乛 丨，看第一页；重输，点 丨 乛 丨 乛 丨，看候选。再点 丶 乛 丶 丿 丶，看第一页；重输，点 丶 乛 丶 丶 丿，看候选。
- **预期**：乛丨丨乛丨 第一页有「出」，丨乛丨乛丨（台湾的写法，0.7.2 能打出来）的候选里没有「出」；丶乛丶丿丶 第一页有「必」，丶乛丶丶丿 的候选里没有「必」。每个字只有一种笔顺，和字卡、拼音里的笔画筛选一样。
- **JVM**：`StrokeInputUatTest.aCharacterIsTypedByTheMainlandsOrderAloneNotTaiwans`（:lib:ime-eval:uatTest，真数据，另有「花」）；设备上照跑。

### TBL-96 [P1] [共用] 通用规范汉字表里手机上要两个编码单元的字也能用笔画打
- **前提**：B0-笔画。空框。
- **操作**：点 一 乛 丨 丿 丿 丶 一 丨 乛 一（「𬌗」：牙、合），看第一页，点「𬌗」。
- **预期**：第一页有「𬌗」，点了框里是「𬌗」（一个字，不是两个乱码）。这 196 个字能单字打、能筛，不进笔画分词的词。
- **JVM**：`StrokeInputUatTest.aCharacterOfTheTablePastTheBmpIsTyped`（:lib:ime-eval:uatTest，真数据）；设备上照跑。

### TBL-92 [P1] [共用] 笔画打长词：最多十二个字，手动加的词刚加好就能打，打过的词排前面
- **前提**：B0-笔画。**用户词库** 里手动加一个词「大小天下人文方」（拼音随意）。
- **操作**：回测试页切到笔画，点 丨 分词 丿 分词 丿 分词 乛 分词 一 分词 丿 分词 丨（键名 s split p split p split z split h split p split s），看第一页；重输。再按「大小天下人文方」每个字的第一笔分词打（一 分词 丨 分词 一 分词 一 分词 丿 分词 丶 分词 丶，键名 h split s split h split h split p split n split n），看第一页。再在分词后连按十二次以上 一 分词，看候选栏上方的笔画。
- **预期**：第一次第一页有「中华人民共和国」；第二次第一页有「大小天下人文方」；笔画最多十二段，第十二段以后再点 分词 不再加段。
- **JVM**：Rust `the_users_words_lead_the_most_typed_first_read_anew_as_they_change`（手动加的词、打过的词）、`cargo test` 的金样 `lib/engine-rs/parity/stroke-session`（最多十二段）和 `lib/engine-rs/parity/stroke`（长词）；设备上照跑。

### TBL-98 [P0] [共用] 重码的第一个跟着前面的词；学了也只在那个词后面变；一、二码没学过不动
- **前提**：B0-五笔。空框。
- **操作**：打「我要」，点 f c u 看第一个，清空；打「蓝天白」，点 f c u 看第一个，清空；在空框点 b 看第一个。再在「我要」后面点 f c u 选「云」上屏，连做两次；第三次在「我要」后面点 f c u，又在「你要」后面点 f c u。
- **预期**：「我要」后面是「去」，「蓝天白」后面是「云」，b 是「了」。在「我要」后面连选两次「云」以后，「要」后面第一个是「云」；在别的词后面还照原来的。（逐字、分词打出的词跟着哪个词见 TBL-113。）
- **JVM**：`TableLearningUatTest.theFirstGoesByTheWordBeforeAndMovesAfterItAlone`（:lib:ime-eval:uatTest，真数据）；鸿蒙、iPhone 用同一个引擎，设备上各看一遍 f c u 和 b。

### TBL-99 [P0] 逐字打出的词：第一次记住就排第二，三次第一
- **前提**：B0-五笔。空框。
- **操作**：打 g g x a 看候选（没有「王红」）。逐字打「王红」（g g g g ␣、x a ␣），点 `，`，清空，打 g g x a 看候选；再这样打一遍、看一遍；再来一遍。
- **预期**：第一次之后「王红」就排第二（记住了；第一是码表的「环绕」），第二次之后照旧第二，第三次之后排第一；全程没有提示条。
- **JVM**：`TableLearningUatTest.aWordTypedApartIsSecondAtOnceThenFirst`（:lib:ime-eval:uatTest，真数据）；设备上不跑。
- **iOS**：FlowsUatHarnessTests.testAWordTypedApartComesFirstTheThirdTime。

### TBL-100 [P0] 无痕、密码框、终端里逐字打的不学；换框时也不带过去
<!-- learning: C46 -->
- **前提**：B0-五笔。测试页的普通框和无痕框（不让输入法学习的框）。
- **操作**：在无痕框里逐字打「李明」，点 `，`；回普通框点 s b j。再在无痕框里逐字打「李」「明」，不点标点，直接换到普通框点 s b j。最后在普通框逐字打「李明」，不点标点换到无痕框，再回普通框点 s b j。密码框、终端里各照第一步做一遍。
- **预期**：前两次候选里都没有「李明」；第三次有（在能学的框里打的，换框时就学）。密码框、终端里打的也没有。
- **JVM**：`TableLearningUatTest.nothingTypedWhereLearningIsOffIsLearned`（:lib:ime-eval:uatTest，真数据，无痕框和换框）、Rust `a_run_typed_where_nothing_is_learned_is_not_learned_from_in_the_field_after`；终端由宿主按不学习的框处理：app `CapabilityFlagsTest.aTerminalIsOneAndLearnsNothing`；设备上密码框、终端各看一遍。
- **iOS**：BoardsUatHarnessTests.testNothingOfAPasswordIsLearned。

### TBL-101 [P1] [共用] 删掉的词逐字再打也不回来
- **前提**：B0-五笔，照 TBL-11 第 1 步学到「李明」。
- **操作**：点 s b j，长按「李明」点 **删除**，确认；逐字打「李明」，点 `，`，连做三遍；再点 s b j。切到拼音，打 liming 看候选。到 **用户词库 → 手动添加的词** 加「李明」（li ming），回五笔点 s b j；清空，再逐字打一遍「李明」，点 `，`，看 **自动学到的词**。
- **预期**：五笔 s b j 的候选里一直没有「李明」；在拼音里用拼音打「李明」照旧能打（词库里有），但它不是你的词。想要回来，在用户词库里手动加：加了以后 s b j 又有「李明」，再逐字打它也照常学，自动学到的词里有「李明」。
- **JVM**：`TableLearningUatTest.aWordDeletedIsNotLearnedBack`（:lib:ime-eval:uatTest，真数据）；手动加回后照常学 Rust `a_word_typed_a_character_at_a_time_is_learned_but_where_blocked_or_deleted_and_not_the_users_again`（「deleted, then added by hand」一行）；设备上不跑。

### TBL-102 [P1] 清空学到的：码表的顺序一起清，学到的词留下
<!-- learning: U-86 -->
- **前提**：B0-五笔，照 TBL-11 第 1 步学到「李明」，照 TBL-14 让「寸」排到 fghy 第一。
- **操作**：**词库与短语 → 用户词库 → 清空学到的**，看确认框，点 **清空**（不勾全部清空）；回到五笔点 f g h y，清空，再点 s b j。
- **预期**：确认框「清掉」里写着「各处学到的顺序（码表的也清）」，「留下」里没有「码表调频学到的顺序」；fghy 回到「雨」「寸」「圷」；s b j 的候选里还有「李明」。
- **JVM**：`TableLearningUatTest.clearingWhatWasLearnedClearsATablesOrderNotTheWords`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### TBL-103 [P1] 从 0.7.3 升级：开过调频的码表第一不变，关着的从码表顺序开始；记住的词成了你的词
- **前提**：装着 v0.7.3 正式版。添加五笔，打开 **调频**；添加二笔，不开。两个里各找一个重码把第二个连着选两次；五笔里逐字打一个词，点提示条的 **记住**。
- **操作**：覆盖装要测的这一版，打两个重码各看第一个；五笔的重码前面先打别的字再看一遍；改选五笔重码的另一个字一次，再看；在拼音里打记住的那个词；看五笔、二笔的设置页。把 v0.7.3 里存的整份备份恢复到一台新装的手机上，再看一遍。
- **预期**：五笔的第一还是选过的那个，前面打什么都一样，改选一次后让位；二笔的第一是码表原来的。记住的词在拼音里也能打，长按有 **删除**。第一次切到二笔时键盘上方出一次「候选现在会按前文和你的选择排……」，切到五笔没有，切走再回来、锁屏再开都不再出。两个设置页都没有「调频」「恢复码表顺序」。恢复备份的手机上词和顺序一样，第一次切到二笔时也出一次那条提示（这台手机上自己用过二笔的不出，切到五笔不出）；恢复结果里没有「没恢复的设置」。
- **JVM**：Rust `an_old_table_first_is_first_after_any_word_where_its_order_by_use_was_on_till_another_is_picked`、`the_firsts_of_a_record_0_7_3_wrote_move_where_its_order_by_use_was_on`（读 0.7.3 原样写的记录）、`a_word_forgotten_in_0_7_3s_pinyin_stays_a_tables_and_a_dictionarys_is_no_deletion`（0.7.3 里在拼音里忘掉过的词：码表里记住的照旧成你的词，词库里的不算删掉、照旧能再学会，自己的词删掉的还是删掉的；读 0.7.3 原样写的记录）、`the_old_firsts_move_once_and_a_backup_of_before_by_the_settings_restored_with_it`、`an_old_backups_table_words_are_the_users_once_restored_but_not_one_deleted_here`、恢复后的提示 `a_restored_backup_of_073_tells_of_the_order_where_the_table_is_first_used`、`whom_an_old_backup_changes_the_order_for_is_written_before_the_record_and_taken_back_where_that_is_not`（恢复到一半被杀也不漏）、youmo-backup `an_old_phones_table_order_comes_back_and_is_never_left`；发版时用 v0.7.3 的安装包跑一遍。

### TBL-104 [P1] 屏蔽一个词在拼音和码表里都算数，码表自带的也不再出现；单个的字只管这个编码
- **前提**：B0-五笔。空框。
- **操作**：打 w q v b，长按「你好」看菜单，点 **屏蔽**，看确认框，确认；再打 w q v b。切到拼音打 nihao 看候选。到 **用户词库 → 屏蔽的词** 恢复「你好」，回五笔再打 w q v b。再到 **用户词库** 导入 `uat/fixtures/dict-words.txt`（里面有「氪喵糖铺」，编码和「打嘴炮」一样是 rkoq），切到拼音打 dazuipao 屏蔽第一个「打嘴炮」，回五笔打 r k o q；恢复「打嘴炮」，再打 r k o q。
- **预期**：确认框写所有输入法里都不再出现；五笔 wqvb、拼音 nihao 都没有「你好」，五笔里剩下别的字词时也不因此自动上屏；恢复后两边都有。在拼音里屏蔽「你好」，五笔里一样没有。屏蔽「打嘴炮」后 rkoq 的候选里是导入的「氪喵糖铺」，等你选，不自动上屏；恢复后打满四码又自动上屏「打嘴炮」。
- **JVM**：Rust `a_word_blocked_in_pinyin_or_in_a_table_is_shown_by_neither_though_it_is_the_tables_own`、`a_word_blocked_everywhere_is_hidden_the_tables_own_too`、`a_lone_whole_code_commits_itself_but_for_a_word_of_the_users_own`（屏蔽后只剩导入的词，不自动上屏）；单个的字见 TBL-36；设备上不跑。

### TBL-105 [P1] [共用] 笔画里删除、屏蔽的词，换一种打法也不再出来
- **前提**：B0-笔画，照 TBL-66 用分词打出「日王」。
- **操作**：丨 分词 一，长按「日王」点 **删除**；再打 丨 乛 分词 一 一，又切到拼音打 riwang。在笔画里长按词库里的「中国」点 **屏蔽**，再用别的笔画数打它，拼音里打 zhongguo。
- **预期**：删除后笔画换几笔打、拼音里打都不再是你的词；「中国」在笔画（不管打几笔）、拼音、码表里都不再出现，在 **屏蔽的词** 里恢复。屏蔽「大夫」，拼音 dafu、daifu 都不再出现；手写里屏蔽一个多音字、从联想里屏蔽「大夫」也一样；**屏蔽的词** 里「大夫」每个读音一行，恢复任一行，拼音、五笔、笔画里都回来。
- **JVM**：Rust `a_word_deleted_or_blocked_in_strokes_goes_from_every_input_method_whatever_strokes_it_is_typed_by`、`a_word_blocked_in_a_table_or_in_strokes_is_shown_by_none_of_its_readings`、`a_word_blocked_in_handwriting_or_as_a_prediction_is_shown_by_none_of_its_readings`、`a_word_put_in_once_and_deleted_is_not_the_users_picked_again_by_its_characters`、`a_split_word_is_the_users_as_it_is_learned_simplified`（繁体输出时分词打出的词按简体记，删除、屏蔽对得上）；设备上不跑。

### TBL-106 [P1] [共用] 笔画里一个字一个字打出的字不记成词；用分词打两次才记，和拼音一样
- **前提**：B0-笔画。空框。
- **操作**：打 丿 一 分词 一 看候选，重输。不按分词，逐字打「甜」「王」「来」「了」（各自点候选），中间不停；再打 丿 一 分词 一；清空，按 `，` 断开后照样再来一遍。看 **自动学到的词**。再用分词打「甜王」（两个字的笔画打全）上屏两次，看 **自动学到的词**，打 丿 一 分词 一，切到拼音打 t i a n w a n g。空框里打 丨 乛 一 丨 分词 * 丿 乛 丨（* 是通配），看候选，不选字，直接按数字键 0，看 **自动学到的词**；清空，再打同样的笔画。
- **预期**：逐字打过以后第一页还是没有「甜王」，候选和打之前一样，自动学到的词里也没有。用分词上屏两次后自动学到的词里有「甜王」，笔画里它排第一，拼音里也有。全程没有提示条。带通配的那次候选全是单字（「中」第一），没有词；按 0 后框里「中孕0」，「中孕」不算你的词：自动学到的词里没有它，再打同样的笔画第一个还是「中」。一句里有手动加过的词，没等选、按别的键整句上屏的，不算用过它（只在 JVM 上断言）。从 0.8.0 升级、恢复 0.8.0 的备份以后，那时逐字打记下的词不再出现（只在 JVM 上断言）。
- **JVM**：`StrokeInputUatTest.charactersTypedOneAtATimeTeachNoWordASplitTwiceDoes`（:lib:ime-eval:uatTest，真数据）、Rust `characters_typed_one_at_a_time_teach_nothing_the_same_word_split_twice_is_the_users`、`characters_typed_one_at_a_time_change_nothing_of_what_a_split_lists`、`the_words_0_8_0_kept_of_strokes_typed_apart_are_read_as_nothing_and_gone_once_the_record_is_written_anew`、`the_words_0_8_0_kept_of_strokes_typed_apart_are_left_out_of_its_backup`、`a_key_ending_a_split_counts_only_what_was_shown_towards_a_short_word`（按别的键结束分词）、`the_users_own_word_in_a_sentence_put_in_unseen_as_a_key_ends_a_split_is_no_use_of_it`（这样上屏的一句里有手动加的词）；设备上不跑。

### TBL-107 [P1] 笔画分词：打过一样多次的词最近打的在前，长按写明按笔顺认出来；带「𬌗」的词也能打
- **前提**：B0-笔画。空框；用户词库里手动加「交𬌗」（读音随意）。
- **操作**：打 丿丶 分词 一一 选「人乭」，再打 丿丶 分词 丿丶 选「人乵」。打 丿 分词 看候选，长按「人乵」看 **为什么排在这**。打「交」的前几笔 分词 「𬌗」的前几笔（一 乛 …）。用分词打「𬌗」「王」选「𬌗王」，再换几笔打它。
- **预期**：「人乵」第一、「人乭」第二，词典的词在后面；理由写「你打过的词，按每个字的笔顺认出来」，词库里的词写「词库自带的顺序」，你的词写「你的词」。「交𬌗」「𬌗王」都打得出，换几笔打「𬌗王」排第一。
- **JVM**：Rust `twenty_words_the_same_strokes_start_list_the_last_typed_first`、`those_put_in_whole_the_last_of_the_same_count_first_then_the_users_own_then_the_dictionarys`、`of_the_words_typed_the_same_day_the_last_is_first_on_the_days_after_too`、`a_word_with_a_character_past_the_bmp_is_matched_a_character_a_part`，真数据 `StrokeInputUatTest.aWordWithACharacterOfTwoUnitsIsFirstOncePutIn`（:lib:ime-eval:uatTest）；设备上不跑。

### TBL-110 [P1] 从 0.7.3 升级：用过、没开调频的码表，第一次再用时提示一次候选怎么排；别人都不提示
- **前提**：同 TBL-103（五笔开着调频、二笔没开，都用过）；另用笔画打过字、关掉了它的 **调频**。
- **操作**：覆盖装要测的这一版。先在无痕窗口里切到二笔，再到普通框切到拼音、五笔、二笔，每次看键盘上方；停十秒，切走再切回二笔，再切到笔画；强行停止后再打开键盘看二笔。从 v0.7.3 重来一遍：覆盖装后先到 **用户词库 → 清空学到的** 勾 **全部清空** 点 **清空**，再到普通框切到二笔。另在新装的手机上打开二笔、五笔各看一次。
- **预期**：只在普通框里第一次切到二笔时出一次「候选现在会按前文和你的选择排。要某个字一直第一，长按它选固定首位。」，约 8 秒或按下一个键后收起；无痕窗口、拼音、五笔里不出，之后哪里都不再出（笔画也不出：说过一次就够）。先全部清空的那一遍，切到二笔不出。新装的手机上从来不出。关着 **用我的输入习惯** 时不出，打开后第一次用才出。五笔按正在用的版本算（86、98 各记各的）。
- **JVM**：Rust `a_table_whose_order_changed_for_its_user_is_told_of_once_where_it_is_used`、`the_notice_waits_while_the_habits_are_off`、`the_notice_is_of_the_wubi_typed_with`、`a_clear_of_everything_takes_the_notice_of_the_order_too`，安卓 `OrderNoticeUatTest`，iOS `OrderNoticeHarnessTests`（一行放得下，不截断）；设备上同 TBL-103，发版时手动跑。

### TBL-111 [P1] 手动加的、导入的词，在码表和笔画里也能长按删除
- **前提**：B0-五笔，启用笔画。空框；用户词库里手动加「甜恭」，读音 tian gong；按 WD-09 的做法把 `uat/fixtures/dict-words.txt` 导入用户词库。
- **操作**：五笔打 t d a w，长按「甜恭」看菜单；切到笔画，打 丿 一 丨 分词 一 丨 丨，长按看菜单和 **为什么排在这**，点 **删除**，确认；回五笔再打 t d a w。再打 j b y s，长按「量子计算机」（导入后没选过），点 **删除**，确认；再打 j b y s；切到拼音打 liangzijisuanji，长按「量子计算机」看菜单。
- **预期**：五笔里「甜恭」在候选里，笔画里它第一；两处菜单里都有 **删除**；笔画里的理由写「你的词」；删除后五笔、笔画里都没有它，用户词库里也没有。「量子计算机」在五笔里也有 **删除**，删后 j b y s 里没有它，**导入的词** 里这次导入少一个词；拼音里它只是按整句拼出来的（「量子」「计算机」词库里都有），长按的菜单里没有 **删除**。
- **JVM**：Rust `a_word_of_the_users_can_be_deleted_in_a_table_a_merged_dictionarys_only_blocked`（加的、导入的有删除，并入基础词库的只能屏蔽）、`a_word_added_by_hand_is_the_users_under_a_split_and_can_be_deleted_there`；设备上手工跑。

### TBL-112 [P1] 笔画分词：选了第一段又把后面的笔画删光，接着打的字不和它连成词
- **前提**：B0-笔画。空框。
- **操作**：打 丨 乛 一 一 分词 一 一 丨 一，点「日」，连点 ⌫ 到笔画删光（框里「日」留着）；打 丶 一 丿 丶 丿 丶，点「交」，点 `，`。看 **用户词库 → 自动学到的词**，切到拼音打 rijiao，长按「日交」。清空，再打 丨 乛 一 一 分词 一 一 丨 一，点「日」，点三下 ⌫（剩一个 一），打 一 丨 一，点「王」；清空，第二遍照样再来一次，看自动学到的词。
- **预期**：第一遍框里「日交，」，自动学到的词里没有「日交」，拼音里长按它没有 **删除**（不是你的词）。第二遍笔画没删光，是同一次打的：框里「日王」，两次以后自动学到的词里有「日王」。
- **JVM**：Rust `a_first_part_picked_is_no_part_of_the_next_word_once_the_rest_is_deleted`；设备上手工跑。

### TBL-113 [P1] [共用] 逐字、分词打出的词跟着它第一个字前面的词
- **前提**：B0-五笔。空框；没打过「请示」「请求」。
- **操作**：打 t r w u 空格上屏「我们」（trwu 下还有别的词，不自动上屏），接着逐字打「请」（y g e 空格）、「示」（f i 空格），点 `，`，清空；再这样打一遍。空框里打 y g f i 点「请求」，清空，再一遍。然后在空框、「他们」后面、「我们」后面各打 y g f i 看第一个。
- **预期**：空框里和「他们」后面第一个是「请求」；「我们」后面第一个是「请示」（它跟的是「我们」，不是「请」）。
- **JVM**：`TableLearningUatTest.aWordTypedApartGoesByTheWordBeforeItsFirstCharacter`（:lib:ime-eval:uatTest，真数据，照上面的步骤）、Rust `a_word_typed_a_character_at_a_time_is_first_after_the_word_it_followed`，笔画分词一段一段选出的词 Rust `a_word_typed_split_follows_the_word_before_its_first_part`（在设备上看不出差别，只在这里断言）；五笔这一半设备上手工跑。

### TBL-114 [P2] [共用] 五笔拼音：一个字用五笔、一个字用拼音逐字打出的词，也成你的词
- **前提**：B0-五笔拼音。空框；没打过「李明」。
- **操作**：点 s b 选「李」，点 m i n g 选「明」，点 `，`；清空，点 s b j，看候选，再点 e。
- **预期**：sbj 的候选里有「李明」；打到 sbje 自动上屏「李明」（和帮助文档写的一样）。
- **JVM**：`TableLearningUatTest.aWordTypedByACodeAndByPinyinIsPutInAtItsFourthCode`（:lib:ime-eval:uatTest，真数据）；Rust `a_word_typed_by_its_codes_and_by_pinyin_in_turn_is_the_users_under_its_code`；设备上手工跑。

### TBL-115 [P2] [共用] 五笔逐字打的繁体词，码表里没有的不学
- **前提**：B0-五笔。空框；用户词库「自动学到的词」里没有「开会」。
- **操作**：点 u g a 选「開」，点 w g l j 选「會」，点 `，`；打开 **用户词库** 看「自动学到的词」；回测试页点 u g w g 看候选。
- **预期**：「自动学到的词」里没有「开会」，也没有「開會」；u g w g 的候选里没有「開會」。
- **JVM**：Rust `a_traditional_word_typed_a_character_at_a_time_is_a_use_where_the_table_has_it_and_never_the_users`（码表里有的繁体词照旧在它的编码下算选了一次）；设备上手工跑。

### TBL-116 [P1] [共用] 笔画：回车上屏的笔画删掉以后，前面学到的词还在
- **前提**：B0-笔画。空框；用户词库「自动学到的词」里没有「好拟」。
- **操作**：用分词打 乛丿一乛丨一 分词 一丨一乛丿丶，选「好拟」；清空，再打一遍选「好拟」；接着打 一丨，按回车（框里是「好拟一丨」）；按两次 ⌫，再打一画 一；打开 **用户词库** 看「自动学到的词」。
- **预期**：「好拟」还在。按四次 ⌫（「好拟」也删掉）再打一画，「好拟」不在了。
- **JVM**：Rust `strokes_put_in_by_enter_and_deleted_leave_the_word_before_them_learned`。

### TBL-117 [P1] [共用] 笔画分词打到一半放进符号：没见过的字不连成你的词
- **前提**：B0-笔画。空框；用户词库「自动学到的词」里没有「好拟」。
- **操作**：打 乛丿一乛丨一 分词 ＊ 丨一乛丿丶（候选只有「好」这类单字），不选，从符号面板点一个 ★；看「自动学到的词」。清空，再打一遍，先点「好」，看到「拟」后从符号面板点 ★；清空，第二遍照样再来一次。
- **预期**：每遍框里都是「好」加第二个字再加 ★。第一遍打几次都不学成词；第二遍（第二个字的候选看见过）两次以后学成「好拟」。
- **JVM**：Rust `parts_put_in_from_a_list_never_shown_are_no_word_of_the_users`。

### TBL-118 [P1] [共用] 五笔拼音：带 z 的拼音不当万能键，选过的往前排
- **前提**：B0-五笔拼音。空框；没学过东西。
- **操作**：打 z a i 看候选；选「在」两次；再打 z a i，长按第一个。打 z h o n g，选「重」两次，再打一遍。
- **预期**：z a i 的拼音候选（再、在……）排在陈、礴等五笔猜出来的字前面；选过两次后「在」第一，长按菜单有 **固定首位**、**往后排**、**屏蔽**。z h o n g 选过两次后「重」第一。
- **JVM**：Rust `a_z_in_what_pinyin_spells_is_a_letter_not_the_wildcard`、`a_wildcards_guess_at_what_pinyin_spells_keeps_its_whole_code_as_the_hint`。

### TBL-119 [P2] [共用] 码表滑行：点另一个打满就上屏的读法，后面照样有联想
- **前提**：B0-五笔，**在键上划** 选 **滑行输入**，**联想** 开。空框。
- **操作**：划一个编码，点第一个候选后面那个编码打满、只有它一个的词；再把同一个词用编码敲出来。
- **预期**：两次上屏后的联想、表情一样；词只记一次。点完马上按空格，照常打出空格（编码敲满自动上屏后 1 秒内的空格仍被吃掉）。
- **JVM**：Rust `another_reading_whose_code_commits_itself_is_followed_by_what_the_code_typed_is`、`a_space_after_another_reading_tapped_is_the_users_own`。

### TBL-120 [P2] [共用] 拼 开着时滑行按拼音查
- **前提**：B0-自然码，**在键上划** 选 **滑行输入**。空框。
- **操作**：点 **拼**，划 h-a-o；再划一个音节；再点 **拼** 关掉，划 h-a-o。
- **预期**：拼 开着时编码行是 `拼 hao`，候选有「好」并带自然码编码；接着划先上屏第一个候选。关掉后按自然码的编码读。
- **JVM**：Rust `a_glide_with_the_pinyin_key_on_is_read_as_pinyin`。

### TBL-121 [P1] 笔画分词打一句话：先列前几个字的词，选一个剩下的接着打
- **前提**：B0-笔画。空框。
- **操作**：打「晚上回家吃饭」每个字的头两笔：丨乛 分词 丨一 分词 丨乛 分词 丶丶 分词 丨乛 分词 丿乛，看第一页；点「晚上」，看编码栏和第一页；点「回家」，再点「吃饭」。切到拼音打 w s h j c f。再打一遍头两笔，点「晚上」后按两下 ⌫，点重输。
- **预期**：第一个候选是「晚上」，第一页还有别的词和第一个字的候选（「是」）。点了「晚上」，框里还没有字，编码栏是「晚上丨乛'丶丶'丨乛'丿乛」，前五个里有「回家」（栏上放不下就点 ⌄）；再点「吃饭」后框里「晚上回家吃饭」，编码栏空。一段段选完的整句是你的词，拼音里第一页有。⌫ 一下去掉一笔（编码栏剩「晚上丨乛'丶丶'丨乛'」），「晚上」不动；重输后编码栏全空，框里没有字。
- **JVM**：`StrokeInputUatTest.theFirstCharactersWordsAreListedAndTheRestStaysTyped`（:lib:ime-eval:uatTest，真数据）、Rust `the_first_parts_words_go_before_their_characters_and_leave_the_rest_typed`、`a_first_parts_word_is_the_users_too_and_none_blocked_or_forgotten`；设备上照跑。

### TBL-122 [P1] 笔画分词打一句话：每个字三笔，整句排第一
- **前提**：B0-笔画。空框。
- **操作**：打「晚上回家吃饭」每个字的头三笔：丨乛一 分词 丨一一 分词 丨乛丨 分词 丶丶乛 分词 丨乛一 分词 丿乛乛，看第一页，点空格。清掉 App 数据（文字包留着），再打一遍，最后多按一下 分词，点空格。再清掉，第三遍「上」的第二笔用 通配。
- **预期**：三遍第一个候选都是「晚上回家吃饭」，第二个是「晚上」，往后还有单字；空格上屏整句，编码栏空。打字跟手，按键不卡。
- **JVM**：`StrokeInputUatTest.aSentenceOfThreeStrokesACharacterGoesFirst`（:lib:ime-eval:uatTest，真数据）、Rust `five_parts_and_more_make_a_sentence_first_where_enough_strokes_tell`、`a_split_just_pressed_lists_what_the_parts_before_it_are`、`a_wildcard_stands_for_a_stroke_in_words_and_sentences_of_the_parts`；设备上照跑。

### TBL-123 [P1] 笔画分词打一句话：整句一下上屏不算你的词，一段段选的算
- **前提**：B0-笔画。空框，没学过东西。
- **操作**：打「晚上回家吃饭」每个字的头三笔，点空格上屏第一个「晚上回家吃饭」。清空，打每个字的头两笔，看第一个候选；依次点「晚上」「回家」「吃饭」。清空，再打每个字的头两笔。
- **预期**：整句上屏以后，打两笔第一个还是「晚上」。一段段选过以后，打两笔第一个是「晚上回家吃饭」。
- **JVM**：`StrokeInputUatTest.aSentencePutInWholeIsNoWordOfTheUsersOnePickedInPiecesIs`（:lib:ime-eval:uatTest，真数据）、Rust `a_sentence_of_five_characters_is_the_users_only_as_picked_in_pieces`、`five_parts_put_in_at_once_are_no_word_of_the_users`、`a_long_word_of_the_dictionary_or_imported_is_a_piece_as_any_other`、`a_long_word_deleted_is_not_learned_back_from_its_pieces`。

### TBL-124 [P1] 笔画分词打一句话：打标点、0、符号，上屏的是读完所有字的那一个
- **前提**：B0-笔画。空框，没学过东西。
- **操作**：打「晚上回家吃饭」每个字的头两笔（第一个是「晚上」），看往后第一个六个字的候选，点 ，。清空，再打一遍，点 **0**；清空，再打一遍，从符号面板点 ★。清空，打 丨乛一 分词 丨一一 分词 乛乛乛乛乛乛（最后一段什么字都没有），点 ，；清空，再打一遍，从符号面板点 ★。清空，打「生日快乐」每个字的头两笔，往后找 🎂 和第一个四个字的候选，记下哪个在前，点 ，；清空，再打一遍，点 **0**。
- **预期**：前三遍上屏的都是看到的那个六个字的候选，后面跟着 ，、0、★；它不算你的词，再打两笔第一个还是「晚上」。后两遍一样：前两个字的词加标点，没有字的那一段丢掉，框里没有笔画。「生日快乐」那两遍，🎂 排在第一个四个字的候选前面，上屏的是那个四个字的候选，不是 🎂；🎂 没出来或排在后面的，这两遍测不到，记为阻塞，换一个有表情的四字词。
- **JVM**：`StrokeInputUatTest.aKeyAfterTheFirstCharactersWordsPutsInTheWholeSentence`（:lib:ime-eval:uatTest，真数据）、Rust `a_key_after_the_first_parts_words_puts_in_what_reads_all_the_parts_unlearned`、`the_first_parts_words_go_before_a_word_of_all_the_parts_a_sentence_is_much_likelier_than`、`strokes_nothing_reads_are_dropped_by_a_comma_and_a_panels_symbol_alike`、`a_key_after_a_split_puts_in_the_sentence_not_an_emoji_before_it`、`what_a_filter_kept_goes_in_before_a_symbol_not_what_reads_all_the_parts`（首字开着时放符号，上屏的是筛出来的单字）。

### TBL-125 [P1] 笔画打错了，把光标移到中间改
- **前提**：B0-笔画。空框。
- **操作**：打 丿 一 分词 丨 乛 一，点编码行里 丿一 和 ' 之间，点 ⌫，再点 丶。光标还在中间时点 通配，再点 ⌫。点两下 分词。光标移到最前面，点 ⌫。最后点「第一个候选」。
- **预期**：光标停在点的地方，候选不变；⌫ 只删光标前的一笔，补的一笔插在那里，候选和从头打 `丿丶'丨乛一` 的一样；通配也插在光标处；挨着已有的 ' 再点 分词 没有反应；光标在最前面时 ⌫ 什么也不删，不会删到框里的字；点候选整个上屏，编码行空。
- **JVM**：Rust `the_strokes_are_edited_where_the_cursor_was_put`、`strokes_put_right_in_the_middle_list_what_they_do_typed_so`；设备上不跑。

### TBL-126 [P1] 笔画分词打一句话：点选好的词重选，退格撤销选择
- **前提**：B0-笔画。空框。
- **操作**：打「晚上回家吃饭」每个字的头两笔，点「晚上」「回家」；点编码行里的「晚上」；点另一个两个字的词；再点它，点一个单字；再点那个单字，点 ⌫；在空格上往左滑过笔画的开头。最后按回车。
- **预期**：点「晚上」后光标停在它后面，候选第一个是「晚上」，后面是 丨乛'丨一 的别的词和字；换成一样长的，「回家」和后面的笔画不动；换成单字，剩下的「丨一」和「回家」的笔画变回来接着选；⌫ 只把选择变回笔画，一笔都不少，光标在那几笔后面；空格左滑也能停到选好的词上。回车把选好的字和剩下的笔画一起上屏。
- **JVM**：Rust `a_pick_is_gone_back_to_and_backspace_takes_it_back`、`a_pick_gone_back_to_lists_what_its_own_strokes_are_the_one_picked_first`、`one_as_long_picked_again_keeps_the_picks_after_it_a_shorter_one_their_strokes`、`what_is_picked_goes_in_with_the_rest_and_is_learned_with_it`、`a_symbol_with_the_cursor_at_a_pick_takes_the_picks_after_it_and_the_rest`；设备上照跑。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 TypingHarnessTests.testStrokeCodeRow。
- **鸿蒙**：`harmony/tools/harness.sh` 的 TypingHarness/aTapOnStrokesPickedGoesBackToThemAndBackspaceTakesThemBack。

### TBL-127 [P1] 笔画候选里有表情、符号和日期
- **前提**：B0-笔画。空框。
- **操作**：打 丶 乛 丶 丶，看候选，点 ❤️。用分词打「日期」每个字的全部笔画（丨乛一一 分词 一丨丨一一一丿丶丿乛一一），看候选。在 **通用输入** 关掉 **表情候选**，再打 丶 乛 丶 丶。
- **预期**：「心」第一，❤️ 在笔画正好打全的字后面、第一页里；点它框里就是 ❤️，之后「心」照旧第一。「日期」后面有今天的日期。关掉以后没有表情。
- **JVM**：`StrokeInputUatTest.emojiAndDatesFollowTheCompleteCharacters`（:lib:ime-eval:uatTest，真数据）、Rust `emoji_symbols_and_dates_stand_after_the_characters_whose_strokes_are_complete`、`an_aside_goes_in_as_text_no_word_and_nothing_of_a_word`、`a_date_in_characters_is_no_word_nor_a_part_of_one`；设备上不跑。

### TBL-128 [P1] 导入的词用笔画分词打得出
- **前提**：B0-笔画。导入一个词库文件（并入用户词库），里面有词典没有的词。空框。
- **操作**：用分词打其中一个词，每个字打开头几笔，看候选；再把每个字的笔画打全。点它上屏，再打一次再点。长按另一个导入的词选 **屏蔽**，再打它。
- **预期**：只打开头几笔时，它在词典的词（最多前 16 个）后面、拼出来的句子前面；打全时排第二。长按写着是导入的词，能 **删除**、**屏蔽**。上屏一次不进「自动学到的词」，第二次进，以后排在前面。屏蔽的不再出现。
- **JVM**：Rust `an_imported_word_is_typed_by_strokes_after_the_dictionarys_and_the_users_once_put_in_twice`、`an_imported_word_its_strokes_only_begin_waits_for_sixteen_of_the_dictionarys`；设备上不跑。

### TBL-144 [P1] [共用] 并入基础词库的词用笔画分词打得出
- **前提**：B0-笔画。把一个词库文件并入基础词库，里面有词典没有的词。空框。
- **操作**：用分词打其中一个词，每个字打开头两笔；不用分词打它第一个字的笔画。切到五笔打这个词的编码。到基础词库里关掉这个词库，再用分词打一次。
- **预期**：用分词打得出，排在词典自带的词后面；不用分词不出现。五笔也打得出。关掉词库以后两边都没有了。
- **iOS、鸿蒙**：词库由 App 合并时一起整理好，键盘只读：先并入词库，再在 **输入法** 页打开笔画（或五笔），回到键盘就打得出；升级到这一版后打开一次 App 也就有了。
- **JVM**：Rust `a_merged_dictionarys_words_come_after_the_dictionarys_with_a_split_alone`、`a_merged_dictionary_made_again_or_its_index_damaged_is_indexed_again`、`a_keyboard_whose_app_makes_the_indexes_only_opens_a_whole_one_that_fits`、`the_app_indexes_the_merged_words_for_the_input_methods_on_and_the_keyboard_types_them`、鸿蒙的页 `RestoresHarness/theBasesPageMakesADamagedFileAgain`、`an_index_that_cannot_be_made_costs_its_words_alone_and_is_tried_again_as_asked`；设备上不跑。

### TBL-129 [P2] [共用] 笔画：按分词，原来排第一的不被自己的三字词挤开
- **前提**：B0-笔画。词库里手动加「晚上喵」（读音 wan'shang'miao）。空框。
- **操作**：打「晚上」每个字的头两笔（中间按 **分词**），记下第一个候选；再按一次 **分词**。
- **预期**：第一个候选没变，「晚上喵」排在它后面。
- **JVM**：Rust `what_was_first_stays_so_as_a_split_is_pressed_before_the_users_longer_words`。

### TBL-130 [P2] [共用] 笔画：点回选好的词，在它上面屏蔽或删除，它不再排第一
- **前提**：B0-笔画。空框。
- **操作**：打「晚上回家」每个字的头两笔，点「晚上」；点编码行里的「晚上」，看候选；长按第一个候选选 **屏蔽**、确认；光标移到编码行末尾，再点回这个词。再照 TBL-66 让「日王」成为你的词，打「日王」和后面一个字的笔画，点「日王」，点编码行里的「日王」，长按它选 **删除**、确认；同样移到末尾、再点回来；候选里还有「日王」的，再选它一次，点编码行里的「日王」。最后到 **屏蔽的词** 里恢复「晚上」。
- **预期**：点回去时第一个是「晚上」（「日王」同样）；屏蔽后「晚上」当场从候选里消失，第一个是别的词；删除后「日王」当场不再排第一。移开再点回来，「晚上」仍不出现，「日王」仍不排第一；又选过一次的，点回来它又是第一个。
- **JVM**：Rust `a_piece_gone_back_to_and_blocked_or_deleted_leads_its_list_no_more`、`a_text_blocked_leads_the_list_of_no_piece_that_has_it`（同一个词选了两次）、`a_character_blocked_or_forgotten_leads_still_where_other_strokes_picked_it`（单字只管屏蔽、删除时的那几笔，用别的笔画选的照旧）。

### TBL-135 [P1] 五笔等码表用导入的字母布局打字
- **前提**：B0-五笔，再添加「仓颉」。空框。
- **操作**：看五笔的 **⋯ → 切键盘** 有哪几个。**外观 → 布局** 导入 `uat/fixtures/layouts/uat-qwerty-1.0.layout`，「现在就用在」只勾 **五笔**、确定。回到输入框用五笔打 `wqvb`，点「你好」；切到仓颉、英文各看一眼；切回五笔，打开 **⋯ → 切键盘**，点「全键盘」，再打开、点回「UAT 26 键」。在五笔的设置里看 **键盘**。最后删掉这个布局。
- **预期**：没有导入布局时 **切键盘** 里是 全键盘、18 键、14 键、九键。「现在就用在」每个码表一行。勾了以后卡片写「用在：五笔」，五笔的键盘换成导入的（a 打出「哈哈」），`wqvb` 出「你好」；仓颉、英文、拼音还是原来的。选「全键盘」当场换回，选回来又是导入的；设置里写的是同一个。删掉后换回全键盘，照常打字。
- **JVM**：`KeyboardPickerUatTest`、Rust `a_layout_is_drawn_in_every_slot_it_is_offered_for`（每个能选的地方，选了就画）；设备上手工。
- **iOS**：BarUatHarnessTests.testATablesKeyboardsAreTheUsersLayouts、Rust `a_layout_is_drawn_in_every_slot_the_page_offers`。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness/aCodeTableTypesOnALayoutImportedAndChosenForItAlone。

### TBL-141 [P1] 码表里在键上画笔画、声调筛候选，不会自己上屏
- **前提**：B0-五笔；**通用输入** 的 **在键上划** 选 **笔画/声调筛选**，筛选方式是笔画（默认）。
- **操作**：打 w q，从 y 往左下划一个多键高（撇）；按 ⌫；两指在字母键上左滑换成声调，再从 g 往右上划（ˊ）；按空格。打 k，马上在 h 上往下划（换回笔画后再做一次）。仓颉、自然码、二笔、五笔拼音各打一个字母，划一撇。五笔把 **打满码只有一个字时直接上屏** 开着、关着各做一次：打 a a a a（有重码），点声调或画笔画到一个都不剩，按空格，再打 n，再按 ⌫。
- **预期**：编码行多一个 `丿`，候选只剩第一个字撇起笔的，什么都没上屏；⌫ 撤回这一笔，候选回到原样，编码还在。声调的一划编码行多一个 `ˊ`，候选只剩有二声读音的字；空格上屏的是筛完的第一个。刚打一个字母马上划也是一笔，不打字母、不触发键的下滑。其他码表一样。一个都不剩时，空格和 n 都不上屏、也不打进编码，`aaaa` 和笔画、声调留着；⌫ 撤回最后一笔，候选回来，这时再打 n 才顶上第一个。
- **JVM**：Rust `strokes_and_tones_filter_every_tables_candidates_and_backspace_takes_the_last_first`、`space_and_the_key_past_a_full_code_put_in_the_first_left`、`nothing_left_stays_typed_until_the_filter_is_taken_back`、`the_next_code_commits_nothing_the_strokes_turned_away`、`the_next_code_commits_nothing_the_tone_turned_away`、typist `a_stroke_and_a_tone_filter_what_every_method_composes_and_write_nothing`；`ToneFilterUatTest.aTableDrawsStrokesAndTones`。
- **设备**：`uat/tools/uat.py` 跑五笔打 t 后画撇、换成声调画 ˊ、空格；其他码表看 JVM。
- **iOS、鸿蒙**：`testATableFiltersByStrokeAndTone`、`aTableFiltersByStrokeAndTone`。

### TBL-142 [P1] [共用] 码表按声调筛：字的常用读音哪个对上都留，打了拼音的照打的音
- **前提**：B0-五笔。
- **操作**：打 t a（「长」在里面），⌄ 展开，底栏换成 **调**，点 ˊ；⌫，点 ˇ；⌫，点 ˋ。换到五笔拼音，打 zhang，点 ˊ；⌫，点 ˇ。
- **预期**：「长」点 ˊ（cháng）、ˇ（zhǎng）都留，点 ˋ 不留。五笔拼音里打 zhang 出的「长」点 ˊ 不留，点 ˇ 留。
- **JVM**：Rust `a_character_goes_by_any_of_its_readings_a_neutral_one_by_every_tone_one_without_by_none`、`a_reading_typed_is_the_one_a_tone_is_of`、`each_way_reads_a_tables_words_by_character`。

### TBL-143 [P2] [共用] 笔画：声调能筛，画的线和笔画命令不筛
- **前提**：B0-笔画；**在键上划** 选 **笔画/声调筛选**。
- **操作**：点 丿，⌄ 展开，底栏点 ˊ；⌫；把一个键的上滑设成 **三声**，滑它。
- **预期**：底栏的声调筛候选，⌫ 先撤声调再删笔画；滑出的 ˇ 一样筛。键上照旧是笔画键自己的点按和滑动，不出轨迹。
- **JVM**：Rust `strokes_typed_are_filtered_by_tones_alone`、`strokes_are_drawn_in_every_chinese_input_method_but_the_one_that_types_them`。

### TBL-131 [P1] [共用] 二笔、仓颉的 `;`、`*` 键一直在
- **前提**：B0，添加二笔、仓颉；全键盘。
- **操作**：给别的键的上滑、角标留着默认的 `;`、`*`。切到二笔，看底部两行，打 `s`，点 `;`；切到仓颉打 `a`，点 `*`。
- **预期**：二笔有 `;` 键，仓颉有 `*` 键（以前角上滑得出就藏起来）；点了接着打编码，框里没有字。
- **JVM**：`TablesKeysUatTest.aTablesOwnMarkKeepsItsKeyWhateverASwipeTypes`；设备上不跑。

### TBL-460 [P1] [共用] 码表在一键多字母的键盘上：和 26 键分开学，新词两边都打得出，顶错退格不学
- **前提**：码表用 18 键、14 键、九键或自己分组的键盘；词频和前文照常。
- **操作**：14 键上打一串键，选靠后的一个，两次；再打同样的键；换 26 键打它的编码；换 18 键打。逐字打一个表里没有的词，换 26 键按组词规则打它。打满四码不选，接着打下一个字的键，顶上去的是错的，退格删掉。
- **预期**：14 键上它排第一，26 键和 18 键的顺序不变；九键和自己做的同样分组（abc def …）学的是同一份。逐字打过的词两种键盘都打得出。顶错马上删掉的不算用过，下次不往前排。
- **JVM**：Rust `what_is_picked_is_learned_under_the_keys_and_goes_first_there_alone`、`what_is_learned_on_one_keyboard_is_of_its_groups_alone`、`the_nine_keys_and_the_same_groups_of_a_layouts_own_read_one_record`、`a_word_typed_a_character_at_a_time_on_the_keys_is_typed_on_every_keyboard`、`a_word_the_table_has_typed_so_is_used_under_the_keys_against_what_they_list_first`、`a_wrong_word_a_next_key_topped_in_deleted_at_once_is_not_learned`；还没有选这种键盘的设置，设备上不跑。

### TBL-461 [P2] [共用] 拼音反查里删掉、撤销一个词以后，候选旁的编码还在
- **前提**：B0-五笔；全拼里打过「你好」以外的一个自己的词，比如「拟好」。
- **操作**：点 z，打 nihao，长按「拟好」选 **删除**，看候选；点提示条的 **撤销**，再看。
- **预期**：删掉后、撤销后，候选旁边都还写着五笔编码，编码栏还是反查的样子；不用重打。
- **JVM**：Rust `a_look_up_read_again_still_shows_the_codes`；设备上不跑。

### TBL-462 [P1] 五笔在 18 键、14 键、九键和自己分组的键盘上打字
- **前提**：B0-五笔（98），再添加「仓颉」；**外观 → 布局** 导入 `uat/fixtures/layouts/uat-k17-1.0.layout`，用在 **五笔**。空框，竖屏、横屏各一遍。
- **操作**：**⋯ → 切键盘** 依次选 18 键、14 键、九键、UAT 17 键；每次选完不点别的，先看键盘再点两次「拼」；每种都打「你好」（`wqvb`：每一码按它所在的键），看编码行、候选和候选旁的编码，按一次退格再补上，点「你好」。点编码行右边（九键在左列）的一个字母。九键打着编码时按 **重输**，再打一码按 1。点 **中/英** 打一个词再切回来。切到仓颉看一眼。
- **预期**：键盘当场换，⋯ 和五笔设置页的 **键盘** 写的是同一个。四个键打完不自己上屏，「你好」在前几个（九键上「这么」在前，它也是这四个键），旁边是完整编码；编码行是第一个候选的编码。点定的字母留下，接着列下一个键，退格先退回它。打着编码时 1 键写「万能」，按了代替任何一码。点「拼」它亮起来，再点一次灭；亮着时打的是拼音，1 键写「分词」。重输清掉编码。中/英来回后还是这块键盘；仓颉还是全键盘。键面开着字根时每个字母只写键名。
- **JVM**：`LetterBoardParityTest.theSharedLetterBoardSendsWhatTheAppsKeyboardsDo`、`KeyboardWindowTest.eachInputMethodShowsTheKeyboardChosenForIt`、`KeyboardPickerUatTest.eachInputMethodsKeyboardsPickedFromTheStatusArea`；Rust `every_press_sends_what_androids_does`。
- **iOS**：BoardsHarnessTests.testTableOnKeysOfSeveralLetters。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness/aCodeTableTypesOnKeysOfSeveralLetters。

### TBL-463 [P2] 二笔的 `;` 在 18 键、14 键、九键上有自己的键
- **前提**：添加「二笔」和「五笔」，两个的 **键盘** 都选 18 键（再各试 14 键、九键）。空框。
- **操作**：二笔打一码，按 `;`；看九键底排的 `;` `,` `.`；切到五笔看同一块键盘；切到拼音 18 键看一眼。
- **预期**：18 键、14 键上 `;` 在 L 右边，九键的三个在底排，按了进编码、不打出分号。五笔、拼音的同一块键盘上没有这些键，和以前一样。
- **JVM**：`LetterBoardParityTest.theSharedLetterBoardSendsWhatTheAppsKeyboardsDo`；Rust `every_press_sends_what_androids_does`。
- **iOS**：BoardsHarnessTests.testErbisMarksOnKeysOfSeveralLetters。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness/erbisMarksAreKeysOfTheirOwnWhereItsTableReadsThem。

### TBL-464 [P1] 五笔整句连打：断字、点一段改、分词、关掉
- **前提**：B0-五笔（86），空框，全键盘；**输入法 → 五笔** 打开 **整句连打**。再换 14 键来一遍。
- **操作**：打 `itdutkbyijgsknyetr`，不按空格，看编码行和候选；点编码行里的 `yijg`，从候选里选第二个；按空格。再打 `wqvb`，看 ⇧ 的位置，按 **分词**，再打 `gkih`，按空格。没在打字时点 ⇧。回设置关掉 **整句连打**，再打 `wqvb` 和一个五码的。
- **预期**：打满四码不自己上屏，编码行断成 `i tdut kb yijg skny et r`，第一个候选是「不知道啊就是可以用的」（14 键上不一定第一）。点一段时它亮起，候选只列这几个键的字词；选了只换这一段。空格上屏整句。打编码时 ⇧ 是「分词」，按了编码行里多一个 `'`；没在打字时是 ⇧，照旧大写；14 键上是「拼」的位置，没在打字时是「拼」。全键盘开着手写时 ⇧ 一直是 ⇧。关掉后和以前一样自动上屏、顶字，⇧ 不变成分词。
- **JVM**：`TablesKeysUatTest.wubiTypedInSentencesHasSeparatorInShiftsPlace`、`wubiTypedInSentencesHasSeparatorInTheLookUpKeysPlaceOnKeysOfSeveralLetters`；Rust `codes_typed_on_end_are_a_sentence_put_in_whole`、`a_parts_word_chosen_stays_whatever_is_typed_after`、`a_space_on_a_part_with_nothing_left_to_pick_lists_the_sentence_again`、`a_lookup_left_gives_a_sentence_all_of_its_keys`、`no_word_goes_over_a_cut`。
- **iOS**：BoardsHarnessTests.testWubiTypedInSentences。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness/wubiIsTypedInWholeSentences。

### TBL-465 [P1] [共用] 五笔整句连打：改过的记住，删掉整句就不算
- **前提**：同 TBL-464，学过的清空。
- **操作**：连打两个编码，把第二段换成候选里另一个，上屏；同样的再来一次，再打第三次；单独打第二个编码。另打一句，上屏后马上全部删掉，再打同一句。在密码框和无痕里各来一遍。
- **预期**：第三次不用改就是改过的；头一个词后面单独打第二个编码，也是它在最前。删掉的那句不算学过。密码框、无痕里打的不记。
- **JVM**：Rust `a_word_changed_in_a_sentence_goes_first_by_itself_and_one_picked_by_itself_first_in_a_sentence`、`a_sentence_deleted_leaves_the_record_as_before`、`a_field_that_learns_nothing_is_taught_nothing_by_a_sentence`；设备上不跑。

### TBL-466 [P1] [共用] 五笔整句连打：同样的 2～4 个字上屏两次成你的词，不从句子里切词
- **前提**：同 TBL-464，学过的清空；框里不记录习惯时另来一遍。
- **操作**：连打「汪」「小明」两个编码，空格上屏「汪小明」，清空，按组词规则打它的编码看候选；再打一遍、看一遍。换 98 版按 98 的编码打，换拼音打 wangxiaoming；连打「我找汪小明」看编码行。再打一个五个字以上的句子，中间夹着另一个新词，两遍；另分两次上屏「徐」「静」。打一遍新词马上删掉，再打一遍。关掉 **整句连打**，逐字打「徐」「静」，点 `，`。
- **预期**：第一次后没有「汪小明」，第二次后 86、98、拼音都打得出，句子里它是一段。长句中间的、分两次上屏的都不成词。删掉的那遍不算。关掉后逐字打的照旧一次就学（TBL-11）。密码框、无痕里打的不算；删除、屏蔽过的不再学回来。
- **JVM**：Rust `what_is_put_in_twice_whole_is_the_users_word_as_in_pinyin`、`what_is_deleted_or_typed_where_nothing_is_learned_is_no_time_it_was_put_in`、`nothing_is_cut_out_of_what_is_typed_code_by_code_either`、`a_word_put_in_twice_in_a_sentence_is_typed_by_its_code_in_both_versions_and_in_pinyin`、`turned_on_or_off_or_the_table_changed_in_a_run_nothing_of_it_is_learned`；设备上不跑。

### TBL-467 [P1] 五笔拼音整句连打：编码和拼音混着打，点一段两种都列，没打完的拼音，z
- **前提**：五笔拼音，空框，全键盘；**输入法 → 五笔拼音** 打开 **整句连打**，五笔的不开。再换 14 键、九键各来一遍。
- **操作**：打 `trwudzhongguoipnu`，看编码行和候选；点编码行里的 `zhongguo`，看候选；选「中国」，按空格。打 `trwuzho`，看编码行；接着打 `ngguo`。打 `wqzai`，看候选。单打 `wqvb`、`zhong`、`nihao`、`gzih`，每打一键看候选。打 `trwu`，按 **分词**，打 `a`，点 `a` 那段看候选。换到五笔打 `trwu` 再打 `ipnu`。
- **预期**：编码行断成 `trwu d zhongguo ipnu`，第一个是「我们在中国学习」（14 键上不一定第一）。点一段时候选只列这几个键的，五笔编码的在前，拼音的在后。没打完的 `zho` 自己是一段，不当成打错，也不自己上屏。`wqzai` 第一个是「你在」。单打一个编码、一个拼音时候选和关着 **整句连打** 时一样，`gzih` 的 `z` 照旧是万能键。`a` 那段里「工」和「阿」都有。打编码时 ⇧ 是「分词」；14 键、18 键、九键没有「拼」，那里一直是「分词」。五笔没开，照旧自动上屏。
- **JVM**：`TablesKeysUatTest.wubiPinyinTypedInSentencesHasSeparatorOnKeysOfSeveralLetters`；Rust `codes_and_pinyin_typed_on_end_are_one_sentence`、`one_code_or_pinyin_going_on_lists_what_it_lists_with_the_option_off`、`a_part_lists_its_words_by_the_code_and_by_pinyin`、`pinyin_not_done_at_the_end_is_a_part_of_its_own`、`a_z_pinyin_starts_with_is_a_letter_and_no_wildcard_past_one_code`、`wubi_and_wubi_pinyin_are_typed_in_sentences_each_by_its_own_switch`。
- **iOS**：BoardsHarnessTests.testWubiPinyinTypedInSentences。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness/wubiPinyinIsTypedInWholeSentences。

### TBL-468 [P1] [共用] 五笔拼音整句连打：句子里改选的拼音字记住
- **前提**：同 TBL-467，学过的清空。
- **操作**：打 `trwuzai`，把 `zai` 那段换成「再」，空格上屏；同样的再来一次，再打第三次；上屏「我们」以后单独打 `zai`。
- **预期**：第三次不用改就是「再」；「我们」后面单独打 `zai` 也是它在最前。
- **JVM**：Rust `a_word_picked_in_pinyin_is_learned_under_its_keys_and_read_by_them`；设备上不跑。

### TBL-469 [P1] 打开整句连打：不起作用的两项变灰，关掉就回来
- **前提**：**输入法 → 五笔**，**打满码只有一个字时直接上屏** 开，**再按接不上的键时顶第一个上屏** 关，**整句连打** 关。
- **操作**：打开 **整句连打**，不离开这一页，看上面两项，点它们；关掉 **整句连打**，再看。在五笔拼音页再来一遍。看仓颉、自然码、二笔的页。
- **预期**：一打开，两项就变灰，点了不动，下面写「开着整句连打时不起作用」（安卓、鸿蒙画成关，iPhone 照原来的开关）。关掉后马上能点，一开一关和原来一样，说明也换回来。五笔和五笔拼音互不影响。仓颉、自然码、二笔没有 **整句连打**，两项一直能点。
- **JVM**：`InputMethodSettingsScreenTest.wholeSentencesGreyWhatTheyTurnOffAtOnceAndGiveItBackAsStored`（Robolectric）；Rust `whole_sentences_turn_off_what_commits_by_itself_in_their_own_table_alone`。
- **iOS**：SettingValuesTests.testWholeSentencesTurnOffTheirOwnTablesCommits。
- **鸿蒙**：脚本在模拟器上跑（五笔那一页）；单元测试 Settings.test.ets 的 whole_sentences_turn_off_only_their_own_tables_rows。
