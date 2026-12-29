# 07 双拼

区域代号 `SP`。前提里的 **B0-双拼**：B0，然后在设置的 **输入法** 里添加"双拼"，在 **输入法 → 双拼** 里把 **方案** 选成"自然码"（新装默认是小鹤，见 SP-27；下面的用例按自然码的键写），回测试页点「普通文本」框，点地球键直到空格键上写着"双拼"。

### SP-01 [P0] [共用] 自然码方案打字
- **前提**：B0-双拼。
- **操作**：点 n i h k（自然码：ni = n i，hao = h k），点空格。
- **预期**：框里是「你好」。
- **JVM**：`OtherInputMethodsUatTest.shuangpinZiranma`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-02 [P1] [共用] 换成小鹤方案
- **前提**：B0-双拼，在双拼设置里 **方案** 选"小鹤"。
- **操作**：回测试页点 n i h c（小鹤：hao = h c），点空格。
- **预期**：框里是「你好」。
- **JVM**：`ShuangpinUatTest.xiaohe`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-03 [P1] 微软方案的分号是韵母键
- **前提**：B0-双拼，方案选"微软"。
- **操作**：看 l 右边；点 x，点 l 右边的 `;` 键（打字状态下作韵母 ing），看候选；删光，点 `;`；删光，点 n i，再点 `;`。
- **预期**：微软方案时 l 右边多一个 `;` 键；点它被当作韵母，候选里有「性」「星」等读 xing 的字，不打出分号。删光后在空框点 `;`，框里是全角「；」；点 n i 再点 `;`，第一候选（「你」这类）先上屏，后面跟「；」（`;` 不能作韵母的地方就是标点键，见 docs/pinyin.md「双拼」）。有 `;` 键时 A 和 L 与同排别的键一样宽，字在键中间（截图看）。（分体时的情形见 LS-29。）
- **JVM**：`GroupedKeyboardUatTest.microsoftsSemicolonKeyBesideL`（微软方案 l 右边有 ; 键，A、L、; 和 S 一样宽，点它送 ;，金图 shuangpin_microsoft）、`HostCasesUatTest.microsoftsSemicolonIsAFinal`（uatTest：x; 出性、星，空框「；」，ni; 先上第一候选再「；」）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testMicrosoftsSemicolon。

### SP-04 [P1] [共用] 零声母音节
- **前提**：B0-双拼（自然码）。
- **操作**：点 a j（自然码 an = a j），看候选。
- **预期**：候选里有「安」。
- **JVM**：`ShuangpinUatTest.aSyllableWithNoInitial`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-05 [P1] [共用] 不成音节的两个键按简拼读
- **前提**：B0-双拼（自然码）。
- **操作**：点 f x（自然码里 x 是 ie，f 后面接 ie 不成音节）；点 ⌫ 删光，再点 v g。
- **预期**：f x 的拼音行是 `f x`，候选第一页有「发现」或「方向」；v g 读成音节 zheng（连起来成音节，不按简拼读），见 docs/pinyin.md「双拼」。
- **JVM**：`ShuangpinUatTest.twoKeysNoSyllableAreInitials`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-07 [P1] [共用] 全拼里成的词，双拼里也打得出，顺序各学各的
<!-- learning: U-104 D32 -->
- **前提**：B0-双拼（自然码）。先切回拼音，按 PY-34 让「汪小明」成为你的词。
- **操作**：切到双拼，点 w h x c m y（自然码：wang=wh xiao=xc ming=my）。
- **预期**：第一个是「王小明」，「汪小明」紧跟其后（双拼里还没用过，按"你的词"排在没用过的词库词前面；全拼里学到的第一个不带到双拼）。
- **JVM**：`ShuangpinUatTest.aWordMadeInFullPinyinTypesInShuangpinItsOrderItsOwn`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-09 [P1] 每种键盘都能滑：双拼、五笔、拼音的九键
- **前提**：B0-设置，在 **通用输入** 的 **在键上划** 里选 **滑行输入**（默认关）；在 **输入法** 里添加"双拼""五笔"，在 **输入法 → 拼音** 里把 **键盘** 选成「九键」；回测试页点「普通文本」框。
- **操作**：
  1. 点地球键切到双拼（自然码）：手指按在 n 上，不抬手依次划过 i、h、k，在 k 上抬起；看候选，删光。
  2. 切到五笔：手指按在 w 上，不抬手依次划过 q、i、y，在 y 上抬起；看候选，删光。
  3. 切到拼音（九键）：手指按在 6 键上，不抬手依次划过 4、2、6（ni 的 6-4，hao 的 4-2-6，同一个键上连着的字母不用离开），在 6 上抬起；看候选。
- **预期**：每种键盘划的时候都画出手指走过的线。1. 双拼：拼音是 `ni hao`，候选里有「你好」。2. 五笔：编码像敲出来的 `wqiy` 一样，候选第一个是「你」。3. 九键：拼音行里是按字母读出的拼音（例如 `ni hao`），不会再被读成同一串数字的其他拼音；候选里有「你好」。
- **JVM**：`ShuangpinUatTest.everyKeyboardGlides`（三种键盘滑出的编码和候选，真数据）、`GlideUatTest.shuangpinWubiAndTheNineKeysGlidesAreDrawn`（三种键盘划的时候画出线，Roborazzi 金图）；设备上不跑。

### SP-13b [P1] [共用] 双拼里完整打过两次的词，打一半时排到第三
<!-- learning: U-20 D32 -->
- **前提**：B0-双拼（自然码）。点 f g h，看前五个里没有「奉化」，点 ⌫ 删光。
- **操作**：打「他」，点 f g h w 选「奉化」，点 **。**；再做一次；打「他」，点 f g h。
- **预期**：「奉化」在前三。
- **JVM**：`ShuangpinUatTest.aWordTypedTwiceInFullGoesThirdUnderAPartWithinItsKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-13c [P1] [共用] 全拼里完整打过的词不带到双拼
<!-- learning: U-20 D32 -->
- **前提**：B0-双拼（自然码）。
- **操作**：切到拼音（全拼），打「他」，点 f e n g h u a 选「奉化」，点 **。**；再做一次；切回双拼，打「他」，点 f g h。
- **预期**：前五个里没有「奉化」。
- **JVM**：`ShuangpinUatTest.aWordTypedTwiceInFullGoesThirdUnderAPartWithinItsKeyboard`（后半）（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-30 [P1] 第一个字打全，后面的字只打声母
- **前提**：B0-双拼（自然码）。
- **操作**：（没打过这两个词）点 u f m u h（自然码：shen = u f，然后 m、sh、h 各一个键），翻看候选；删光。点 u f m e u i h b（全码），选「什么时候」，清空输入框。再点 u f m u h，看第一个候选；长按它，选 **为什么排在这**，看写的原因，关掉；点它。清空，点 y i v z（yi，然后 zh、z），翻看候选；删光，点 y i v i z l 选「一直在」，清空，再点 y i v z。
- **预期**：没打过时 u f m u h 的候选里没有「什么时候」、y i v z 里没有「一直在」（只打声母只出打过的词，见 docs/pinyin.md「双拼」）。全码打过一次以后，u f m u h 的第一个候选是「什么时候」，**为什么排在这** 里写着「你打过的词，按声母读出」，点了框里是「什么时候」（m u、u h 连起来也是音节 mu、shang，每个键还能单独当声母；这串键读不成整音节，打过的词排第一）；y i v z 的候选栏或展开后的第一页有「一直在」（词库里没有「一直在」这个词，按「一直」「在」读，不按打过的词排）。
- **JVM**：`ShuangpinUatTest.aWordTypedWithItsFirstSyllableWholeAndTheRestByInitials`（:lib:ime-eval:uatTest，真数据）；设备上留作冒烟（看胶水；脚本不长按，候选的长按菜单 dump 看不见）。

### SP-31 [P1] [共用] 两个键成音节的仍先按音节读，打全码的首选不变错
- **前提**：B0-双拼（自然码）。
- **操作**：点 x m，看拼音行和第一个候选；删光，点 v g，看拼音行。
- **预期**：x m 的拼音行是 `xian`，第一个候选是「先」；v g 的拼音行是 `zheng`。另在真数据上：聊天句子集用各方案全码打，在全键盘、18 键、14 键（微软没有）、九键上（乱序17 只有自己的键盘），带 3000 个打过的词，读中间简拼不让不读时对的第一个候选变错，每种方案的每种键盘至多 1 句的第一个候选变；每个音节的两个键（app 的五种方案，和 0.5 去掉的紫光、智能ABC、国标），第一个候选不变，第一页原有的候选被挤开的不超过 1%；在学习开着的输入会话里（打过的词按习惯排），每个音节的两个键和 150 句聊天句子逐键打，第一个候选也和不读中间简拼时一样。
- **JVM**：`ShuangpinUatTest.twoKeysThatMakeASyllableStayThatSyllableFirst`（:lib:ime-eval:uatTest，真数据）、youmo-eval 的 `sp-abbreviations`（真数据，uatTest 前跑）；设备上不跑。

### SP-32 [P2] [共用] 全打声母
- **前提**：B0-双拼（自然码）。
- **操作**：（没打过「什么时候」）点 u m u h（sh、m、sh、h），翻完候选；删光，点 u f m e u i h b 选「什么时候」，清空，再点 u m u h，看第一个候选。
- **预期**：没打过时候选里没有「什么时候」；全码打过一次以后第一个是它（开头的 u 只能当声母，这串键读不成整音节）。
- **JVM**：`ShuangpinUatTest.aWordTypedByItsInitialsOnly`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-33 [P1] [共用] 只打声母时选按音节读的，在这串键下学
- **前提**：B0-双拼（自然码）。
- **操作**：先点 u f m e u i h b（全码）选「什么时候」，清空。点 u f m u h，看前两个候选，记下第二个（按音节读的第一个）；点它，清空；再做一次；点 u f m u h，看第一个候选；删光，点 u m u h。
- **预期**：第一次「什么时候」第一，按音节读的第一个排第二；选过它两次以后，u f m u h 下它回到第一（不想要只打声母的词排第一时这样撤掉）；u m u h（另一串键）下「什么时候」仍是第一。
- **JVM**：`ShuangpinUatTest.aWordTypedPartlyByInitialsIsLearnedUnderThoseKeys`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-34 [P1] [共用] 两个键成音节的码，学过的词按单个声母排第二
- **前提**：B0-双拼（自然码）。
- **操作**：点 x m，记下候选第一页；删光，点 x w m m（xia mian），点「下面」；再做一次；删光，点 x m，看候选第一页；删光，点 x ' m（中间是分隔键）。
- **预期**：x m 的第一个仍是「先」（x m 是音节 xian，按音节读的第一个不变，见 docs/pinyin.md「双拼」），「下面」排第二；x ' m 下「下面」第一。
- **JVM**：`ShuangpinUatTest.aWordUsedInFullGoesSecondUnderAPairItsInitialsSpell`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-35 [P2] [共用] 两个键成音节的码，手动加的词按单个声母排第二
- **前提**：B0-双拼（自然码）。
- **操作**：点 x m，记下候选第一页；删光，在用户词库里手动加「小明」（xiao ming）；点 x m，看候选第一页；删光，点 x c m y；删光，点 x ' m。
- **预期**：x m 的第一个和加词之前一样，「小明」第二；x c m y 第一个是「小明」；x ' m 第一个是「小明」。
- **JVM**：`ShuangpinUatTest.aWordAddedByHandGoesSecondUnderAPairItsInitialsSpell`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-36 [P2] [共用] 两个键成音节的码下，在这串键上置顶、选过的按声母读的词照样排上来
- **前提**：B0-双拼（自然码）。
- **操作**：（没打过「可以」）点 k y（kuai），翻完候选；删光，点 k e y i（全码）选「可以」，清空。点 k y，看「可以」排第几，长按 → 固定到第一个；删光，再点 k y。另起（清掉学到的）：点 k e y i 选「可以」，清空；点 k y 选「可以」，删光，点 k y 看「可以」排第几；再选一次「可以」，删光再点 k y。
- **预期**：没打过时 k y 的候选里没有「可以」；全码打过一次以后它第二（k、y 各按声母读，排在按 kuai 读的第一个后面）。固定以后 k y 第一个是「可以」；选过一次仍第二，选过两次第一。
- **JVM**：`ShuangpinUatTest.whatIsPinnedOrPickedUnderACodeReadWholeIsRankedThere`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-38 [P1] [共用] 双拼小鹤：按偏的键按落点读
- **前提**：B0-双拼，方案换成小鹤（SP-02）。
- **操作**：点 `t`，再点 `q` 靠下边缘（靠 `a`），看候选，删光；点 `t`，再点 `s` 靠左边缘（靠 `a`），看候选，删光；同样两串键都点在正中各打一遍。
- **预期**：`t q`（tiu 拼不成）首选「他」；`t s`（原样是 tong，也合法）候选里有「他」，点得越靠 `a` 越靠前；两串点在正中时，`t q` 不出 ta 的读法，`t s` 的首选和关掉 **纠错** 里的 **错拼和按偏的键** 时一样。
- **JVM**：Rust `shuangpin_reads_two_keys_with_one_slipped_where_tapped`、`each_shuangpin_scheme_reads_the_key_tapped_towards`（小鹤、自然码、微软）、`a_slip_costs_by_how_far_the_tap_is_from_the_key_meant`；设备上不跑。

### SP-39 [P1] [共用] 双拼自然码：按偏的键按落点读
- **前提**：B0-双拼（自然码）。
- **操作**：点 `t`，再点 `q` 靠下边缘（靠 `a`），看候选，删光；点 `t`，再点 `s` 靠左边缘（靠 `a`），看候选，删光；同样两串键都点在正中各打一遍。
- **预期**：`t q`（tiu 拼不成）首选「他」；`t s`（原样是 tong，也合法）候选里有「他」，点得越靠 `a` 越靠前；两串点在正中时，`t q` 不出 ta 的读法，`t s` 的首选和关掉 **纠错** 里的 **错拼和按偏的键** 时一样。
- **JVM**：Rust `each_shuangpin_scheme_reads_the_key_tapped_towards`（小鹤、自然码、微软）、`a_slip_costs_by_how_far_the_tap_is_from_the_key_meant`；设备上不跑。

### SP-40 [P1] [共用] 双拼微软：按偏的键按落点读
- **前提**：B0-双拼，方案换成微软。
- **操作**：点 `t`，再点 `q` 靠下边缘（靠 `a`），看候选，删光；点 `t`，再点 `s` 靠左边缘（靠 `a`），看候选，删光；同样两串键都点在正中各打一遍。
- **预期**：`t q`（tiu 拼不成）首选「他」；`t s`（原样是 tong，也合法）候选里有「他」，点得越靠 `a` 越靠前；两串点在正中时，`t q` 不出 ta 的读法，`t s` 的首选和关掉 **纠错** 里的 **错拼和按偏的键** 时一样。
- **JVM**：Rust `each_shuangpin_scheme_reads_the_key_tapped_towards`（小鹤、自然码、微软）、`a_slip_costs_by_how_far_the_tap_is_from_the_key_meant`；设备上不跑。
  微软的 `;` 是韵母键：`l` 点在靠 `;` 的边上，可以读成 `;`；在音节开头想按 `l` 却按到 `;` 时 `;` 照旧上屏成标点（已知限制）。

### SP-41 [P1] [共用] 双拼的中间简拼和按偏的键一起：只打声母的读法只看打没打过，不看点在哪
- **前提**：B0-双拼（自然码），**纠错** 里的 **错拼和按偏的键** 开着，没打过「什么时候」。
- **操作**：每个键点在正中打 u f m u h，看第一页；删光，再打一遍，其中 `m` 点在靠 `n` 的边上；删光，全码打一次「什么时候」（u f m e u i h b）并选上；再照前两种点法各打一遍 u f m u h。
- **预期**：没打过时两种点法都没有「什么时候」；打过以后，m 点在正中时它排第一，点在靠 n 的边上时第一页有它。相邻两个声母点在正中时不读成一个按偏的音节；按偏的键读出来的不限于打过的词（t 后面的 q 点在靠 a 的边上，没打过任何词也出「他」）。只打声母的读法和按偏的读法谁在前按各自的分数排，不另外保证。
- **JVM**：`ShuangpinUatTest.initialsInTheMiddleReadTheWordsTypedWhereverTapped`（:lib:ime-eval:uatTest，真数据）、Rust `consonants_alone_read_as_typed_where_tapped_in_the_middle`；设备上不跑。

### SP-42 [P1] [共用] 编码行显示纠正后的拼写
- **前提**：B0-双拼（小鹤）。
- **操作**：点 `t`，再点 `q` 靠下边缘（靠 `a`），看编码行；到 **外观 → 大小与样式 → 编码行** 选「输入框里（实验性）」，回来再打一遍，看输入框。
- **预期**：两次都显示 `ta`（纠正后的拼音），不是 `tiu` 或原键。
- **JVM**：`EngineCasesUatTest.shuangpinsSlipIsShownAndLearnedAsTheKeysMeant`；设备上不跑。

### SP-43 [P1] [共用] 手动加的词不用先打，只打声母就有
- **前提**：B0-双拼（自然码）。
- **操作**：点 x m y（x，然后 ming），翻完候选；删光，在用户词库里手动加「小明」（xiao ming）；点 x m y，看候选。
- **预期**：加之前候选里没有「小明」；加了以后它第二（x m y 也读得成 xian 加 y 开头，按音节读的第一个不变；你的词一直算打过的，不看 30 个打字日）。
- **JVM**：`ShuangpinUatTest.aWordAddedByHandIsReadByAKeyAloneAtOnce`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-44 [P1] [共用] 30 个打字日没再打的词，不再按单个声母读
- **前提**：B0-双拼（自然码）。
- **操作**：全码打一次「什么时候」（u f m e u i h b）；点 u f m u h 看候选。之后 30 个不同的日子各打一点别的字，再点 u f m u h；再用全码打一次「什么时候」，再点 u f m u h。
- **预期**：打过以后 u f m u h 有「什么时候」；30 个打字日没再打，没有了（按音节读的候选不变）；全码再打一次又有。在 u f m u h 下选它也算打了一次，30 个打字日从那天重新算。手动加的词、固定着的词（在哪串键下固定的都算）不受这个期限影响，取消固定以后和别的词一样。
- **JVM**：`EngineCasesUatTest.aWordNotTypedForThirtyTypingDaysIsReadByWholeSyllablesOnly`；设备上不跑。

### SP-45 [P2] [共用] 合并、导入的词库里的词，打过或选定了才按单个声母读
- **前提**：B0-双拼（自然码），合并了一个词库、导入了一个词库。
- **操作**：用「第一个字只打声母」的打法打一个只在合并词库（或导入词库）里的词；用全码打出它并选上；再用同样的打法打。
- **预期**：没打过时不出；全码选过以后出。全码下这些词照常出。
- **JVM**：`EngineCasesUatTest.aKeyReadAloneReadsNoImportedWordNeverTyped`；设备上不跑。

### SP-46 [P1] [共用] 关着「用我的输入习惯」时没有只打声母的读法
- **前提**：B0-双拼（自然码），全码打过「什么时候」。
- **操作**：点 u f m u h 看候选；清空，在学习设置里关掉「用我的输入习惯」，点 u f m u h；点 u f m e u i h b；打开「用我的输入习惯」，点 u f m u h。到 **输入法 → 双拼** 把 **键盘** 依次换成「18 键」「14 键」「九键」（只改键盘，不重置：全码打过的「什么时候」各键盘共用），回测试页按 u f m u h 等所在的键各照做一遍。
- **预期**：开着时第一个是「什么时候」；关着时没有（按音节读），全码照常第一个是「什么时候」；再打开又是第一。四种键盘一样。
- **JVM**：`ShuangpinUatTest.withTheHabitsOffNoKeyIsReadAlone`、`ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-47 [P1] 双拼小鹤：照真坐标点在键边上，按偏的键读出；点在正中不读
- **前提**：B0-双拼，方案换成小鹤（SP-02）。
- **操作**：点 `t`，再点 `q` 的右下角（键宽 85%、键高 95% 处，靠 `a`：`a` 的中间在 `q` 右边缘的正下方），看编码行和候选，删光；两个键都点在正中再打一遍，看编码行。
- **预期**：第一次编码行是 `ta`、首选「他」（tiu 拼不成，`q` 读成 `a`）；第二次编码行是 `t q`（两个声母），不是 `ta`。

## 18 键和九键双拼

前提 **B0-18键** / **B0-九键双拼**：B0，在 **输入法** 里添加"双拼"，在 **输入法 → 双拼** 里把 **键盘** 选成「18 键」/「九键」，回测试页点「普通文本」框，换到双拼（README「基线状态」）。下面「点 WE」指点键面是 WE 的那个键；18 键是 `Q WE RT Y U IO P` / `A SD FG H JK L` / `Z XC V BN M`（微软是 L;）。

### SP-14 [P0] 18 键用小鹤打整句，音节条
- **前提**：B0-18键，**方案** 改成"小鹤"。
- **操作**：先看键盘；点 WE IO（wo），看编码行右边；接着点 M FG JK BN RT M Q U IO IO FG JK（小鹤：wo mf jb tm qu ii fj），看候选，选「我们今天去吃饭」。
- **预期**：键盘是上面那样三行，键面大写，没有中/英、没有 ⇧。点 WE IO 后编码行右边有音节条，其中有 wo。整句打完，第一页有「我们今天去吃饭」，选了框里就是它，没有私用区的字符。
- **JVM**：`ShuangpinUatTest.theEighteenKeysInXiaoheTypeASentenceAndOfferTheSyllables`（音节条有 wo，整句在第一页、上屏无私用区字符）、`ShuangpinKeysUatTest.theEighteenKeysAreThreeRowsOfCapitalsAndTheCodeRowOffersTheSyllables`（三行大写键面、无中/英和 ⇧，编码行右边音节条有 wo，金图）；设备上不跑。

### SP-15 [P0] 九键双拼用自然码打整句，左列
- **前提**：B0-九键双拼（自然码）。
- **操作**：先看键盘；点 9 6（wo），看左边那一列；接着点 6 3 5 6 8 6 7 8 4 4 3 5（自然码：wo mf jn tm qu ii fj），看候选，选「我们今天去吃饭」。
- **预期**：九宫格，2 键到 9 键是 ABC…WXYZ，5 键只有 JKL（每个方案都一样；微软的 `;` 在 1 键上，打字时 1 键键面是「分词;」，角标仍是 `1`，见 SP-24），没有中/英键，编码行上没有音节条。点 9 6 后左边那一列列出音节，其中有 wo。第一页有「我们今天去吃饭」，选了框里就是它，没有私用区字符（键盘内部的码）。
- **JVM**：`ShuangpinUatTest.theNineKeysInZiranmaTypeASentenceAndOfferTheSyllables`（音节有 wo，整句在第一页、上屏无私用区字符）、`ShuangpinKeysUatTest.theNineKeysHaveThePhonesLettersAndTheColumnOffersTheSyllables`（ABC…WXYZ、JKL，无中/英，左列列出 wo、编码行无音节条，金图）；设备上不跑。

### SP-16 [P1] 微软 18 键的 L; 键
- **前提**：B0-18键，**方案** 改成"微软"。
- **操作**：看 L 那个键；点 M L;（微软：ming = m ;），看候选；清空，点 L; WE（le），看候选。
- **预期**：键面写着 L 和 `;`（中文里可以是「；」），18 键上没有单独的分号键。M L; 的第一页有「明」或「名」；L; WE 的第一页有「了」。
- **JVM**：`ShuangpinUatTest.microsoftsIngIsTheLSemicolonKey`（m; 有明/名，le 有了）、`ShuangpinKeysUatTest.theEighteenKeysHaveLAndSemicolonOnOneKeyAndNoSemicolonKey`（键面 L;，没有单独的分号键）；设备上不跑。

### SP-17 [P1] [共用] 18 键和全键盘双拼分开学
<!-- learning: spk: 和 sp: 各学各的；你的词共用 -->
- **前提**：B0-18键（自然码）。
- **操作**：点 U IO（shi），选第一个以外的一个字 W，点 **。**；再来一次；第三次点 U IO 看候选；回 **输入法 → 双拼** 把 **键盘** 改成「全键盘」，回测试页点 u i 看候选。
- **预期**：18 键上第三次时 W 是首选；全键盘上 u i 的首选不是 W（没学之前的首选）。
- **JVM**：`ShuangpinUatTest.theEighteenKeysLearnApartFromTheFullKeyboard`（18 键学到的首选，全键盘 ui 首选不变）；设备上不跑。

### SP-18 [P1] [共用] 18 键打字中回车、换走，上屏的是编码行上的读音
- **前提**：B0-18键。
- **操作**：点 XC IO，看编码行，点回车；清空框，点 BN IO H，看编码行，点 🌐。
- **预期**：两次框里都是当时编码行上的读音（字母，去掉空格和 `'`），没有私用区的字符。18 键上每个键都读得出音节，所以这条只查读音上屏、不漏码；读不出时按每键第一个字母上屏由 JVM 测。
- **JVM**：`ShuangpinUatTest.enterOrASwitchCommitsTheReadingShownInLetters`（回车、换走都上屏编码行读音的字母，真数据）；设备上不跑。

### SP-19 [P1] 已学条目里的双拼 18 键
- **前提**：B0-18键（自然码）。点 U IO，长按第五个候选选 **固定首位**。
- **操作**：打开 **用户词库** 的"固定的词"。再到 **输入法 → 双拼** 把 **键盘** 改成「全键盘」，回测试页换到双拼打 u i，长按第五个候选选 **固定首位**，再看"固定的词"。再把 **键盘** 改成「九键」，打 8 4（自然码 u i），长按第五个候选选 **固定首位**，再看"固定的词"。
- **预期**：18 键那一条写着「双拼 18 键 · 自然码」，按键显示成 `u io`，不是看不见或看不懂的字符；全键盘那一条写着「双拼 · 自然码」；九键那一条写着「双拼九键 · 自然码」，按键显示成九键上的字母（`tuv ghi`）。
- **JVM**：`WordsUatTest.pinsOnTheEighteenKeysAndTheFullListedUnderTheirKinds`（:lib:ime-eval:uatTest，真数据：18 键 U IO 和全键盘 u i 各固定一个，记成各自键盘和自然码的码）、`WordsPagesUatTest.aPinOnTheEighteenKeysSaysSoWithItsSchemeAndLetters`（"固定的词"里写「双拼 18 键 · 自然码」按键 `u io`，和「双拼 · 自然码」）、`LearnedItemsFragmentTest.eachKeyboardsKindIsNamed`、`.aGroupedKeyboardsKeysAreShownAsTheirLetters`（双拼九键的条目标「双拼九键」，按键是九键上的字母）；设备上不跑。

### SP-20 [P1] 18 键没有中/英，用 🌐 到英文再回来
- **前提**：B0-18键。
- **操作**：看底排；一直点 🌐 直到英文，看键盘和底排；再一直点 🌐 直到回到双拼。
- **预期**：18 键底排没有中/英；英文是全键盘，底排也没有中/英；回到双拼时又是 18 键。
- **JVM**：`GroupedKeyboardUatTest.theGlobeGoesToTheEnglishKeyboardAndBack`（18 键没有中/英，🌐 到英文全键盘、回来又是 18 键）、`GroupedKeyboardTest.theBottomRowHasNoChineseEnglishKeyAndTheLanguageSwitchFollowsItsSetting`；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testEighteenKeysAndEnglish。

### SP-21 [P1] 网址、邮箱框里的 18 键和九键双拼
- **前提**：B0-18键。
- **操作**：打开测试页的「网址」框，换到双拼，点 BN IO，点 **.com**；打开「邮箱」框，点 BN IO，点 **@**。再把 **键盘** 改成「九键」，在「网址」框点 6 4，看左列；点空格上屏，再点左列的 **.com**。
- **预期**：18 键框里是字母加 `.com` / `@`。九键双拼打字时左列是音节（有 ni），上屏后左列换成地址键，点 .com 后框里是上屏的字加 `.com`。都没有私用区字符。18 键底排没有中/英，空格至少占键盘宽的 15%（`button_space` 节点的宽度除以 `keyboard_view` 的宽度）。
- **JVM**：`GroupedKeyboard18Test.theSpaceIsAtLeast15PercentOfTheRowInEveryField`、`GroupedKeyboardUatTest.theEighteenAndNineKeysInAnAddressField`、`KeyboardHalvesUatTest.inAnAddressFieldShuangpinsGroupedKeysGoInAsLettersOrTheWordTyped`（18 键网址/邮箱框无中/英、BN IO 发两个键、.com/@ 原样进框；九键双拼打字时左列有 ni 无 .com，上屏后有 .com、点了框里是字加 .com，无私用区字符（键盘半边）；引擎把 18 键读成字母、九键双拼 ni 上屏汉字（引擎半边））；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testShuangpinsBoardsInAnAddress。

### SP-22 [P1] 九键双拼的 1 键
- **前提**：B0-九键双拼。
- **操作**：点 6 4，点 1，点 4 3，看编码行；清空；什么都没打时点 1。
- **预期**：打字时 1 分开两个音节，编码行里有 `'`；没打字时 1 打出标点（框里多了一个标点符号）。
- **JVM**：`ShuangpinUatTest.onTheNineKeysOneSeparatesTheSyllablesWhileTyping`（打字时编码行有 '）、`ShuangpinKeysUatTest.theNineKeysOneIsPunctuationWithNothingTypedTheSeparatorWhileTyping`（没打字时 1 上屏「，」，打字时送分隔符）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testShuangpinsNineKeysOne。

### SP-23 [P1] [共用] 微软 18 键长按 L; 选 ;，点声母定下声母
- **前提**：B0-18键，**方案** 改成"微软"。
- **操作**：点 BN IO，长按 L; 选「；」（开着中文标点，长按里的 ; 显示成「；」）；清空框，点 XC IO，在音节条上点 `c`，看候选。
- **预期**：第一次框里是「你」之类的字加「；」，不是 `ni；`。第二次候选都是以 c 开头的音节（词、次、错…），没有「西」，音节条上是 ci、cuo 这类。
- **JVM**：`ShuangpinUatTest.microsoftsScreenSemicolonIsAMarkAndAnInitialTakenKeepsItsSyllables`（你；不是 ni；，点 c 后候选没有西、前几个候选读 ci/cuo（词、次、错）、音节条全是 c 开头）；设备上不跑。

### SP-24 [P1] 九键双拼的长按、按键字符和 123
- **前提**：B0-九键双拼，**方案** 改成"微软"；在 **按键 → 按键字符和快捷键 → 九键** 里把 2 键的符号改成只有 `~`（拼音、双拼、英文的九键共用这一份）。
- **操作**：回测试页点「普通文本」框，长按 5（JKL）看弹出的一行；长按 2 看上面的符号；清空，点 6 键，量编码行，看编码行上有没有音节条；点 **123**，点音节条上的第一个音节；点 **返回** 回来，清空，换到拼音（全键盘）打 ni，量编码行。
- **预期**：5 键只有 JKL，弹出的一行是 J K L、5、j k l 和 5 键的符号，没有「；」「：」；微软的 `;`（ing）在 1 键上，打字时 1 键键面是「分词;」（角标仍是 `1`），打字时声母后面按 1 是 ing（前面拼不成 ing 时不算：4 键（GHI）后、点了 g / h / ch 后按 1，和其他方案一样是分开）；2 键的符号是改过的 `~`（显示成中文标点的「～」，点它打出的也是），和拼音的九键一样。九键双拼的编码行 32dp；字母页上音节在左边那一列，编码行上没有音节条；打字中点 123，编码行上有音节条，点一个音节拼音行就跟着改。拼音全键盘的编码行 18dp。
- **JVM**：`GroupedKeyboardUatTest.nineKeyShuangpinsLongPressesCodeRowAndTheNumbersStrip`、`GroupedKeyboardUatTest.aNineKeyAtTheRightReachesItsLastLetterOnScreen`（右边的键长按，往右滑到屏幕边能选到最后一个字母）、`KeyboardHalvesUatTest.aSyllableTakenOnTheNumbersPageGoesIntoTheCode`（长按 5 有 J K L，没有 `;` `:`；2 键改成 ~ 后长按有「～」、点了发 ~（拼音的九键同）；编码行 32dp，字母页音节在左列不在编码行，123 页有音节条、点了发音节键；拼音全键盘 18dp（键盘半边）；123 页选的音节进编码行（引擎半边）；~ 变成全角「～」是 fcitx 中文标点的，JVM 只断言发出 ~）；设备上不跑。

### SP-25 [P1] [共用] 双拼划一竖筛候选，接着打字笔画就没了
- **前提**：B0-双拼，另外在 **通用输入** 的 **在键上划** 里选 **笔画/声调筛选**。
- **操作**：打 xi，看首选；在键盘上划一竖，看编码行和候选；再点 u。
- **预期**：首选「系」。划一竖后编码行是 `xi 丨`，首选「吸」，「曦」在第一页，「系」「西」不见了。点 u 后编码行是 `xi u`，笔画没了，u 照常是下一个字的声母 sh（候选里有「系数」）。18 键、九键双拼上一样（这里只在全键盘上测；18 键、九键双拼打 xi 的键码再划一竖由 JVM 测，候选顺序不比；分组键盘上发笔画见 KB-42）。
- **JVM**：`StrokeFilterUatTest.shuangpinXiThenADownStroke`（uatTest，真数据，自然码）、`StrokeFilterUatTest.shuangpinXiOnTheGroupedKeysThenADownStroke`（18 键、九键双拼：吸、曦在，系、西不在）；设备上不跑。

### SP-37 [P1] [共用] 双拼画一笔后，首选后面跟两个单字
- **前提**：B0-双拼（自然码），另外笔画筛选；**首页至少几个单字** 是 2（默认）。
- **操作**：打 keyi（自然码的 ke、yi），划一横，看前几个候选。
- **预期**：同 PY-135：首选不动，紧跟着两个一横起笔的单字，挪走的词按原来的次序在它们后面。
- **JVM**：`StrokeFilterUatTest.keyiThenAHengPutsTwoCharactersAloneRightAfterTheFirst`（双拼那一行）；设备上不跑。

### SP-26 [P1] 双拼 14 键；微软没有
- **前提**：B0-18键，**键盘** 改成「14 键」。
- **操作**：看键盘；点 BN 键，量编码行；打 ni hao（自然码 n i h k：点 BN UI GH JK）看候选。然后把 **方案** 改成"微软"，不收起键盘，看键盘和 **输入法 → 双拼 → 键盘**；再把方案改回自然码。
- **预期**：三行键：`QW ER TY UI OP` / `AS DF GH JK L` / `分词 ZX CV BN M ⌫`（和拼音 14 键同一套分组），编码行 32dp，右边有音节条，候选第一页有「你好」。方案一改成微软，键盘马上换成 18 键（微软的 ; 是韵母，14 键上没有；离 14 键最近的是 18 键），**键盘** 的选项里没有「14 键」，选中的是「18 键」，设置也存成 18 键；换回自然码仍是 18 键。
- **JVM**：`ImKeyboardsUatTest.shuangpinsFourteenKeysSendTheirOwnCodesAndAreNoneUnderMicrosoft`（键面是 G14 的分组，BN 发双拼 14 键自己的码，编码行 32dp；真的换方案（EngineBridge.configure）后是 18 键、设置存成 18 键；图）、`InputMethodSettingsScreenTest.theFourteenKeysUnderMicrosoftShowAsTheEighteen`（设置页的 **键盘** 选中的是「18 键」）、`ImKeyboardsTest`（ime-core：只有微软没有 14 键，退到 18 键）；准确率见 dev/m2/i1-report.md（ime-eval `shuangpin --keys 14`）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testShuangpinOnFourteenKeys。

### SP-27 [P0] 新装的双拼方案是小鹤，选项是自带的五种
- **前提**：B0（刚重置，没改过双拼的设置），在 **输入法** 里添加"双拼"。
- **操作**：打开 **输入法 → 双拼**，看 **方案** 和它的选项；回测试页点「普通文本」框，换到双拼，点 n i h c（小鹤：hao = h c），点空格；重启手机后再看 **方案**。
- **预期**：**方案** 是"小鹤"，选项是自然码、微软、小鹤、首道、乱序17（自己加的才接在后面）；框里是「你好」；键盘上方没有提示；重启后仍是小鹤。
- **JVM**：`KotlinHostSchemeTest.aNewInstallsShuangpinIsXiaohe`（新装第一次启动是小鹤，即选项的默认值，不写配置、不提示，重启后仍是小鹤）、`SchemeMigrationTest`（ime-core：默认值是小鹤、升级、留着的方案各自怎么读）、`SettingsUatTest.theShuangpinSchemesAreTheKeptAndTheNew`（方案的选项是这几个）；设备上不跑。

### SP-28 [P1] 小鹤、自然码的 18 键和九键没有分号
- **前提**：B0-18键，**方案** 是"小鹤"（再试一次"自然码"）；然后 **键盘** 改成「九键」再看一次。
- **操作**：看 L 那个键（九键看 5 键），长按它。
- **预期**：18 键的键面只写 L，九键的 5 键只写 JKL、1 键角标只写 `1`，都不写 `;`；长按一行里没有 `:`（`;` 照样在，见 KB-84）（九键 2–9 键自己设的符号照旧）。把方案改成"微软"，不收起键盘，18 键马上变成 L;；九键 1 键角标仍是 `1`（角标是长按首选），打字时 1 键的键面变成「分词;」（这时点它打 `;`），没打字时键面照旧（5 键仍是 JKL）。
- **JVM**：`ShuangpinKeysUatTest.theEighteenKeysUnderASchemeWithoutTheSemicolonShowLAlone`（小鹤键面是 L，没有 `;`）、`ShuangpinKeysUatTest.theNineKeysUnderASchemeWithoutTheSemicolonShowJklAlone`（5 键是 JKL，长按没有 `;` `:`；小鹤、自然码 1 键角标是 `1`，新画法和旧 View 都查；换成微软角标仍是 `1`，打字时键面是「分词;」）、`KeyboardWindowTest`（小鹤、自然码的 18 键和九键是没有分号的那个，微软是带分号的）、`GroupedKeyboard18Test.pinyinsEighteenKeysShowLWithoutTheSemicolon`（不带分号时长按没有 `;` `:`，码不变）；设备上不跑。

### SP-29 [P1] 双拼打的词读音和全拼一样（按词，不按双拼的键）
- **前提**：B0，双拼（自然码）。
- **操作**：打 ynhh，长按「银行」。
- **预期**：读音行是「银行　yín háng」，和全拼打的一样。
- **JVM**：`EngineCasesUatTest.aWordIsReadTheSameTypedAnyWay`；设备上不跑。

### SP-48 [P1] 双拼 18 键：点在键边上读成旁边的键
- **前提**：B0-18键，**方案** 是"小鹤"，**通用输入** 的 **纠错** 里的 **错拼和按偏的键** 开着。
- **操作**：点 BN 键靠右边缘（靠 M），再点正中的 F，看候选和编码行，删光；两个键都点在正中再打一遍；到 **通用输入** 关掉 **纠错** 里的 **错拼和按偏的键**，回来照第一次打；方案换成自然码、微软各照第一次打一遍。
- **预期**：第一次候选里有「们」（men：BN 读成 M），选它以后同样点在正中的 M F 也学到；两个键点在正中、和关掉以后都不出 men 的读法，首选和关掉时一样。自然码、微软也一样。j、q、x、y 后的 u 按成 ü 的键（小鹤 `jv`）在 18 键上照旧不纠。
- **JVM**：Rust `shuangpins_eighteen_and_fourteen_keys_read_a_group_as_the_one_next_to_it`（小鹤、自然码、微软）、`GroupedKeyboardTapTest.everyGroupedKeyboardsTapCarriesTheKeysAroundItAsTheEngineReadsThem`、`NeighbourTouchTest.aGroupKeysTapGoesWithTheGroupsAroundItAsTheEngineReadsThem`；设备上不跑。

### SP-49 [P1] 双拼 14 键：点在键边上读成旁边的键
- **前提**：B0-18键，**键盘** 改成「14 键」，**方案** 是"小鹤"。
- **操作**：同 SP-48（14 键上 BN 右边是 M，F 在 DF 上）；再换自然码打一遍。
- **预期**：同 SP-48。
- **JVM**：Rust `shuangpins_eighteen_and_fourteen_keys_read_a_group_as_the_one_next_to_it`（小鹤、自然码）、`GroupedKeyboardTapTest.everyGroupedKeyboardsTapCarriesTheKeysAroundItAsTheEngineReadsThem`、`NeighbourTouchTest.aGroupKeysTapGoesWithTheGroupsAroundItAsTheEngineReadsThem`；设备上不跑。

### SP-50 [P1] 九键双拼：按偏的数字键按落点读
- **前提**：B0-九键双拼，**方案** 是"小鹤"。
- **操作**：点 9，再点 9 靠上边缘（键高 5% 处，靠 6），看候选；删光，两个 9 都点在正中再打一遍。
- **预期**：第一次候选里有 wo（9 6）的字，例如「我」；点在正中时没有。九键双拼的数字键要点得很靠边才读成旁边的键：九键上两个键能读的音节很多，按偏的读法放宽了会让按准打的句子首选变错。1、0 不算邻键。
- **JVM**：Rust `shuangpins_nine_keys_read_a_digit_as_the_one_it_was_tapped_towards`、`T9ShuangpinKeyboardTest.aDigitKeysTapGoesWithWhereItFellAndTheKeysAroundItByTheirCodes`、`NeighbourTouchTest.shuangpinsNineKeysDigitsGoWithTheirCodesAround`；设备上不跑。

### SP-51 [P1] 双拼用重排的 18 键：按它自己的位置画，按 18 键打
- **前提**：B0-18键（自然码）；没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-k18-swapped-1.0.layout`（App 的 18 键，第 1 行头两个键 Q 和 WE 换了位置）。
- **操作**：**设置 → 外观 → 布局 → + → 导入布局文件** 选它，点 **导入**；在「现在就用在」里勾 **双拼**，点 **确定**；回测试页，双拼下依次点 BN、IO、H、JK（自然码 ni hk），看候选，点「你好」；看 **输入法 → 双拼 → 键盘**。
- **预期**：「现在就用在」里有拼音和双拼（分组正好是 18 键那些组，位置随意，双拼也能用）。键盘按导入的布局画：第 1 行最左是 WE，Q 在它右边。候选前 5 个里有「你好」，点了框里是「你好」。双拼的 **键盘** 写「UAT 换位 18 键（自定义）」。
- **JVM**：ime-eval `CustomGroupsUatTest.theEighteenKeysRearrangedTypeZiranmaAsTheEighteenKeys`（真数据）；app `GroupedKeyboardOwnGroupsTest.theEighteenKeysRearrangedAreDrawnAsWrittenAndTypedAsTheEighteenKeys`；设备上留作冒烟。

### SP-52 [P1] [共用] 18 键双拼只打声母出打过的词
- **前提**：B0-18键（自然码）。
- **操作**：点 u f m u h 对应的键（U FG M U H），翻看候选；删光，点 u f m e u i h b 选「什么时候」；删光，再点 u f m u h；删光，点 k e y i 选「可以」，删光点 k y。
- **预期**：没打过时候选里没有「什么时候」；打过以后 u f m u h 第一个是它；k y 下「可以」第二。只打声母只读打过的词，排法和全键盘一样（SP-30、SP-55）。
- **JVM**：`ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-53 [P1] [共用] 14 键双拼只打声母出打过的词
- **前提**：B0-18键（自然码），**键盘** 改成「14 键」。
- **操作**：同 SP-52，按 14 键的键：u f m u h 是 UI DF M UI GH（14 键是 `QW ER TY UI OP` / `AS DF GH JK L` / `ZX CV BN M`）。
- **预期**：同 SP-52。
- **JVM**：`ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-54 [P1] [共用] 九键双拼只打声母出打过的词
- **前提**：B0-九键双拼（自然码）。
- **操作**：同 SP-52（按 u f m u h 等键所在的数字键）；再点 u m u h 对应的键。
- **预期**：同 SP-52。九键上两个键能读的音节多，u m u h 读得成 tian tang，「什么时候」排第二；三个键的码多半也读得成整音节，打过的词常要往后看。
- **JVM**：`ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials`、`ShuangpinUatTest.theNineKeysPutAWordTypedSecondUnderACodeTheyReadWhole`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

## 双拼简拼：整段读的码、按偏的键、分隔键

全键盘双拼（**B0-双拼**，自然码），接在上面 18 键和九键的简拼用例后面编号。

### SP-55 [P1] [共用] 能整段读的码，打过的词排第二
- **前提**：B0-双拼（自然码）。
- **操作**：点 k y（kuai），记下第一个候选；删光，点 k e y i 选「可以」；删光，点 x w m m 选「下面」；删光，点 k y，再删光点 x m（xian）。
- **预期**：k y 第一个和打「可以」之前一样，「可以」第二；x m 第一个是「先」，「下面」第二。码能整段读成音节时，按音节读的第一个不变，只打声母的熟词紧跟其后。
- **JVM**：`ShuangpinUatTest.aWordUsedInFullGoesSecondUnderAPairItsInitialsSpell`、`ShuangpinUatTest.whatIsPinnedOrPickedUnderACodeReadWholeIsRankedThere`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-56 [P1] [共用] 打全码途中，只打声母的熟词不抢第一
- **前提**：B0-双拼（自然码）。
- **操作**：点 y i r i y b 选「一日游」；删光，点 y r y，看第一个候选；删光，点 y r y n 选「原因」；删光，点 y r y，看前两个候选。18 键、14 键、九键各照做一遍：每换一种键盘前先在 **用户词库** 点 **清空学到的**，勾 **全部清空**（打过的词各键盘共用，不清的话下一种键盘看不到只打过「一日游」那一步），再到 **输入法 → 双拼** 换 **键盘**，按这些字母所在的键打。
- **预期**：只打过「一日游」时，y r y 第一个是「一日游」；打过「原因」以后，y r y（yuan，再打了 y 的一半，正在打的多半是「原因」）第一个是按音节读的，「一日游」第二。
- **JVM**：`ShuangpinUatTest.aWordTypedByInitialsGoesSecondOnTheWayToAWordTypedInFull`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-57 [P1] [共用] 有按偏的键时，打过的词照样按声母排上来
- **前提**：B0-双拼（自然码），**纠错** 里的 **错拼和按偏的键** 开着。
- **操作**：点 k e y i 选「可以」；删光，点 k，再点 y 靠右边缘（靠 u），看候选；删光，两个键都点在正中再打一遍。
- **预期**：点在正中时「可以」第二，紧跟在按音节读的第一个后面；靠边那次它在前 10 个候选里（点 ⌄ 展开看），y 读成 u 的读法（ku，例如「苦」）也在候选里（展开后的前两页），按它自己的分数排，可能排在「可以」前面。
- **JVM**：Rust `words_typed_or_added_are_raised_by_their_initials_beside_a_slip`；设备上跑（看真坐标）。

### SP-58 [P1] [共用] 分隔键、九键的 1 键、微软的 ; 和只打声母一起
- **前提**：B0-双拼（自然码）。
- **操作**：点 x w m m 选「下面」，再做一次；删光，点 x ' m 看第一个候选；删光，到 **输入法 → 双拼** 把 **键盘** 选成「九键」（只改键盘，不重置：打过的「下面」还在），回测试页点 x、1、m 对应的键（1 是分隔键）；再把 **键盘** 改回「全键盘」、**方案** 换成微软，点 x ' m ;（m ; 是 ming），看候选。
- **预期**：九键上 x 1 m 第一个是「下面」，和全键盘的 x ' m 一样；微软的 x ' m ; 第一页有「小明」（分隔键后的读法照旧读全词库）。
- **JVM**：`ShuangpinUatTest.theGroupedKeyboardsReadAWordTypedByItsInitials`、`ShuangpinUatTest.microsoftsSemicolonAfterAKeyAloneReadsAsBefore`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-59 [P1] [共用] 分隔键隔开的声母：打过的词第一，没打过的词照旧在
- **前提**：B0-双拼（自然码）。
- **操作**：（没打过「小米」）点 x w m m 选「下面」，再做一次；删光，点 x ' m，翻看候选。
- **预期**：第一个是「下面」；「小米」等没打过的词照旧在候选里（分隔键后的单个声母不限打过的词）。
- **JVM**：`ShuangpinUatTest.aWordUsedInFullGoesSecondUnderAPairItsInitialsSpell`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

## 编码行显示双拼按键

### SP-60 [P1] [共用] 编码行显示按下的双拼键（每种键盘）
- **前提**：B0-18键（自然码）。
- **操作**：到 **输入法 → 双拼** 打开 **编码行显示双拼按键**；回测试页点 BN IO H JK（自然码 ni hk），看编码行和候选；按回车，看框里；删光，点 BN IO H JK，点「你」，看编码行；删光，点 V SD FG IO，在音节条上点 zhong，在编码行 v 和 s 之间点一下，再点 BN，看编码行；删光，**键盘** 改回「全键盘」，打 n i h k 看编码行，再点 v s g 看编码行。
- **预期**：18 键上编码行是 `ni hk`（每个键读出的字母，不是 `bn io h jk` 也不是拼音 `ni hao`），候选里有「你好」；回车后框里是 `nihk`；点「你」后编码行是 `你hk`。点定 zhong 后编码行是 `vs'go`，点在 v、s 之间再点 BN，编码行末尾仍是 `vs'go`（光标算在 zhong 前面，不会拆开它）。全键盘上 n i h k 是 `ni hk`，v s g 是 `vs g`。关着（默认）时编码行是拼音 `ni hao`。14 键、九键（6 4 4 5 显示 `ni hk`，不是 `mg gj`）、小鹤（`nihc` 显示 `ni hc`）、微软（`x;`）、`'`、光标（左右移一下跳过点定的音节）、退格、按偏的键（显示认出来的键）、ü 按成自己的键的错拼（显示按下的键）、音节条上点定的音节（自然码 zhong 显示 `vs`）由 JVM 覆盖；音节条本身见 SP-65。
- **JVM**：`EngineOptionsTest.shuangpinKeysShownIsOffTillSetAndOnTheShuangpinPage`；ime-eval `ShuangpinUatTest.theCodeShowsTheKeysPressedOnEveryKeyboardWhenSet`（真数据，四种键盘）；app `InputMethodSettingsScreenTest.aSchemeAndATablesOptionsAreSavedWhereTheEngineReadsThem`（开关默认关，打开后引擎读到）；设备上跑（冒烟）。

### SP-61 [P1] 编码行在输入框里时也显示双拼键
- **前提**：B0-18键（自然码）；**编码行显示双拼按键** 打开；B-IF（编码行选成「输入框里（实验性）」）。
- **操作**：回测试页换到双拼，点 BN IO H JK，看框里；点「你好」。
- **预期**：框里带下划线的是 `ni hk`（不是 `ni hao`）；点「你好」后框里是「你好」。
- **JVM**：ime-eval `ShuangpinUatTest.theCodeShowsTheKeysPressedOnEveryKeyboardWhenSet`（输入框里写的就是编码行的文字，`CodeInFieldUatTest` 管它怎样放进框里）；设备上跑（冒烟）。

### SP-65 [P1] 音节条和九键左边的音节列也显示双拼键
- **前提**：B0-18键（自然码），打开 **编码行显示双拼按键**。
- **操作**：点 U A BN IO（自然码 ua ni），看编码行和音节条；点音节条上的 `ua`，看候选和编码行；键盘换成 14 键（UI AS BN UI）、九键（8 2 6 4，音节在左边一列）各做一遍；关掉开关再打一遍。
- **预期**：编码行是 `ua ni`（14 键、九键后一段可能先读成别的，如 `ua bu`），音节条上有 `ua`（sha）和 `u`（声母 sh），不是 `sha`、`sh`；点 `ua` 后编码行以 `ua` 开头，候选和关着开关时点 sha 一样（第一页有「杀」「沙」一类 sha 的字）。九键左边一列也是 `ua`、`u`。关着时音节条是 `sha`、`sh`。读屏念的是拼音（sha）。
- **JVM**：Rust `a_bar_offered_syllable_or_initial_shows_as_the_keys_the_code_shows_taken`（三个方案、三种键盘，每个音节是方案的码，声母是它的键）；ime-eval `ShuangpinUatTest.theBarShowsTheKeysAsTheCodeDoesWhenSet`（真数据，三种键盘）；app `SyllableStripTest.talkBackReadsShuangpinKeysShownAsTheirPinyin`、`T9ShuangpinKeyboardTest.noLanguageKeyAndTheColumnOffersShuangpinsSyllablesNotNineKeys`（读屏念拼音）；设备上跑 18 键、14 键（冒烟）。

## 模糊音

### SP-62 [P1] [共用] 模糊音在双拼里和全拼一样起作用
- **前提**：B0-双拼（自然码），**通用输入** 的 **模糊音** 里只勾 in ↔ ing，**通用输入** 的 **在键上划** 里选 **笔画/声调筛选**。
- **操作**：点 j y（jing），展开候选往下翻；删光，点 j n（jin），展开候选往下翻；删光，点 j n j i；把 **方案** 换成小鹤（jing = j k，jin = j b）、微软（jing = j ;，jin = j n）各做一遍；再到 **拼音** 里打 jing、jin 对照；再点 j y y u（jing yu）后在键盘上划一撇（笔画筛选）；最后取消勾选 in ↔ ing，双拼里再点 j y，再点 j y y u 划一撇。
- **预期**：j y 的候选里有「金」，j n 的候选里有「京」，单字的先后和全拼打 jing、jin 时一样（读成另一个音的字排在本音的常用字后面，「金」在第 15 个左右，不在第一页）；j n j i 第一页有「经济」；j y y u 划一撇后第一页有「金鱼」，往下有「金」。取消勾选后 j y 没有「金」，j y y u 划一撇后没有「金鱼」「金」。三个方案都这样。
- **JVM**：`FuzzyUatTest.fuzzyPinyinReadsEverySchemeAsFullPinyinDoes`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-63 [P1] [共用] 双拼音节条点定的音节照样按模糊音读
- **前提**：B0-双拼（自然码），**输入法 → 双拼** 的键盘选 18 键并打开 **编码行显示双拼按键**，**通用输入** 的 **模糊音** 里只勾 in ↔ ing，**在键上划** 里选 **笔画/声调筛选**。
- **操作**：点 jy 两键，在音节条上点 jing（开着编码行显示双拼按键，音节条上写的是 `jy`，小鹤是 `jk`，见 SP-65），看候选和编码行；再点 y u 两键后划一撇（笔画筛选）；选「金鱼」上屏，再这样打一遍（也划一撇）、选一次；清空后不点音节条直接打 jy yu；取消勾选 in ↔ ing，点 jy、点 jing，看候选；键盘换成 14 键、九键（音节在左边一列），方案换成小鹤各做一遍。
- **预期**：点了 jing 后单字的先后和全键盘双拼打 jing 时一样，往下有「金」；编码行仍是点的那两键（不是 jin 的）；划一撇后前 30 个候选里有「金鱼」和「金」；学过以后不点音节条打 jy yu，第一页有「金鱼」。取消勾选后点了 jing 没有「金」。
- **JVM**：`FuzzyUatTest.aSyllableTakenOnTheGroupedKeysStillReadsTheFuzzyPairsOn`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### SP-64 [P1] [共用] 双拼音节条点定的声母照样按模糊音读
- **前提**：B0-双拼（自然码），**输入法 → 双拼** 的键盘选 18 键，**通用输入** 的 **模糊音** 里只勾 c ↔ ch。
- **操作**：点 XC，在音节条上点 c，往下翻候选；再点 IO，往下翻候选；取消勾选 c ↔ ch 再做一遍；键盘换成九键（点 2 键，在左边一列点 c，再点 6 键）各做一遍。
- **预期**：勾着时只点了 c 的候选里有「吃」，再点 IO 后前 30 个有「错」，往下有「戳」（chuo）；取消勾选后只有 c 开头的字，没有「吃」「戳」。
- **JVM**：`FuzzyUatTest.anInitialTakenOnTheGroupedKeysReadsItsFuzzyPartner`（:lib:ime-eval:uatTest，真数据，18 键和九键）、Rust `a_taken_syllable_or_initial_reads_its_fuzzy_partner`；设备上不跑。

## 中英混输

### SP-70 [P1] [共用] 双拼里直接打英文词
- **前提**：B0-双拼（自然码），**通用输入** 里 **中英混输** 开着（默认）。
- **操作**：点 w o d e i p h o n e，看候选和编码行，点首选；清空后点 i p h o n e。
- **预期**：首选「我的iPhone」，编码行是 `wo de iphone`（英文那段是它的小写字母），点了框里是「我的iPhone」；单打 iphone 时候选里有「iPhone」。小鹤、微软全键盘也一样；18 键、14 键（微软没有）、九键上首选是某个中文接「iPhone」（一个键两个字母，中文那段可能读成别的，如小鹤 14 键），「我的iPhone」在候选里，由 JVM 断言。首道在 18 键、九键上换成「我们的iPhone」（sh 在 E、ao 在 D、ei 在 M，「我的」的键在 18 键上也读「是的」「说的」，九键上也读「先生」「做到」，句子候选都让它们占了）；乱序17 的屏幕键盘上只有声母的字母键，没有 a e i o u，iPhone 打不出来，不在屏幕上检查；在实体键盘上打 w o d e i p h o n e 同全键盘（由 JVM 断言）。
- **JVM**：`ShuangpinLatinUatTest.chineseAndEnglishMixedInEverySchemeOnEveryKeyboard`（:lib:ime-eval:uatTest，真数据，每个方案 × 全键盘、18 键、14 键、九键，乱序17 只有实体键盘）；设备上照跑。

### SP-71 [P1] [共用] 双拼里英文词按回车上屏小写字母，其余照编码行
- **前提**：B0-18键（自然码 18 键）。
- **操作**：点 BN IO H JK IO P H IO BN WE（nihk 接着 iphone），看编码行，按回车；清空，到 **输入法 → 双拼** 打开 **编码行显示双拼按键**，回来再做一遍。
- **预期**：关着时编码行 `ni hao iphone`，回车后框里是 `nihaoiphone`；开着时编码行 `ni hk iphone`，回车后是 `nihkiphone`。全键盘双拼回车上屏的总是按的键；分组键盘回车上屏的就是编码行上那串（去掉空格），由 JVM 断言。
- **JVM**：`ShuangpinLatinUatTest.chineseAndEnglishMixedInEverySchemeOnEveryKeyboard`（每个方案、每种键盘，开关两种）；设备上照跑。

### SP-72 [P1] [共用] 关掉中英混输双拼不出英文；整句中文不受影响
- **前提**：B0-双拼。
- **操作**：**通用输入** 里关掉 **中英混输**，点 i p h o n e；再打开，打「我们今天去吃饭」的双拼。
- **预期**：关着时候选里没有「iPhone」；开着时整句首选和关着时一样（不被英文词挤掉）。
- **JVM**：`ShuangpinLatinUatTest.offReadsNoneAndOnLeavesChineseAlone`（:lib:ime-eval:uatTest，真数据，每个方案 × 全键盘、18 键、14 键、九键，乱序17 只有实体键盘）；设备上不跑。

### SP-73 [P1] [共用] 九键双拼也有中英混输，跟着通用输入的开关
- **前提**：B0-九键双拼，**通用输入** 里 **中英混输** 开着（默认）。
- **操作**：按「我的」的九键双拼，接着按 i p h o n e 所在的键（4 7 4 6 6 3），往下翻候选；再到 **通用输入** 关掉 **中英混输**，回来按同样的键。
- **预期**：开着时候选里有「我的iPhone」（和全拼的九键一样，T9-70）；关掉后候选里没有「iPhone」「我的iPhone」。
- **JVM**：`ShuangpinLatinUatTest.theNineKeysOfferLatinWordsWhileTheSwitchIsOn`（:lib:ime-eval:uatTest，真数据，乱序17 以外每个方案，首道打「我们的」）；设备上不跑。

## 首道双拼

### SP-74 [P1] [共用] 首道双拼：sh 在 E，K 是 en 和 ia，零声母按它的写法
- **前提**：B0-双拼，**输入法 → 双拼** 的 **方案** 改成"首道"。
- **操作**：回测试页换到双拼，点 n i h d（你好），点首选；清空，点 e v（shui），看候选；清空，点 a y（ang），看候选；清空，点 d k，展开候选。
- **预期**：n i h d 首选「你好」，点了框里是「你好」；e v 第一页有「水」；a y 第一页有「昂」；d k 的候选里有「嗲」（dia，同一个码也读 den）。JVM 上还有：lb 略（lüe）、xl 学（xue）、ue 鹅、uf 鞥、ix 床（chuang）、aj 和 an 都是安、ad 和 ao 都是奥，每个音节的码读回本音节；别的方案读法不变。
- **JVM**：Rust `shoudaos_keys`（键位、零声母、dk 两读、教的打法）、Rust `every_syllable_typed_in_every_scheme_reads_back`（首道每个音节的码读回本音节）、`SchemeMigrationTest.theKeptSchemesAreLeftAsTheyAre`；设备上跑。

### SP-75 [P1] [共用] 首道在 18 键、14 键、九键上，编码行显示双拼按键也行
- **前提**：B0-18键，**方案** 改成"首道"，打开 **编码行显示双拼按键**。
- **操作**：回测试页换到双拼，点 BN IO H SD（首道 ni hd），看编码行和候选。
- **预期**：编码行是 `ni hd`，候选第一页有「你好」。14 键、九键（首道没有 `;`，14 键能选）、全键盘也一样，由 JVM 断言。
- **JVM**：Rust `every_syllable_typed_in_every_scheme_reads_back_on_both_keyboards`（首道每个音节在 18 键、九键上读回）、`ImKeyboardsTest`（首道有 14 键）；设备上跑 18 键。

## 乱序17

### SP-76 [P1] 乱序17 有自己的 17 键键盘
- **前提**：B0-双拼；先把 **输入法 → 双拼** 的 **方案** 改成"乱序17"，再在 **按键 → 按键字符和快捷键** 的乱序17 页里把 Q、X 的 **下滑** 设成文字 okay（乱序17 的键有自己的设置，见 KB-142）。
- **操作**：回测试页换到双拼，看键盘。
- **预期**：键盘是 3 行、每行 6 个键：HP Sh Zh B X MS / L D Y WZ JK NR / Ch Q G CF T ⌫，每个键上只有声母一行字（HP、Q），下面没有韵母小字，字都在键里、不出键；Q、X 的下滑角标（和别的键的字符角标）不压在键面字上，放不下时缩成图标或让字让开；没有 ⇧ 和分词键；底行和 18 键一样（符 123 ， 空格 。 🌐 ↵）。
- **JVM**：Rust `luan17s_keys_show_only_their_initials`（每个键只有声母一行）、`a_labels_lines_give_way_to_the_keys_marks_as_one_label`（矮键上的长角标不压字，乱序17 的一行和主题包里两行的都是）、app `PopupOverridesLayoutTabTest.luan17HasATabOfItsOwnKeysWhileShuangpinIsOnWithIt`（双拼开着、方案是乱序17 才有它那页，双拼没开或别的方案都没有；D 的列表是 `+ D ð U`）、ime-core `KeyShortcutPagesTest.luan17sTabIsItsOwnKeysByTheirInitials`（那页的键按声母叫：HP、Sh…）；设备上跑。
- **iOS**：BoardsUatHarnessTests.testLuan17。

### SP-77 [P1] [共用] 乱序17 打字：一个键两个声母，零声母用 Q
- **前提**：同 SP-76。
- **操作**：点 N J H B（你好），点首选；清空，点 Z T G M（中国）；清空，点 H H，展开候选；清空，点 Q L（爱）。
- **预期**：N J H B 首选「你好」，点了框里是「你好」；Z T G M 首选「中国」；H H 的候选里有「花」和「怕」（hua、pa、ha 都读）；Q L 第一页有「爱」。JVM 上还有：天 TQ、lü LX、lüe LL、C 键只读 ch、不读 c（c 在 F 上），别的方案的声母读法不变（SP-79）。
- **JVM**：Rust `luan17s_keys`、Rust `every_syllable_typed_in_every_scheme_reads_back`（乱序17 每个音节的码读回本音节）；设备上跑。

### SP-101 [P1] 乱序17 的音节条：点一个音节就定下来，退格退回去
- **前提**：同 SP-76（编码行浮在键盘上方）。
- **操作**：点 H H，看编码行右边（截图）；点音节条上的 **pa**，看编码行、候选和音节条；按退格，再看；再按一次退格；清空，点 Q H，看音节条；清空，点 CF L，看音节条；清空，点 Zh，看音节条。
- **预期**：H H 的编码行是 `hua`，音节条依次是 hua、ha、pa（顺序随打过的词会变，编码行那个总在第一）、h、p、H、P（放不下的往左滑出来）；点 pa 后编码行是 `pa`，候选全是 pa 音的字（怕、爬…，没有花、哈），音节条没有了；退格后编码行回到 `hua`，音节条和刚打完时一样，键没删；再退格剩 `h`。Q H 列 a、qia、q、Q；CF L 的声母列 c、f；Zh 只列 zh，没有大写字母。
- **JVM**：Rust `luan17_offers_the_syllables_two_keys_make_then_the_keys_initials_as_printed`、`a_syllable_tapped_on_luan17s_bar_is_taken_and_backspace_gives_it_back`（过时的音节条点了什么也不做；别的方案的全键盘没有音节条）；App `ShuangpinKeysUatTest.luan17sRowOffersTheSyllablesAndATapSendsTheOneDrawn`；设备上跑。
- **iOS**：TypingHarnessTests.testLuan17sSyllablesBesideTheCode、KeysUatHarnessTests.testLuan17sTapsHaveTheirPlace（点按带着落点）。

### SP-102 [P1] [共用] 乱序17 定声母：后一个键仍是它的韵母，一段一段往后定
- **前提**：同 SP-76。
- **操作**：点 NR JK HP B（你好），点音节条上的 **r**；再点 **ri**；再点 **pao**；按三次退格。
- **预期**：一开始首选「你好」，音节条是 ni、ri、n、r、N、R；点 r 后编码行是 `ri` 加后一段（`hao` 或 `pao`，看哪个读得通），音节条只剩 ri；点 ri 后列下一段 hao、pao、h、p、H、P；点 pao 后是 `ri pao`。三次退格依次退回 pao、ri、r 这三次点定，编码行回到 `ni hao`，四个键都还在。
- **JVM**：Rust `luan17s_initial_taken_keeps_the_next_key_its_final`；设备上跑。

### SP-103 [P2] [共用] 乱序17 开着「编码行显示双拼按键」：音节条和定下的音节写拼音，回车上屏按下的键
- **前提**：同 SP-76，打开 **编码行显示双拼按键**。
- **操作**：点 H H H B，看编码行和音节条；点 **pa**；按回车。
- **预期**：编码行是 `hh hb`，音节条是 hua、ha、pa…（不是三个一样的 hh）；点 pa 后编码行是 `pa hb`；回车上屏 `hhhb`。
- **JVM**：Rust `luan17s_bar_and_what_is_taken_show_as_pinyin_where_keys_are_shown`；设备上不跑。

### SP-104 [P1] [共用] 乱序17 有了音节条：以前打的词还在，常点的音节排前
- **前提**：无（JVM）。
- **操作**：打 H H，点 pa，选「怕」；再打 H H。
- **预期**：学习记录还在原来的 `sp:Luan17` 下（不换地方，升级前学的都在）；再打 H H 时编码行那个音节第一，pa 排到 ha 前面。
- **JVM**：Rust `luan17s_keys_learn_as_before_and_count_what_was_taken`；设备上不跑。

### SP-105 [P1] [共用] 乱序17 定下音节后接着用辅助码、笔画筛选
- **前提**：同 SP-76；**辅助码** 选「自然码」，打开 **笔画/声调筛选**。
- **操作**：点 H H，点音节条上的 **pa**，点 **形**，再点 Zh（爬 vb）；清空，点 H H、**pa**，在键上划一撇。
- **预期**：两次候选都只剩 pa 音里合适的字，有「爬」，没有「怕」，也没有 hua、ha 的字。
- **JVM**：Rust `an_aux_code_and_strokes_filter_what_the_syllable_taken_leaves`；设备上不跑。

### SP-106 [P2] [共用] 乱序17 拆字时定部件
- **前提**：同 SP-76。
- **操作**：长按 D 选 U，点 H H H H，点音节条上的 **pa**。清空，长按 D 选 U，点 HP MS HP MS HP MS，看候选；清空，长按 D 选 U，点 G HP MS HP MS HP MS，点音节条上的大写 **G**，看候选。
- **预期**：定 pa 前两部分是 hua 的字、是 pa 的字都有；定了以后只剩第一部分是 pa 的，编码行 `U pa …`。U 后面是 huo huo huo 时第一个是「焱」；前面的 G 定成字母后，候选里没有「焱」：有键定成了字母就不再拆字，不会丢开它只按其余的键拆。
- **JVM**：Rust `a_part_taken_in_chaizi_keeps_the_characters_with_it_there`、`keys_with_a_letter_taken_off_the_bar_spell_no_parts`；设备上不跑。

### SP-107 [P1] 乱序17 的编码行嵌在键盘里：行高 32dp，键不变小，窄屏也好点
- **前提**：同 SP-76；**外观 → 大小与样式 → 编码行** 选「嵌在键盘里」。
- **操作**：看键盘高度，换到英文再看；打 H H，点音节条上的 **pa**；横屏再做一遍。
- **预期**：乱序17 的编码行是 32dp，英文是 18dp，键盘高矮差 14dp，键一样高；宽 320dp 的手机上每个键也不小于 40×40dp；音节条每项至少 40dp 宽，点得准。
- **JVM**：App `ShuangpinKeysUatTest.luan17sKeysKeepTheirSizeUnderTheTallerRowOnANarrowPhone`、`KeyboardWindowTest.theTallCodeRowGoesWithTheGroupedLetters`；Rust `heights_as_kotlin`；设备上不跑。

### SP-108 [P1] 鸿蒙和 iPhone：乱序17、14 键、18 键的编码行旁边有音节条
- **前提**：鸿蒙、iPhone 各一台（或模拟器）；双拼方案选"乱序17"。
- **操作**：点 H H，看编码行右边；点 **pa**；按退格；鸿蒙再把 **编码行** 换成「嵌在键盘里」和「输入框里」各做一遍；再把拼音换成 18 键，点 BN UI，看编码行右边。深色、横屏各看一次；iPhone 横屏（812x375、852x393）时和英文键盘比键的高度。
- **预期**：和安卓的 SP-101 一样：音节条在编码右边，最多占六成宽、能横向滑，点一个就定下来，退格退回去。鸿蒙浮在键盘上方时这一条是 32vp 高，「输入框里」时条上只有音节。iPhone 上编码行总在键盘里，这几种键盘的编码行是 32pt（别的是 15pt 或 18pt），键盘高出相应的高度，候选和键不变小；横屏高不上去时（应用只剩 120pt）编码行照旧是矮的，音节条在候选那一行的右边，键和没有音节条时一样高。引擎中途关掉（应用要用词库、内存不够）时音节条和编码一起没有。九键双拼的音节仍在左列，编码行旁边没有。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 TypingHarnessTests.testLuan17sSyllablesBesideTheCode；键高由 Rust `the_syllables_never_cost_the_keys_their_height`。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness 的 luan17sSyllablesBesideTheCode；样子手工看。

### SP-78 [P1] 乱序17 没有「键盘」选项，换回别的方案还是原来的键盘
- **前提**：B0-双拼（键盘是全键盘）。
- **操作**：打开 **输入法 → 双拼**，**方案** 改成"乱序17"，看有没有 **键盘** 一行；回测试页换到双拼，点工具栏 **⋯**，看有没有「切键盘」；回设置把 **方案** 改回"小鹤"，看 **键盘**，回测试页看键盘。
- **预期**：乱序17 下设置里没有 **键盘** 一行（没有从乱序17 改的导入布局时；有时见 ST-360），⋯ 里没有「切键盘」，键盘是 17 键；改回小鹤后 **键盘** 一行回来，是"全键盘"，键盘是 26 键。
- **JVM**：app `InputMethodSettingsScreenTest.noKeyboardRowUnderLuan17AndTheChosenOneBackAfter`；设备上跑。
- **iOS**：BoardsUatHarnessTests.testLuan17。

### SP-79 [P2] [共用] 一个字母分给了别的声母，就不再当它自己
- **前提**：无（JVM）。
- **操作**：读乱序17 和别的方案每个声母在哪些键上。
- **预期**：乱序17 的 c 只在 F、z 只在 W、s 只在 M（C、Z、S 键只读 ch、zh、sh）；没分给别人的字母仍兼读自己（k 在 J 和 K）；自然码、微软、小鹤、首道每个单字母声母仍在自己的键上，zh、ch、sh 照旧。
- **JVM**：Rust `a_letter_another_initial_took_is_no_longer_its_own`；设备上不跑。

## 拆字和笔画查字

### SP-80 [P1] 全键盘双拼先打大写 U 再打部件：双拼、全拼都行
- **前提**：B0-双拼（自然码，全键盘）。
- **操作**：回测试页换到双拼，点 ⇧ 再点 u，看编码行；接着点 n q n q n q（niu niu niu），看编码行和候选，点「犇」；清空，点 ⇧ u，再点 n i u n i u n i u（全拼），看编码行和候选；清空，长按 u 在弹出里选 U，再点 n q n q n q。
- **预期**：⇧ u 后编码行是 `U`；`Unqnqnq` 编码行是 `U niu niu niu`，第一个候选是「犇」，字上方标读音，点了框里是「犇」；全拼的 `Uniuniuniu` 首选也是「犇」，编码行按全拼显示 `U niu niu niu`（只有全拼读法拆出字时这样；回车照旧上屏按下的键）；长按 u 选的 U 编码行是 `U`，接着 nqnqnq 一样出「犇」。JVM 上还有：开了 **编码行显示双拼按键** 显示 `U nq nq nq`（全拼部件照样 `U niu niu niu`）；双拼会话只在 U 后拆字，小写 u（自然码的 sh）不拆。
- **JVM**：Rust `only_parts_full_pinyin_alone_reads_are_spelt_out`；设备上跑。

### SP-81 [P1] [共用] U 后面拆不出字：「U」加后面的双拼，不吞键
- **前提**：同 SP-80。
- **操作**：点 ⇧ u，再点 p j（自然码 pan），看候选，点「U盘」；清空，点 ⇧ u 再长按 w、e 打 2 3；清空，点 ⇧ u 再点空格。
- **预期**：候选里有「U盘」，点了框里是「U盘」；没有字被吞掉。⇧ u 后直接打数字或空格，U 和这个键一起上屏（框里 `U23`、`U `），不卡在编码行。JVM 上还有：U 后先进笔画查字的键（n 是笔画）遇到不是笔画的字母，整串交回双拼（`Unihk` 编码行 `U ni hao`、候选有「U你好」）；选「U盘」这种词库里有的词照常学，选「U你好」不学成新词。
- **JVM**：Rust `a_capital_u_then_no_parts_is_the_capital_and_then_strokes_finds_by_strokes`（拆不出字时是字母 U、笔画查字交回双拼）、`a_space_or_digit_right_after_the_capital_goes_in_after_it`、`the_capital_goes_in_before_what_a_long_press_or_a_paste_puts_after_it`、`a_space_or_digit_with_no_stroke_found_leaves_the_code`（全拼的 u、画不出字的笔画后按空格或数字什么都不动）、`after_a_capital_u_only_a_word_the_dictionary_has_is_learned`；设备上跑。

### SP-82 [P1] U 后打 h s p n z 是笔画查字
- **前提**：同 SP-80。
- **操作**：点 ⇧ u，再点 h s p，看编码行和候选，点第一个候选。
- **预期**：编码行是 U 加笔画（`U一丨丿`），候选里有「才」「本」这类字，字上方标读音；点了框里是那个字。JVM 上还有：微软的 `;` 在笔画键后面也交回双拼（`Up;dk` 拆出字，不上屏笔画字）；开了 **空格上屏联想**、上屏后联想还在时进笔画查字，空格照样选笔画字；拆出的字不学进词库，屏蔽后不再出。
- **JVM**：Rust `a_capital_u_then_no_parts_is_the_capital_and_then_strokes_finds_by_strokes`、`microsofts_semicolon_goes_on_in_the_parts`、`a_character_of_its_parts_is_not_learned_and_once_blocked_not_offered`、`luan17s_u_reads_parts_but_no_strokes`；设备上跑。

### SP-83 [P2] [共用] 两种读法拆出不同的字：双拼读法在前
- **前提**：无（JVM）。
- **操作**：自然码、小鹤下打 `Uyiee`、`Uyuee`、`Uyieeyi`；首道打 `Uejue`。
- **预期**：`Uyiee` 先「十」（双拼 yi e）后「艹」（全拼 yi ee）；`Uyuee` 先「鳄」后「用」；`Uyieeyi` 只有全拼读出的「卝」；首道 `Uejue` 先双拼读的 shan e，再全拼读的 e jue。微软没有这样的码。
- **JVM**：Rust `a_code_read_both_ways_puts_the_schemes_reading_first`；设备上不跑。

### SP-84 [P1] [共用] 自然码、微软、小鹤、首道、乱序17 都有
- **前提**：无（JVM）。
- **操作**：每个方案打 U 加 hao hao 的双拼键；微软打 `Ud;d;`（ding ding）。
- **预期**：自然码、微软、小鹤、首道、乱序17 都拆出字，微软的 `;` 读成 ing；乱序17 的 U 来自长按 D 或实体键盘 Shift+U（SP-89、HK-49），U 后不做笔画查字。双拼读部件只认打准的音节：小鹤 `jv`（ü 按成自己的键）、简拼不算；最后一个键读不成音节的长串（`lo` 打 30 遍再 n）马上返回。
- **JVM**：Rust `every_full_keyboard_scheme_reads_its_own_keys_and_full_pinyin`、Rust `a_long_input_whose_last_key_reads_nothing_is_no_work`；设备上不跑。

### SP-85 [P1] 大写锁定开着、关掉「拆字」：U 直接上屏
- **前提**：B0-双拼。
- **操作**：测试页换到双拼，⇧ 点两下锁定大写，点 u，看框里，再点 ⇧ 解锁、清空；打开 **通用输入**，关掉 **拆字**；回测试页换到双拼，点 ⇧ 再点 u，看框里；再点 n i，看编码行。
- **预期**：大写锁定时点 u 框里是「U」，没有编码行（切换输入法后编码行上的「双」是输入法标记，不算）；关掉开关后 ⇧ u 框里也是「U」；接着 n i 照常是双拼（编码行 `ni`）。JVM 上还有：实体键盘的 Caps Lock 下 U 也直接交给应用，只有双拼的 U 这样，码表里锁定的大写字母照旧；已经在打字时按 U 先上屏首选，再打出 U；全拼、双拼共用 **通用输入** 的这一个 **拆字**，0.7.0 测试包里双拼页那个旧开关不再读。
- **JVM**：`EngineOptionsTest.chaiziIsOneSwitchAndTheOldShuangpinOneIsDropped`；app `InputMethodSettingsScreenTest.aSchemeAndATablesOptionsAreSavedWhereTheEngineReadsThem`；设备上跑。

### SP-86 [P1] [共用] 实体键盘 Shift+U 进拆字
- **前提**：无（JVM）。
- **操作**：实体键盘（不是屏幕键）按 Shift+U，再按 n q n q n q。
- **预期**：编码行 `U niu niu niu`，候选是 niu niu niu 拆出的字，和屏幕上 ⇧U 一样。
- **JVM**：`EngineCasesUatTest.hardwareShiftUStartsThePartsUnderCapsLockItIsTheApps`；设备上不跑。

### SP-87 [P1] 双拼 18 键、14 键：长按 U / UI 选 U，双拼读法在前，全拼也认
- **前提**：B0-双拼（小鹤）；**键盘** 先选「18 键」，后选「14 键」。
- **操作**：两种键盘上各：长按带 U 的键选 U，按小鹤 niu niu niu 的键（nq nq nq 落在的键）打，看候选（截图），点「犇」；清空，选 U 打 shui shui shui（uv uv uv），看候选（截图）；清空，选 U 按全拼字母 niuniuniu 落在的键打，看候选。
- **预期**：选 U 后编码行 `U`；双拼的打法前三个里有「犇」，点了框里是「犇」，shuishuishui 有「淼」；全拼的打法也出「犇」。同一串键双拼、全拼读出不同的字时，双拼读出的在前。首选是拆出的字时编码行按全拼显示（`U niu niu niu`）。
- **JVM**：Rust `shuangpin_reads_every_cut_and_zero_initial_way_first_then_full_pinyin`、`a_shuangpin_reading_comes_before_a_full_pinyin_one_of_the_same_keys`、 `the_chaizi_marker_is_a_u_at_the_start_alone`；app `GroupedKeyboardTest.theKeyListsUIsChaiziOfTheKeyboardsSession`；`ChaiziAllKeyboardsUatTest.niuniuniuAndShuishuishuiOnEveryGroupedKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上跑。

### SP-88 [P1] 双拼九键：长按 8 选 U，靠音节栏筛
- **前提**：B0-双拼（小鹤）；**键盘** 选「九键」。
- **操作**：长按 8 选 U，按小鹤 niu niu niu（nq nq nq）的数字打，看候选（截图）；清空，同样打 shui shui shui（小鹤 uv uv uv），看候选（截图），点左边音节栏的第一个音节再看。
- **预期**：两串的候选前三个里分别有「犇」「淼」（双拼九键一个键对的字母多，首字只有约四成排第一）；点了音节，只留下这一段是这个音节的字。
- **JVM**：`ChaiziAllKeyboardsUatTest.niuniuniuAndShuishuishuiOnEveryGroupedKeyboard`（:lib:ime-eval:uatTest，真数据）、youmo-eval 的 `data-check`（真数据：每种方案的每种键盘上拆出的字排第一、排前三的比例不低于下限）；app `T9KeyboardTest.theLongPressedUIsChaiziOfTheNineKeysSession`；设备上跑。

### SP-89 [P1] 乱序17：长按 D 选 U 再打部件；D 原来的三项和首选不动，26 键的 D 没有 U
- **前提**：B0-双拼；**方案** 选"乱序17"。
- **操作**：看 D 键的角标；长按 D 看弹出，选 U，点 N F N F N F（niu niu niu），看候选（截图），点「犇」；清空，长按 D 选 U，打 shui shui shui（S C S C S C），看候选（截图）；方案换回小鹤（全键盘），长按 d 看弹出。
- **预期**：D 的角标和长按首选仍是 `+`，弹出是 `+ D ð U`；选 U 后编码行 `U`，niuniuniu 前三个里有「犇」，点了框里是「犇」；shuishuishui 有「淼」；U 后打 h、s 这些不进笔画查字。26 键的 d 弹出还是 `+ D ð`，没有 U。
- **JVM**：Rust `luan17s_two_initial_keys_offer_each_spellings_commonest_before_any_rarer`；`ChaiziAllKeyboardsUatTest.luan17sDTypesUThenItsPartsKeys`（:lib:ime-eval:uatTest，真数据）；设备上跑。

## 往后看候选时点的就是看到的

### SP-90 [P0] [共用] 乱序17：打过的词按声母读出来时，展开候选点的字就是上屏的字
- **前提**：B0-双拼；**方案** 选"乱序17"；先打一次「相反」（X C F N，点「相反」，再删掉）。
- **操作**：点 X、CF、T、Q（xiu tian），看候选栏；点展开，在展开页点「秀」；删掉，再打一遍，展开后收起，在候选栏上往右滑，点第 8 个候选。
- **预期**：第一次出候选，栏上第 7 个就是「相反」（不是展开或往后滑以后才插进来）；展开页里没有出现两次的词；点「秀」后编码行是「秀tian」；栏上点第 8 个，编码行开头就是点的那个字。
- **JVM**：`CandidatesReadOnUatTest.luan17sTapOnTheExpandedPanelPicksTheWordItShowed`、`CandidatesReadOnUatTest.luan17sTapOnTheEighthOfTheBarOnceThePanelWasReadPicksIt`（:lib:ime-eval:uatTest，真数据）、`CandidatesReadOnUatTest.noKeyboardMovesWhatTheBarFetchedForAWordTypedOnce`（全拼、九键、拼音 14/18 键、自然码、小鹤全键盘/14/18/九键、乱序17：打过 10 个词后按声母 + tian，栏上取过的 39 个在读到 150 个以后都不动）；设备上不跑脚本，合入后在模拟器上手工照做一遍。

### SP-91 [P1] 双拼 18 键：展开页和栏上第 7 个以后的词，点哪个上屏哪个
- **前提**：B0-双拼；**方案** 选"小鹤"，键盘换成 18 键；先打一次「特别」（te bie，点「特别」，再删掉）。
- **操作**：打 t、b（声母）和 tian，点展开，点第二行的一个单字；删掉，再打一遍，展开后收起，点栏上第 8 个候选。
- **预期**：两次编码行开头都是点的那个字，不是它前面（左边、上一行）的那个。
- **JVM**：`CandidatesReadOnUatTest.xiaohe18sPanelAndBarPastTheSixthPickTheWordShown`（:lib:ime-eval:uatTest，真数据）；`GridPickReadOnUatTest.aGridCellPutsInTheWordItShows`（App，Robolectric：真宿主、真栏和展开页，点展开页第 21 个字，上屏的就是那个字；这里列表不重排）；设备上不跑脚本，合入后在模拟器上手工照做一遍。

### SP-92 [P1] 按偏到键中间也纠：只在关掉简拼时能开，开了拼不成的两个键点在正中也纠
- **前提**：B0-双拼；**方案** 选"小鹤"，全键盘；**通用输入 → 拼音** 里 **简拼** 开着。
- **操作**：进双拼设置，看 **按偏到键中间也纠** 这一行；点 **通用输入设置**，关掉 **简拼**，返回双拼设置，打开这一行；回到输入框，点 x、o（点在 o 的正中）、x、p；清空，点 j、b、r（r 的正中）、m；清空，点 d、q（q 的正中）。再去通用输入里打开 **简拼**，回来看这一行，再打一遍 xoxp。
- **预期**：简拼开着时这一行是灰的、显示关着，下面写着要先关简拼；关掉简拼返回后这一行能点开。打开后 `xoxp` 第一个是「谢谢」，编码行 `xie xie` 里第一个 xie 颜色淡一些；`jbrm` 第一个是「今天」；`dq` 仍是 diu（丢），不改成 dei。重新打开简拼后这一行又变灰、显示关着，`xoxp` 不再出「谢谢」。
- **JVM**：Rust `unpaired_keys_read_a_mid_key_slip_only_with_the_switch_on_and_initials_alone_off`、`unpaired_groups_read_a_mid_key_slip_too`；App `InputMethodSettingsScreenTest.unpairedSlipsTurnOnOnlyWithInitialsAloneOff`、`InputMethodConfigFragmentTest.theShuangpinPageReadsInitialsAloneAgainOnComingBack`（Robolectric：从通用输入回来后变成能开）；设备上不跑脚本，合入后在模拟器上照做一遍（点在键正中）。

### SP-93 [P0] 双拼（小鹤，默认）打 nihc 出「你好」，三个平台都跑
- **前提**：B0-小鹤双拼：同 B0-双拼，**方案** 选「小鹤」（新装的默认）。
- **操作**：打 n i h c，按空格。
- **预期**：首选「你好」，空格后框里是「你好」（安卓、iOS、鸿蒙一样：同一个 Rust 引擎和同一份双拼方案）。

### SP-94 [P2] 乱序17 下，别的方案选的导入布局等着：键盘里不列它，选「乱序17」不换掉它，三个平台一样
- **前提**：无（JVM）。双拼在小鹤下选着导入的 26 键布局「我的」，另外导入了一个从乱序17 改的布局并 **用在…** 双拼；**方案** 改成"乱序17"。
- **操作**：看 **输入法 → 双拼 → 键盘** 和 **⋯ → 切键盘**；选「乱序17」；把 **方案** 改回"小鹤"，看 **键盘**。
- **预期**：乱序17 下 **键盘** 的选项只有「乱序17」和从乱序17 改的那个，「我的」不列，当前是「乱序17」；⋯ 里也是这两项，勾着「乱序17」。选「乱序17」不改设置。改回小鹤后 **键盘** 还是「我的」。选着从乱序17 改的那个时再选「乱序17」，就换成「乱序17」（小鹤下是全键盘）。
- **JVM**：App `InputMethodSettingsScreenTest.aLayoutWaitingForAnotherSchemeIsNotListedUnderLuan17AndLuan17PickedKeepsIt`、`CustomKeyboardTest.underLuan17ALayoutWaitingForAnotherSchemeIsKeptWhenLuan17IsPicked`（⋯）；Rust `layout_page::under_luan17_a_layout_waiting_for_another_scheme_is_not_listed_and_picking_luan17_keeps_it`（iOS 用它）；鸿蒙 `Layouts.test.ets` 的 `under乱序17ALayoutWaitingForAnotherSchemeIsNotListedAnd乱序17PickedKeepsIt`。设备上不跑。

### SP-95 [P1] 乱序17 的自然码辅助码：候选上方写的是键上印的字，照着按一两个键就筛出要的字
- **前提**：B0-双拼；**方案** 选"乱序17"；**通用输入 → 拼音 → 辅助码** 选「自然码」。
- **操作**：打 Z S（zhen），点候选栏的 **形**，看候选上方（截图）；点 JK，再点 Zh（截图）。再依次打下面的字，每个都点 **形**，先按一个辅码键看候选，再按第二个：胜 S Y，辅码 Q Sh；阿 Q H，Q JK；破 H X，Sh HP；轻 Q Y，Ch G；跑 H B，WZ B；睡 S C，Q Ch；饭 F N，Sh CF；歌 G W，Q G；捉 Z M，CF WZ（拼音的键写的是它发的字母：MS 键是 M，CF 键是 F）。最后把 **方案** 改回"小鹤"，打 V F（zhen）点 **形**。
- **预期**：点了形后「镇」上方写 `JKZh`（不是 jv；一个键两个声母的写整个键名），编码行 `zhen ·`；点 JK 后 `zhen ·JK`，「镇」「针」在、「真」没了；再点 Zh 后 `zhen ·JKZh`，「镇」第一。每个字按一个键后都在前三个里，按两个键后在前两个里；没有声母的码（胜 ou 的 o、阿 ek 的 e）都按 Q。小鹤下「辅助码」还是自然码，上方写的又是 `jv`。
- **Rust**：`an_aux_code_on_luan17_is_typed_by_the_initials_on_its_keys`、`luan17s_keys_type_the_letters_of_the_initials_they_are_labelled_with`（cargo test）。
- **设备**：脚本。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 TypingHarnessTests.testAuxCodeOnLuan17（镇）。
- **鸿蒙**：同一个 Rust 引擎，手工看一次上方的 `JKZh`。

### SP-96 [P2] 乱序17：导入的码表按声母编的才有 形，别的写明原因
- **前提**：B0-双拼；**方案** 选"乱序17"；**辅助码** 选「导入的码表」。
- **操作**：导入一份按声母编的码表（`镇=jv`、`林=mm`、`钱=jd`、`打=fd`、`说=yh`、`河=dk`、`花=ch`、`地=tb`、`妈=nm`、`笑=vy`、`轻=ig`），看导入那一行的说明，打 Z S 看候选栏；再导入一份五笔的（`镇=qf`、`林=ss`、`钱=qg`、`打=rs`、`说=yu`、`河=ik`、`花=aw`、`地=fb`、`妈=vc`、`笑=tt`、`轻=lc`），同样看；方案改成"小鹤"，再看导入那一行，打 V F；最后导入只有 `镇=qf`、`林=ss` 两行的表，方案改回"乱序17"。
- **预期**：第一份：说明只写「已导入 3 个字…」，候选栏有 **形**。第二份：说明下面多一句「乱序17 上用不了：这份码表的字母不是按声母编的（自然码、鹤形、墨奇的是）」，乱序17 上没有 **形**，小鹤上有。方案是小鹤时导入那一行不写这句。两行的表认的字太少、看不出怎么编的，照样给 **形**，不写原因。「辅助码」的选择一直是「导入的码表」。
- **JVM**：`InputMethodSettingsScreenTest.theAuxCodeImportSaysWhyLuan17HasNone`、`RustAuxCodeTest.anImportIsCountedAndAFailedOneKeepsTheLast`；Rust `on_luan17_an_imported_table_not_coded_by_initials_offers_no_aux_code`、`a_table_of_initials_is_told_by_the_parts_it_names`；设备上不跑。

### SP-100 [P1] [共用] 九键双拼左列逐个定字母：abd 上屏 abd
- **前提**：B0-九键双拼（小鹤）。
- **操作**：依次点 a、b、d 所在的键，左列依次点 **A**、**B**、**D**，看候选栏第一个，按空格；再点 h e l l o 所在的键，左列点 **H**，看左列。
- **预期**：左列最后是这个键上的字母（大写）；定完 A B D 候选第一个是 `abd`，空格上屏 abd；hello 定了 H 后左列接着列 e 那个键的字母（有 **E**）。
- **JVM**：ime-eval `ColumnLettersUatTest.shuangpinsNineKeysTakeLettersOneByOne`；设备上留作冒烟（看左列的样子）。

### SP-109 [P1] 自己分组的键盘上打双拼：按键读出这个方案的音节，单独学
- **前提**：无（引擎级）。
- **操作**：用自己分组的键盘（17 键；一个字母在两个键上的也试）按每个方案打每个音节；在双拼上把「拟」选两次；看双拼 14 键、同一块键盘上的拼音；换一套分组再打。
- **预期**：每个音节都读得出，一个字母在几个键上时按哪个都行；「拟」只在双拼的这套分组上提前，双拼 14 键和同一块键盘上的拼音不变；「已学条目」里标「双拼 自己的分组」和方案，按键显示成字母（`bn ui`）；换了分组按新的读，没有这种布局时按键没有反应、不上屏私用区字符。
- **JVM**：Rust `a_layouts_own_groups_type_shuangpin_and_learn_apart`、`other_groups_make_shuangpins_own_keyboard_anew_and_none_swallow_its_keys`、`every_syllable_typed_in_every_scheme_reads_back_on_a_layouts_own_groups_by_each_key_of_a_letter`；ime-core `KindsTest.keysOfIsTheKeyboardEachGroupedKindWasTypedOn`；app `LearnedItemsFragmentTest.eachKeyboardsKindIsNamed`；设备上不跑。

### SP-110 [P1] 布局上缺双拼方案用的键时双拼用不了它
- **前提**：无（规则）。
- **操作**：看这几种布局在每个方案下双拼能不能选：26 个字母都在、没有 `;` 的 17 键；同一块加上 `;`；少了 v 的；26 个字母分在 6 个键上的（一个键最多 5 个字母，再少就放不下）；选着第一块时把方案换成微软、乱序17。
- **预期**：小鹤、自然码、首道能用前两块，微软只能用有 `;` 的，少了 v 的哪个都用不了，6 个键的能用（微软要有 `;`），乱序17 都用不了；换成微软后键盘是这块布局的底稿（18 键），换成乱序17 是它自己的键盘，换回小鹤仍是这块布局。拼音在这几块上照旧能用。
- **JVM**：Rust `a_scheme_fits_the_keys_that_have_all_of_its_own`、`a_layout_of_its_own_groups_is_shuangpins_where_every_key_of_the_scheme_is_on_it`、`a_grouped_layout_is_typed_by_its_own_groups_or_as_the_apps_keys`；设备上不跑。

### SP-111 [P1] 双拼用导入的 17 键（H 和 JK 并成一键）
- **前提**：B0-18键（自然码）；没导入过布局；「下载」里有 `uat/fixtures/layouts/uat-k17-1.0.layout`。
- **操作**：**设置 → 外观 → 布局 → + → 导入布局文件** 选它，点 **导入**；在「现在就用在」里勾 **双拼**，点 **确定**；回测试页，双拼下依次点 BN、IO、HJK、HJK（自然码 ni hk），看候选，点「你好」；看 **输入法 → 双拼 → 键盘**。
- **预期**：键盘第 2 行是 A、SD、FG、HJK、L 五个键。L 键上只写 L（只有微软双拼写 L;）。候选前 5 个里有「你好」，点了框里是「你好」。双拼的 **键盘** 写「UAT 17 键（自定义）」。
- **JVM**：app `GroupedKeyboardOwnGroupsTest.shuangpinTypesTheSampleOnCodesOfItsOwn`、`aSchemesKeyTheSampleLacksRefusesItAndDrawsTheBuiltInOne`；ime-core `KeyedKeyboardsTest.shuangpinsOwnCodesAreReadByItAloneAsTheLayoutsKeys`；Rust `a_layouts_own_groups_send_shuangpin_its_own_codes`；设备上留作冒烟。

### SP-112 [P1] 鸿蒙、iPhone：导入自己分组的布局打拼音和双拼
- **前提**：B0，鸿蒙或 iPhone；方案是小鹤。
- **操作**：设置 → 外观 → 布局，导入 web/theme-maker/examples/layouts/k17.layout，用在拼音和双拼上；回到框里拼音按 BN、IO、HJK、A、IO，点「你好」；切到双拼，按 BN、IO、HJK、XC（小鹤 ni hc），点「你好」；再切回拼音按一遍；收起键盘再打开，再按一遍。
- **预期**：两个输入法的键盘都是导入的 17 键；每次前五个候选里都有「你好」，点了上屏；没有按了没反应的键，也没有乱码。
- **iOS**：Rust `a_layouts_own_groups_are_typed_by_pinyin_and_shuangpin`（引擎读 iPhone 键盘送的键）；模拟器上手工看一次。
- **鸿蒙**：`Layouts.test.ets` 的 aGroupedLayoutIsPinyinsAnd双拼sBySchemeAndItsGroupsGoToTheEngine；模拟器上手工看一次。

### SP-113 [P0] 导入一个双拼方案文件，用它打字
- **前提**：B0-双拼；「下载」里有 `uat/fixtures/schemes/uat-xiaohe.txt`（小鹤的键位，ing 改到 `;`，没有名字）。
- **操作**：**输入法 → 双拼 → 我的双拼方案 → ＋ → 选文件** 选它，把名字改成「我的小鹤」，点 **导入**，「现在就用？」点 **使用**；回到框里打 n i h c，点「你好」；换一个框打 x `;`。
- **预期**：确认框画出三行键位（V 上写 zh 和 ui，`;` 上写 ing），名字先是文件名。加好后列表末尾是「我的小鹤」，写着「正在用」；**双拼方案** 的选项里也有它。框里是「你好」；键盘 L 右边有 `;` 键，x `;` 的候选里有「性」或「星」。
- **JVM**：`ShuangpinSchemesFragmentTest.aFileIsShownNamedKeptAndChosen`；Rust `an_imported_copy_types_as_the_apps_own_on_every_keyboard`、`a_file_is_looked_at_kept_and_chosen`、`a_scheme_written_and_read_back_types_every_syllable_as_before`、`the_same_file_has_the_same_id_on_every_phone`；设备上留作冒烟。
- **iOS**：SchemesHarnessTests.testAnImportedSchemeTypes、SchemesTests.testAddedUsedAndDeleted、界面 testSchemesPage；选文件手工看一次。
- **鸿蒙**：harness `aSchemeOfTheUsersOwnTypes`；选文件手工看一次。

### SP-114 [P1] [共用] 粘贴百度、搜狗的双拼文字
- **前提**：无（引擎级）。
- **操作**：把百度 `sp26.ini`、搜狗 `.ini`、fcitx5 `sp.dat` 和没有分段的「拼音=键」文字粘贴进 **＋ → 粘贴文字**。
- **预期**：都读得出：零声母的写法（`零声母=q`、`empty=O`、`=O*`）、`ue` 和 `ve` 两种写法都认；没用上的行列出来，别的照样导入。
- **JVM**：Rust `the_other_programs_files_read`；设备上不跑。

### SP-115 [P1] 现成的方案一点就加，0.4 时选着的自动就有
- **前提**：B0-双拼。
- **操作**：**我的双拼方案 → ＋ → 现成的方案**，点「搜狗」；再打开一次现成的方案；另外从 0.4 选着紫光的手机覆盖安装。
- **预期**：加上「搜狗」并问要不要现在就用；第二次的列表里没有搜狗。0.4 来的手机方案是紫光，列表里有它，打字照紫光的键位，以前学到的顺序还在。
- **JVM**：Rust `a_ready_made_one_is_added_with_a_tap_or_by_0_4s_setting`、`a_ready_made_one_keeps_libimes_name_and_types_before_it_is_added`；ime-core `SchemeMigrationTest.aUsersSchemeIsKeptZeroFoursAmongThem`；设备上不跑。

### SP-116 [P1] 用 ; 键的方案在各键盘上
- **前提**：无（引擎级）；方案把 ing 或 zh 放在 `;` 上。
- **操作**：看 **键盘** 的选项；在全键盘、18 键、九键上打带 `;` 的音节；选着 14 键时换成这个方案。
- **预期**：没有 14 键，选着的换成 18 键；全键盘有 `;` 键，18 键上它在 L 键，九键上是 1。`;` 当声母（zh 在 `;`）的方案也没有九键，`;` 打在最前面就是声母，不是分号。
- **JVM**：Rust `a_semicolon_scheme_and_the_ready_made_types_on_the_keys_it_has`、`a_file_is_looked_at_kept_and_chosen`、`no_nine_keys_where_a_semicolon_starts_a_syllable`；设备上不跑。
- **iOS**：SchemesHarnessTests.testAnImportedSchemeTypes。
- **鸿蒙**：harness `aSchemeOfTheUsersOwnTypes`、`Layouts.test.ets` 的 aSchemeOfTheUsersWithASemicolonIsOfferedWhat微软Is。

### SP-117 [P1] 坏文件：说清楚哪里不对，什么都不留
- **前提**：B0-双拼，加过一个方案。
- **操作**：依次选空文件、图片、1 MB 的文字、GBK 编码的文件、Rime 的 `.schema.yaml`、微软拼音的 `.reg`、漏了 ing 的、写了 `ch=,` 的。
- **预期**：每个都不导入，写明原因（漏了的写哪个韵母、哪些音打不出，键不对的写第几行；Rime 和 `.reg` 说那里面不是键位表）；粘贴的文字写错时，框和里面的字都还在；原来的方案和正在用的都不变，App 不退出。
- **JVM**：`ShuangpinSchemesFragmentTest` 的 whatIsNoSchemeSaysWhyAndNothingIsKept、aMistakeInWhatWasPastedKeepsIt；Rust `a_bad_file_changes_nothing`、`no_input_panics`、`what_cannot_be_typed_or_read_is_said`；设备上不跑。
- **iOS**：SchemesTests 的 testAFileThatIsNoSchemeIsToldAndNothingKept、testWhatIsWrongWithTypedTextIsSaidOverItAndUnusedLinesAfterIt；界面 testSchemesPage。

### SP-119 [P1] 改了键位，学到的顺序还在
- **前提**：B0-双拼，正用着自己的方案（小鹤的键位），`ni` 下把「拟」选到第一。
- **操作**：方案的菜单 **修改**，把 `ao=C` 改成 `ao=B`，保存；回到框里打 `ni`、`hb`；再改成漏一个韵母的，保存。
- **预期**：不用重启键盘，`hb` 是「好」；`ni` 第一个仍是「拟」。漏了韵母的存不了，写明原因，写的字还在。多写一行 `shi=i` 能存，存完说这一行没用上。
- **JVM**：`ShuangpinSchemesFragmentTest` 的 oneInUseEditedIsReadAgainAndAMistakeKeepsWhatWasTyped、whatFailsOrIsLeftOutIsSaidUnderItsOwnTitle；Rust `its_order_is_its_own_and_outlives_an_edit_and_a_delete`、`renamed_or_edited_it_keeps_its_id`、`an_edit_says_which_lines_it_could_not_use`；设备上留作冒烟。
- **iOS**：SchemesTests.testWhatIsWrongWithTypedTextIsSaidOverItAndUnusedLinesAfterIt；界面 testSchemesPage。

### SP-120 [P1] [共用] 删掉的方案再导入，学到的顺序回来
- **前提**：无（引擎级）。
- **操作**：在自己的方案下学一个顺序，删掉方案，看 **已学条目**，再导入同一个文件。
- **预期**：删掉后已学条目标着「我的小鹤（已删除）」，还能忘掉；再导入后顺序和删掉前一样。
- **JVM**：Rust `deleted_and_imported_again_it_is_the_same_scheme_edited_or_not`、`its_order_is_its_own_and_outlives_an_edit_and_a_delete`；设备上不跑。

### SP-121 [P1] 小鹤 17 键的布局，键上写着声母韵母
- **前提**：B0-双拼（小鹤）；「下载」里有 `web/theme-maker/examples/layouts/xiaohe17.layout`。
- **操作**：导入它，用在双拼和拼音上；看键；打小鹤 ni hc；方案换成自然码再看键；换到拼音看键。
- **预期**：键上两行，VB 键是 `VB` 和 `zh ui in`（下一行小一号，不出键的边）；换成自然码后第二行跟着变；拼音下只有字母。`ni hc` 出「你好」。在 0.8.0 上导入时说读不进来（它认不得 `{sp-keys:…}`，还没看到要的版本），不导入；0.8.1 起遇到更新的 App 才有的写法，说的是要更新 App。
- **JVM**：`GroupedKeyboardOwnGroupsTest.theSchemesFinalsAreOnTheKeysWhile双拼IsTyped`、`CustomKeyboardTest.theNineKeysShowTheSchemesFinalsWhile双拼IsTyped`、Rust `a_later_builds_binding_asks_for_an_update`；Rust `a_key_of_several_letters_shows_what_double_pinyin_has_on_them`、`a_later_builds_binding_asks_for_an_update`；设备上留作冒烟。

### SP-122 [P1] [共用] 备份里的方案恢复到另一个平台
- **前提**：一台手机上有两个自己的方案、正用着其中一个，学过顺序。
- **操作**：**备份全部**，在另一个平台、已经有一个别的方案的手机上恢复；再把同一份备份在 0.8.0 上恢复。
- **预期**：两边的方案合在一起，编号相同的用备份里的，正在用的方案和学到的顺序都在；两个方案同名的，后来的名字加编号。手机上快满 20 个时先恢复备份正在用的那个；它恢复不了（放不下、读不出）时，**双拼方案** 这一项也不恢复，并说明。0.8.0 上能恢复：方案跳过并说明，双拼用手机上原来的方案，其余照常。
- **JVM**：Rust `the_schemes_of_a_backup_join_the_phones_and_take_the_place_of_their_own`、`a_backup_from_before_the_schemes_leaves_the_phones_and_twenty_are_the_most`、`the_scheme_a_backup_types_with_comes_first_or_its_setting_stays_behind`、`a_restored_schemes_name_is_numbered_where_another_has_it`、`a_backup_0_8_0_wrote_is_restored_whole`；设备上不跑。

### SP-123 [P1] 删掉正在用的方案
- **前提**：B0-双拼，正用着自己的方案；另做一次：正用着改过键位的「搜狗」（现成的方案）。
- **操作**：方案的菜单 **删除**，看问的话，点 **删除**；回到框里打 ni hc。
- **预期**：问的时候写明正在用它、删掉后换回小鹤、学到的顺序留着；删掉后双拼方案是小鹤，打得出「你好」，键盘上方没有提示。「搜狗」删掉后不会自己回来，在 **现成的方案** 里又能加，加回来是它本来的键位。
- **JVM**：`ShuangpinSchemesFragmentTest` 的 oneInUseDeletedGoesBackToXiaohe、aReadyMadeOneInUseDeletedIsGoneWithItsEdits；Rust `deleted_or_broken_xiaohe_stands_in_and_says_so`、`a_ready_made_one_in_use_is_deleted_for_good_once_xiaohe_is_chosen`；设备上不跑。
- **iOS**：SchemesTests 的 testAddedUsedAndDeleted、testAReadyMadeOneInUseIsDeletedForGood；界面 testSchemesPage。
- **鸿蒙**：harness `aReadyMadeSchemeInUseIsDeletedForGood`。

### SP-124 [P1] iPhone：不开完全访问也用自己的方案
- **前提**：iPhone，不开 **允许完全访问**；App 里加了「搜狗」并选用。
- **操作**：在备忘录里用双拼打 ni hk；到 App 里把 `ao=K` 改成 `ao=C`；回备忘录换一个框打 ni hc。
- **预期**：两次都有「你好」，键盘上有 `;` 键；改过后不用重新装或重启。
- **iOS**：FullAccessHarnessTests.testAnOwnSchemeTypesWithoutFullAccess；设备上手工看一次。

### SP-125 [P1] 从文件管理器、聊天里打开 .youmosp
- **前提**：安卓或 iPhone；另一个 App 里有一个 `.youmosp` 文件（用 **存为文件** 做的）。
- **操作**：点开它，选幽默输入法；看确认框，取消；再点开一次，导入。
- **预期**：直接到 **我的双拼方案** 的确认框，画着键位；取消后什么都没加；导入后在列表里。点开 `.ini` 时不会列出幽默输入法；`.txt` 会列出（那是词库的类型），里面是双拼方案（第一行 `[方案]`）时在安卓上也到这里。安卓上确认框开着时转屏，框和改过的名字都还在。
- **Rust**：`a_theme_by_its_first_entry_a_layout_by_its_root_then_by_their_names`（`youmo-backup` 的 `opened_file`，按内容和名字认）。
- **JVM**：`ShuangpinSchemesFragmentTest.aFileOpenedFromAnotherAppIsAskedAboutAgainWithThePageMadeAgain`；设备上留作冒烟。
- **iOS**：SchemesTests.testOnlyItsOwnFilesAreOpenedFromOutside；设备上手工看一次。

### SP-126 [P1] [共用] 18 键、14 键、九键和自己分组的键盘上打双拼：看点在键的哪一边，点偏到旁边的键也纠
- **前提**：无（引擎级）。
- **操作**：小鹤，自己分组的 17 键（UI 一个键，H 和 JK 并成一键）。依次点 T、UI：UI 点正中、点最左边、点最右边；HJK 点正中、点最右边；点 TY 的最右边再点 L（要的是 UI）；上下叠字母的键点上半、下半；同一个字母在几个键上的，各按一次；布局写了 `lean="off"` 的键点在边上；布局挨着功能键、空档的键点在边上。再用自然码在 App 自带的 14 键、18 键上：依次点 BN 和带 I 的键（14 键是 UI，18 键是 IO），都点正中、都点最左边、都点最右边；九键点 WXYZ、TUV：都点中间，WXYZ 点最左边、点最右边；切到拼音再点一次。
- **预期**：点正中时「突」「提」这些音谁也不多扣，和不看位置时一样；点最左边 tu 在前，点最右边 ti 在前；三个字母的键按离得最近的排；点偏到旁边的键上时那个键也能读出，靠点的地方近的字母略优先；叠着写的看上下；`lean="off"` 的键不看；功能键和空档不当成字母键。App 自带的 18 键、14 键上点正中和不看位置时一样；都点最左边时 bi 的字比都点最右边时靠前，都点最右边时 14 键 ni、18 键 nuo（IO 的右边是 O）的字比都点最左边时靠前，谁排第一不定；九键依次是和不看位置时一样、wu 在前、zu 在前；拼音不读双拼的键；九键在快速输入里不管点在哪一边都算这个数字。
- **JVM**：Rust `shuangpin_on_a_layouts_own_groups_weighs_the_letters_of_a_key_by_where_it_was_tapped`、`shuangpin_on_a_layouts_own_groups_weighs_the_key_slipped_to_a_little`、`a_letter_on_two_keys_or_under_another_is_weighed_on_the_key_tapped`、`a_slip_costs_as_little_on_the_apps_grouped_keys_as_on_a_layouts_own`、`a_function_key_or_a_gap_beside_a_key_is_no_neighbour`、`where_a_shuangpin_tap_fell_on_a_layouts_own_key_picks_the_letter`、`where_a_shuangpin_tap_fell_on_the_apps_grouped_keys_picks_the_letter`、`shuangpins_nine_keys_send_where_across_the_digit_the_tap_fell`、`shuangpins_taps_are_read_as_pinyins_of_the_same_place`、`a_tap_on_shuangpins_groups_is_weighed_by_the_schemes_letters`；设备上不跑。键盘发出落点见 PY-152。

### SP-127 [P1] [共用] 连按了两下、漏按、按反的键，各自打开了就当按对的读
- **前提**：无（引擎级）。连按两下、漏按、按反三种各是一个开关，都是关的；下面除了最后一步都先打开。
- **操作**：全拼（全键盘、18 键、14 键、九键、自己分组的 17 键）、小鹤（同样五种，加乱序17）、注音九键和注音全键盘，一个键一个键地打，不用管点在键的哪里：
  - 连按两下：全拼 `nnihaoma`、`nihaooma`，小鹤 `nnihcma`、`nihccma`；漏按：`nihoma`，`nihma`、`nicma`；按反：`inhaoma`、`nihoama`、`nhiaoma`，`nichma`、`nhicma`；注音照「ㄋㄧㄏㄠㄇㄚ」同样各打错一处。
  - 每一种先选「你」、先选「你好」各一次；全键盘以外从音节条依次点最上面的音节，再退格退回来；点编码行的一个音节换字，再退格。
  - 小鹤全键盘上光标从末尾往左一格一格走，编码行显示拼音和显示双拼按键各走一次；在 `hcc`、`hhc` 的中间插一个键、退格。
  - 小鹤打 `aa`、`dada`、`uuuu`；全拼滑行打 `nnihao`；三个开关全关，各打一次。
- **预期**：读出「你好吗」，编码行和打对时一样，只是纠过的音节颜色淡一些（跨两个音节按反的，两个都淡）；学到的编码和打对时一样。先选的词把它显示的键都带走，剩下的和打对时一样；跨两个音节按反的，前一个字单独在候选里时（全键盘开着简拼）选它，后一个字也还完整。音节条给的就是编码行上的音节，点完什么都不剩，退回来键还是原来按的顺序。光标：连按两下的停在第一下前面，漏了后一个键的停在按了的那个键后面，漏了前一个键的、同一音节里按反的中间不停；退格删的是真正最后按的键。`aa`、`dada`、`uuuu` 每两个键读一个音节；滑行打的不改；全关时和没有这个功能时一模一样。正在打的最后一个音节不当漏了键。
- **JVM**：Rust `shuangpin_keys_pressed_twice_left_out_and_swapped_are_read_as_meant`、`keys_pressed_twice_left_out_and_swapped_show_and_are_learned_as_meant`、`a_word_picked_first_takes_all_the_keys_it_is_shown_for`、`a_character_picked_whose_last_key_is_after_the_next_ones_first_leaves_the_next_whole`、`the_syllable_bar_offers_the_syllables_shown_over_all_their_keys`、`a_syllable_tapped_is_changed_alone_over_keys_swapped_with_the_next`、`the_cursor_in_a_shuangpin_syllable_is_where_a_key_can_go_in`、`keys_go_in_and_out_at_the_cursor_as_they_were_pressed`、`letters_glided_or_chosen_are_read_as_they_are`、`a_key_pressed_twice_shows_once`；设备上不跑。

### SP-130 [P1] [共用] 双拼编码行里的光标停在声母和韵母之间
- **前提**：B0-双拼。
- **操作**：小鹤打 `uhuh`（shang shang），在空格上一格一格往左滑（或按 ←）到开头，看每一格光标在哪；退到第二个音节中间，按退格，再按 `v`；点编码行里 `sh`、`ang` 的各个字母之间。换自然码、微软、首道、乱序17，18 键、14 键、九键和自己分组的键盘各打几个；零声母的 an、ang、e、er、ou 也打；开着「编码行显示双拼按键」再看一次。
- **预期**：每一格停在一个键后面：`shang sh|ang`、`shang| shang`、`sh|ang shang`、开头。退格删的是第二个 `u`，按 `v` 后是 `shang zh|ang`。点在声母或韵母的字母中间，光标到近的那一头。第一个键就是元音的（小鹤 `ah`）停在 `a|ng`；第一个键只占位的（微软 `oh`、首道 `ue`）不显示字母，停在音节前面（`ni |ang`），这个音节在最前面时少停一格。`aa` 这类只显示一个字母的中间不停。显示双拼按键时停在两个键之间（`u|h`）。
- **JVM**：Rust `after_the_first_key_the_cursor_is_after_the_initial_whatever_two_keys_type`、`a_step_stops_after_each_key_where_the_pinyin_has_a_place_of_its_own_for_it`、`a_tap_goes_between_the_keys_or_to_the_nearer_end_of_what_one_key_shows`、`keys_and_backspaces_at_the_cursor_change_the_key_it_is_after`、`every_syllable_of_every_scheme_on_every_keyboard_has_its_first_key_after_its_initial`；设备上不跑。

### SP-131 [P1] [共用] 辅助码直接接着打：打完拼音再打一个字母，是最后一个字的辅助码
- **前提**：无（引擎级）。小鹤双拼，**辅助码直接接着打** 开着；词库和码表用测试自带的（双 yy、霜 yx、拼 fk、频 dy、品 kk、法 dt）。
- **操作**：打 `ulpb`，再打 `f`，看候选和编码行；选「双拼」。重打 `ulpbd`（「频」的码是 d 开头，「的」也是 d）。重打 `ulpbq`。
- **预期**：打 `f` 后「双拼」第一，编码行 `shuang pin ·f`，它上方写着码；选了以后什么都不剩，学到的编码是 `ulpb`。`ulpbd` 第一个还是平常的，「双频」第二，编码行没有 `·`。`ulpbq` 哪个字都对不上，和没开这个设置时一样。
- **JVM**：Rust `a_letter_after_the_syllables_is_the_last_characters_code`、`the_characters_shown_stay_and_another_waits_in_second_place`、`a_code_no_character_has_changes_nothing`、`what_is_learned_is_the_pinyins_without_the_code`。

### SP-132 [P1] [共用] 辅助码直接接着打：打两个字母，⌫ 一个个删，接着打下一个字恢复原样
- **前提**：同 SP-131。
- **操作**：打 `ulpbkk`；重打 `ulpbf`，按 ⌫，再打 `f`、`a`，再按 ⌫。重打 `ulpb'f`、`ul'pbf`。打 `ulpbf`，按 ← 一下，再按 →；选「霜」。
- **预期**：`ulpbkk` 第一个的末字是「品」，编码行 `shuang pin ·kk`。⌫ 后是 `shuang pin`；打 `fa` 后「双拼法」第一，编码行 `shuang pin fa`；再 ⌫ 回到 `shuang pin ·f`。分词键后面只有一个 `f` 时当拼音，`ul'pbf` 的 `f` 是码。光标不在末尾时没有 `·`，回到末尾又有。选「霜」后剩下的「拼」第一，编码行 `霜pin ·f`。
- **JVM**：Rust `two_letters_are_the_code_where_they_read_no_worse_as_pinyin`、`backspace_takes_the_last_key_and_the_next_syllable_goes_on`、`the_separator_ends_the_code`、`the_cursor_in_the_row_reads_the_keys_as_pinyin`、`a_piece_picked_leaves_the_rest_with_its_code`。

### SP-133 [P1] [共用] 「形」和「辅助码直接接着打」各开各的
- **前提**：无（引擎级）。辅助码选自然码。
- **操作**：**候选栏显示「形」**、**辅助码直接接着打** 四种开关组合，各打 `ulpbf`，按 ⌫，再按 `` ` ``。两个都开时打 `ulpb`，点 **形**，打 `y`。全拼、双拼的每种键盘关着它各打几个键，和辅助码选「关」时比；注音开着、关着各打几个键。
- **预期**：接着打开着才有 `·f`；「形」开着才有 **形** 按钮，`` ` `` 才点亮它，关着时 `` ` `` 是标点。点亮 **形** 以后打的 `y` 是第一个字的码，「双拼」留下。关掉「直接接着打」，每种键盘都和没有码表时一模一样；注音开不开都一样。
- **JVM**：Rust `each_way_into_the_code_is_switched_for_itself`、`while_the_form_key_is_lit_the_code_is_typed_there`、`off_every_keyboard_shows_what_it_does_without_a_table`、`zhuyin_has_no_code`、`shuangpins_last_keys_are_the_code_without_the_form_key_where_the_setting_says`。

### SP-134 [P1] [共用] 我的双拼方案里的键位图：乱序17 画它自己的键盘，字不叠到别的键上
- **前提**：B0。
- **操作**：**输入法 → 双拼 → 我的双拼方案**，看自带的五种，翻到最下面的乱序17；再导入一个一个键上有四个以上韵母的方案，看确认框。
- **预期**：乱序17 是三行 17 个键，和打字的键盘一样排、键面一样写（第一行 HP、Sh、Zh、B、X、MS），键的字下面是韵母（HP 下面 a、ia、ua）；其余四种是全键盘。每个键的韵母一行一个，都在自己的键里，不压到下面一行的键；有一个键放得多，整张图的键就都高一些。
- **JVM**：SchemeMapViewTest.whateverAKeyHoldsStaysInIt、Rust `luan17_is_drawn_as_the_keyboard_it_is_typed_on`。

### SP-140 [P1] [共用] 辅助码直接接着打：能用「形」的键盘都能用
- **前提**：无（引擎级）。**辅助码直接接着打** 开着，词库和码表用测试自带的（双 yy、拼 fk 和 gv、品 kk、发 ff）。
- **操作**：全拼打 `shuangpinf`，双拼（小鹤）打 `ulpbf`，26 键、18 键、14 键、九键和自己分组的键盘各打一遍，再按 ⌫。双拼换乱序17，打双拼两个字再按 CF；码表换成按字形编的再打一次。
- **预期**：每种键盘上「双拼」都排第一，编码行 `shuang pin ·f`，⌫ 一下回到 `shuang pin`；辅助码选 **导入的码表** 也一样。乱序17 的编码行是 `·CF`，候选上方写要按的键 `CFJK`；按字形编的码表在乱序17 上没有 `·`，和「形」一样。
- **JVM**：Rust `the_code_is_typed_straight_on_wherever_there_is_an_aux_code`、`a_table_imported_is_read_too`、`on_luan17_the_code_goes_by_the_initials_on_the_keys`；设备上不跑。

### SP-141 [P1] [共用] 辅助码直接接着打：全拼多打的字母能接成更长的音节时，两种都给
- **前提**：同 SP-140，全拼。
- **操作**：打 `ping`，看第一、第二个候选，选「拼」；重打 `pingv`，按两下 ⌫。打 `shuangpinf` 后按 ← 再按 →；点亮 **形** 再退出；重打 `shuangpin'f`。九键打 `644`（「你」的码是 h）；重打 `64`，从左边一列点 `ni`，再打 `4`。
- **预期**：`ping` 第一个还是「平」，「拼」第二、上方写 `gv`，编码行没有 `·`；选了「拼」什么都不剩，学到的是 `pin`。`pingv` 的「拼」第一，编码行 `pin ·gv`，⌫ 先回到 `ping`。光标不在末尾、点亮 **形**、分词键后面，都只当拼音。九键 `644` 的编码行是 `ni ·h`；从左边一列点了 `ni` 再打 `4`，是下一个字的拼音，`ni'h`。**漏按的键** 开着，`zhogk` 选了「中」（码 kk），学到的读音是 zhong。
- **JVM**：Rust `a_key_that_makes_a_longer_syllable_is_that_first_and_the_code_second`、`in_full_pinyin_the_keys_are_the_code_at_the_end_alone`、`a_syllable_a_key_short_before_the_code_is_learned_as_without_it`、`after_a_syllable_taken_off_the_bar_a_key_is_pinyin`；设备上不跑。
