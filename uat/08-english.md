# 08 英文

区域代号 `EN`。前提里的 **B0-英文**：B0，然后点地球键切到英文（空格键上写着"英文"）。

### EN-01 [P0] [共用] 打对的词，候选最左就是它
- **前提**：B0-英文。
- **操作**：点 h e l l o。
- **预期**：候选栏最左是「hello」；右边是以 hello 开头的其他词，也可以有按偏一两个键时可能想打的词（如 yellow，见 docs/other-input-methods.md「英文」）。
- **JVM**：`OtherInputMethodsUatTest.englishTheWordTypedIsFirst`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### EN-02 [P0] 空格自动改正拼错的词，后面加空格
- **前提**：B0-英文。
- **操作**：点 t e h，点空格。
- **预期**：打字时候选最左是「the」，紧挨着右边是你打的「teh」；点空格后框里是「the 」。
- **JVM**：`OtherInputMethodsUatTest.englishSpaceCorrectsAMisspellingASpaceAfterIt`（:lib:ime-eval:uatTest，真数据）；设备上留作冒烟（看胶水）。

### EN-03 [P1] [共用] 补撇号
- **前提**：B0-英文。
- **操作**：点 d o n t，点空格。
- **预期**：框里是「don't 」。
- **JVM**：`EnglishUatTest.theApostropheAdded`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### EN-45 [P1] [共用] 接着已经上屏的半个词往下打：照打的上屏，不当成另一个词改
- **前提**：B0-英文。
- **操作**：点 i n f o r m，点空格，点一次 ⌫（删掉自动加的空格），点 a t i o n，点空格；清空，打 tax 空格，⌫，点 i，点空格；清空，打 inform 空格 hello 空格，点到 inform 后面，点 a t i o n，点空格。看 **英文词库**。
- **预期**：依次是「information 」「taxi 」「information hello 」，没有「informaction」「taxI」；英文词库里没有「ation」。
- **JVM**：Rust `the_rest_of_a_word_finished_after_it_was_put_in_stays_as_typed`、`a_word_given_back_with_the_cursor_behind_it_is_gone_on_with`、`a_phrase_ending_in_a_letter_is_gone_on_with`（点回改过的词换回原词、自定义短语上屏后接着打）、`a_word_after_one_enter_put_in_is_corrected_with_nothing_told_between`、`what_enter_left_behind_in_a_sensitive_field_is_not_before_the_next_word`（回车以后的词照常改正，前面不多空格）；设备上不跑。

### EN-46 [P1] [共用] 九键在句子中间打词先出小写，名字照本来的写法
- **前提**：B0-英文，英文的 **键盘** 选「九键」，**句首自动大写** 关着。
- **操作**：打 I 空格、saw 空格，按 6 2 9，看候选；删光这三下，按 4 6 6 4 5 3；删光，点一下 Shift 再按 6 2 9。清空，打 tell 空格，按 8 7；清空，打 from 空格 the 空格，按 8 7。
- **预期**：依次最先是「may」（May 在它后面）、「Google」；按了 Shift 是「May」；tell 后面是「us」，from the 后面是「US」。
- **JVM**：Rust `a_word_on_the_nine_keys_is_in_lower_case_first_and_a_name_as_it_is_written`、`the_words_before_choose_the_capital_on_the_nine_keys_and_a_pair_keeps_the_likelier_ones_place`；设备上不跑。

### EN-47 [P1] [共用] 关掉句首自动大写，句首联想的词是小写，名字除外
- **前提**：B0-英文，**句首自动大写** 关着（基线）。
- **操作**：打 ok，连按两下空格（「ok. 」），看联想；到英文设置打开 **句首自动大写**，回来再打一遍。
- **预期**：关着时联想是小写的 the、this、it，只有 I 还是大写；打开后都是大写开头（The、This）。
- **JVM**：Rust `a_word_predicted_at_a_sentences_start_has_a_capital_by_the_setting_a_name_its_own`、`the_sentence_capitals_setting_reaches_the_engine`、`KotlinHostTest.theSentenceCapitalsSettingIsToldAtTheNextKeyWithNothingTypedAndAfterARestart`（安卓：键盘开着时改，下一次没打着字的按键就告诉引擎）；鸿蒙 `BoardsHarness/theSentenceCapitalsSettingIsToldToEachEngine`（键盘开着时关掉、引擎重开以后）；设备上不跑。

### EN-04 [P0] 改错了马上退格恢复原样，以后不再改；在英文词库里能恢复
<!-- learning: U-31 D11 C13 -->
- **前提**：B0-英文。
- **操作**：点 t e h，点空格（变成 the）；马上点 ⌫；再点空格；然后再打一次 t e h 空格。再打开 **输入法 → 英文 → 英文词库**，找「teh」，点它选 **恢复自动改**；回测试页清空，切到英文，打 t e h 点空格；马上点 ⌫，再点三次 ⌫ 删光，打 a d n 点空格。
- **预期**：退格后框里恢复成「teh」；最后一次打 teh 空格不再被改，框里末尾是「teh 」。英文词库的列表里有「teh」，标着不再自动改；恢复后 teh 空格又变成「the」；删光后打的 adn 照常改成「and 」，英文词库里没有「adn」。
- **JVM**：`OtherInputMethodsUatTest.englishBackspaceRightAfterACorrectionUndoesItForGoodUntilRestored`（:lib:ime-eval:uatTest，真数据：打字和词库这一半）、`WordsPagesUatTest.anEnglishWordNoLongerCorrectedIsMarkedAndCorrectedAgainOnATap`（英文词库里 teh 标着不再自动改，点它选恢复自动改，引擎被告知、标记没了）、Rust `only_the_word_given_back_stays_uncorrected_another_typed_in_its_place_does_not`（删光后打的另一个词）；设备上不跑。
- **iOS**：打字的几步到第二次 teh 不再改为止，再打 adn，仍改成「and 」：FlowsUatHarnessTests.testACorrectionTakenBack；英文词库里点「teh」选 **恢复自动改**：`ios/tools/sim-test.sh` 的 testEnglishWords。

### EN-06 [P1] [共用] 打标点时空格移到标点后面
- **前提**：B0-英文。
- **操作**：点 h i，点空格（得到「hi 」），点底排的 **.**（句号键）。
- **预期**：框里是「hi. 」，句号紧贴单词，空格在句号后面。
- **JVM**：`EnglishUatTest.aMarkTakesTheSpaceAfterIt`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### EN-07 [P1] [共用] 连按两下空格打出句号
- **前提**：B0-英文。
- **操作**：点 o k，快速点两下空格。
- **预期**：框里是「ok. 」。
- **JVM**：`EnglishUatTest.twoSpacesAFullStop`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### EN-08 [P1] [共用] 下一个词的联想
- **前提**：B0-英文。
- **操作**：点 t h a n k，点空格，看候选栏。
- **预期**：栏上给出下一个词的联想（例如「you」）。
- **JVM**：`EnglishUatTest.theNextWordPredicted`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### EN-09 [P0] 句首自动大写
- **前提**：B0-英文，到英文设置里打开 **句首自动大写**（基线关着），点「句子」框。
- **操作**：点 h i，点空格，点 **.**，再点 o k。
- **预期**：开头的 h 自动大写成「Hi」；句号之后的 o 也自动大写：框里是「Hi. Ok」（或候选最左是 Ok）。
- **JVM**：`EnglishCapsUatTest.aSentencesFirstLetterIsACapital`（Robolectric，KeyboardHarness）；设备上不跑。

### EN-10 [P1] 用户名、网址框不自动大写
- **前提**：B0-英文，点「网址」框。
- **操作**：点 a b c。
- **预期**：打出的是小写「abc」，Shift 没有自己亮起。
- **JVM**：`EnglishCapsUatTest.anAddressFieldGetsNoCapitals`（Robolectric，KeyboardHarness）；设备上不跑。
- **iOS**：BoardsUatHarnessTests.testEnglishInEachKindOfField。

### EN-11 [P1] [共用] 过后点回被改的词换回原词，以后也不再改
<!-- learning: U-31 -->
- **前提**：B0-英文。
- **操作**：点 y o u m o，点空格（被改成别的词 X）；接着打 h i 空格；点回 X 这个词里，看候选，点原样的「youmo」；把光标移到末尾，再打 y o u m o 点空格。
- **预期**：光标落进 X 时候选第一个是「youmo」；换回后框里是「youmo hi 」；最后一次空格上屏的是「youmo」，没有被改。
- **JVM**：`EnglishUatTest.aCorrectionTappedBackIntoAndUndoneIsNotMadeAgain`（:lib:ime-eval:uatTest，真数据；youmo 被改后光标放到改出的词末尾、重新告诉引擎，候选第一个是 youmo，选回后再打不改）；设备上不跑。

### EN-12 [P1] [共用] 英文词库里加的词不会被改
- **前提**：B0-设置，**输入法 → 英文** 的齿轮 → **英文词库**，添加 `qwzx`。
- **操作**：回测试页切到英文，打 q w z x 空格。
- **预期**：框里是「qwzx 」，没被改；打 q w z 时候选里有 qwzx。
- **JVM**：`EnglishUatTest.aWordAddedIsNotCorrected`（:lib:ime-eval:uatTest，真数据）；设备上不跑。
- **iOS**：英文词库里加词、不是单词的不收、选几个忘掉再撤销，两个入口是同一页：`ios/tools/sim-test.sh` 的 testEnglishWords。

### EN-13 [P1] 网址、邮箱、密码框里不提示也不改
- **前提**：B0-英文，点「邮箱」框。
- **操作**：点 t e h。
- **预期**：t、e、h 直接上屏，候选栏没有提示。
- **JVM**：`EnglishUatTest.anEmailFieldNeitherSuggestsNorCorrects`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### EN-14 [P1] 应用说了不要提示的输入框里照常提示和改正
- **前提**：B0-英文，点「不要提示」框。
- **操作**：点 t e h，点空格。
- **预期**：候选栏有「the」，框里是「the 」：和普通输入框一样提示和改正（只有网址、邮箱、密码框和终端不提示，EN-13、EN-41）。
- **JVM**：`EnglishUatTest.aFieldAskingNoSuggestionsGetsWordsAsAnyOther`（:lib:ime-eval:uatTest，真数据）；设备上见 EN-41。

### EN-15 [P1] [共用] 关掉单词提示
- **前提**：B0-设置，英文设置里关掉 **单词提示**。
- **操作**：回测试页切到英文，点 t e h，点空格。
- **预期**：字母直接上屏，没有候选；框里是「teh 」。
- **JVM**：`EnglishUatTest.suggestionsTurnedOff`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### EN-19 [P1] 不要提示的输入框里、关掉单词提示时也能划词
- **前提**：B0-英文，在 **在键上划** 里选 **滑行输入**，点「不要提示」框。
- **操作**：划 h-e-l-l-o。再到英文设置里关掉 **单词提示**，回测试页在普通框里划 h-e-l-l-o。然后在这个框里清空，打 abc，再划 h-e-l-l-o，接着按一下退格；再划 h-e-l-l-o，接着打 `,`。
- **预期**：前两次框里都是「hello 」（基线关着句首自动大写），没有方块、问号之类的怪字符，也不会什么都没打上。打 abc 后划出的是「abc hello 」（有空格，不粘连）；按退格后整个「 hello 」删掉，剩「abc」；再划后打逗号，是「abc hello, 」（空格移到逗号后面），候选栏不出联想词。
- **JVM**：`KeyboardFieldsUatTest.aNoSuggestionsFieldAndSuggestionsOffStillGlide`（两种情况都交出一次划词）、`EnglishUatTest.aGlideInANoSuggestionsFieldAndWithSuggestionsOffTypesTheWord`（:lib:ime-eval:uatTest，两次都是「hello 」；关掉单词提示后打 abc 再划是「abc hello 」，退格剩「abc」，再划打逗号是「abc hello, 」）；设备上照跑（候选栏不出联想词只在设备上看）。

### EN-21 [P1] 要求大写的框里划词：句首大写，专名和 I 保持大写；手动 ⇧ 也大写
- **前提**：B0-英文，到英文设置里打开 **句首自动大写**（基线关着），在 **在键上划** 里选 **滑行输入**，点「句子」框（这个框要求句首大写），Shift 关着。
- **操作**：清空，划 h-e-l-l-o，再划 l-o-n-d-o-n；打 `.` 和空格，划 i-m（i'm）。清空，打 `so ` 再划 i-m；到英文设置里关掉 **句首自动大写**，回来在「不要提示」框打 `ok ` 再划 i-m；在这个框清空，点一下 ⇧，划 h-e-l-l-o。
- **预期**：框里是「Hello London. I'm 」：句首键盘自动打开 Shift，划出的第一个词大写；London 是词本身带的大写，句中照样保留；i'm 划出来是「I'm」，和点出来的一样。句中 Shift 关着时也一样：「So I'm 」（句首的 s 照常自动大写，I'm 在句中也大写）；关掉句首自动大写后是「ok I'm 」，不是「i'm」。点 ⇧ 后划的是「Hello 」（Shift 开着时首字母大写）。
- **JVM**：`EnglishCapsUatTest.aGlideTakesShiftWhereTheFieldAsksACapitalOrItIsPressed`（键盘何时带 Shift）+ `EnglishUatTest.aGlideTakesShiftAWordsOwnCapitalAndI`（引擎的大写）；设备上不跑。

### EN-26 [P1] 在候选里点原样的词，算改回过一次
<!-- learning: U-31 D11 -->
- **前提**：B0-英文。
- **操作**：打 t e h，点候选里原样的「teh」上屏；再打 t e h，点空格。
- **预期**：最后一次 teh 空格不再被改，框里末尾是「teh 」（有改正时点原样的词，和上屏后退格改回一样，见 EN-04、docs/other-input-methods.md）；英文词库的"不再自动改的词"里有 teh。只是打过几次、没改回过的词照样会被改，这一条由 Rust `a_word_typed_twice_is_corrected_still_and_one_a_correction_was_taken_back_from_is_not` 管，设备上打不出"不经改正就上屏的 teh"。
- **JVM**：`EnglishUatTest.theWordAsTypedPickedCountsAsACorrectionTakenBack`（:lib:ime-eval:uatTest，真数据：打字和词库这一半）、`WordsPagesUatTest.anEnglishWordNoLongerCorrectedIsMarkedAndCorrectedAgainOnATap`（英文词库里 teh 那一行写着不再自动改）；设备上不跑。


### EN-27 [P0] 屏蔽一个英文词：不再补全、不再改成它，设置里恢复
<!-- learning: U-82 -->
- **前提**：B0-英文。
- **操作**：打 t h，长按候选里的「the」，看菜单，选 **屏蔽**，确认；清空，打 t h；再打 t h w，按空格；然后在 **词库与短语 → 用户词库 → 屏蔽的词** 里恢复「the」，再打 t h w，按空格。再打 i p h o n e，长按候选「iPhone」屏蔽，看屏蔽的词里它那一行。句首（Shift 亮着）打 H e l，长按候选「Hello」屏蔽，再打 h e l。
- **预期**：菜单里有 **屏蔽**；屏蔽后 t h 的候选里没有「the」，`thw` 空格不再改成「the 」（改成下一个最可能的词，比如 they）；屏蔽的词里列着「the」（没有拼音），那一行写「英文 · 全小写的词不分大小写屏蔽」；「iPhone」那一行写「英文 · 只屏蔽这样写的大小写」；恢复后 t h 下又有「the」，`thw` 空格又改成「the 」；句首屏蔽的「Hello」记成「hello」，当场不见，h e l 下也没有「hello」。屏蔽前长按英文候选、点屏蔽后，词确实被屏蔽（英文候选的长按动作以前走不到引擎：见下面 JVM）。原样打的那个候选（最左边紧挨着的 th）长按没有屏蔽。
- **JVM**：Rust `an_english_word_blocked_is_not_completed_till_unblocked_in_the_settings`（屏蔽后点提示条的撤销，词又补全）、`a_word_shown_with_the_capital_typed_is_blocked_as_it_is_written`、`a_word_offered_or_glided_with_a_sentence_starts_capital_is_blocked_as_it_is_written`（句首、全大写、九键、联想、滑行）、`EnglishUatTest.aWordBlockedIsNoLongerCompletedNorCorrectedTo`（:lib:ime-eval:uatTest，真数据，经宿主的长按动作）。设备上跑过（2026-11-08，emulator-5574）。

### EN-28 [P1] [共用] 九键的首词、滑行的其他词也能屏蔽
<!-- learning: U-82 -->
- **前提**：B0-英文；九键那步切到英文九键，滑行那步在 **通用输入** 的 **在键上划** 里选 **滑行输入**。
- **操作**：九键按 8 4 3，长按候选「the」选 **屏蔽**；清空再按 8 4 3。全键盘划 h-e-l-o（上屏「hello 」），长按候选里的「help」选 **屏蔽**，再点剩下的另一个词；再划一次，长按第一个候选「hello」。
- **预期**：843 的「the」能屏蔽，之后 843 不再给「the」；「help」从候选里消失，其余还在，点的词替换掉「hello 」；滑行已上屏的那个词（第一个候选）长按没有 **屏蔽**。
- **JVM**：`EngineCasesUatTest.theNineKeysFirstAndAGlidesOthersCanBeBlocked`；设备上不跑。

### EN-29 [P2] 英文候选长按：没有读音行，菜单和以前一样
- **前提**：B0，英文。
- **操作**：打 hello，长按「hello」。
- **预期**：第一行是「hello」本身，没有读音、没有 ›；菜单项和以前一样。
- **JVM**：app `CandidateMenuUatTest.noReadingLineWhereTheEngineHasNoCard`；设备上不跑。

### EN-30 [P1] [共用] 全键盘英文：按偏的键看落点，点在边上改成旁边的键，点在正中不改
- **前提**：B0-英文。
- **操作**：在「普通文本」框打 hi、空格，点一下 Shift，再打 s t e b e，其中 `b` 点在键的左边缘（离 `v` 近的那一侧，从左边量键宽的 5% 处），按空格；删光，照样打 hi、空格、Shift、s t e b e，每个键都点在正中，按空格。
- **预期**：第一次上屏「hi Steve 」：点在边上的 `b` 按 `v` 读。第二次上屏「hi Stebe 」：自己打了大写的词当名字看，只有按到旁边键时才改，点在正中的 `b` 不算按偏，照打的留着。落点没传到时两次都会改成 Steve，所以两次结果不同才说明落点读到了。全键盘英文以前按一张固定的相邻键表算按偏，现在看落点。
- **JVM**：`EnglishUatTest.aNameIsCorrectedByAKeyTappedAtItsEdgeAndLeftByOneTappedInItsMiddle`（:lib:ime-eval:uatTest，真数据；落点没传到时也改成 Steve）；设备上照跑（落点要真的点出来）。

### EN-31 [P1] 九键英文：数字键贴着旁边键的边点，也按那个键猜词
- **前提**：B0-英文；在 **输入法 → 英文** 里把 **键盘** 选成「九键」（九键英文打法是预测），回到「普通文本」框切到英文。
- **操作**：按 9，再点 5 键贴着左边缘（靠 4 的那一侧，离边不到键宽的 1/10，越贴边越好），再按 3 6，看框里正在打的词和候选；删光，9 5 3 6 都点在正中，再看框里。
- **预期**：第一次框里正在打的是「when」（9436，4 按成了 5），首选是 when；第二次是每个键的第一个字母「wjdm」（9536 对不上任何词）。点得离边超过 1/10 键宽就不再当成按偏。按原样就对得上词的（比如 4356 是 helm），按偏读出的词通常不给。
- **JVM**：`EnglishUatTest.aNineKeyTappedAtTheEdgeOfTheNextIsReadAsIt`（:lib:ime-eval:uatTest，真数据：贴边 when，正中和离边 1/10 键宽之外 wjdm），app `NeighbourTouchTest.englishsNineKeysDigitsGoWithTheirPlace`（九键英文的数字键带着落点交给引擎）；设备上照跑（落点要真的点出来）。

### EN-32 [P1] [共用] 普通文本框里打邮箱：点号后面不加空格
- **前提**：B0-英文。
- **操作**：在「普通文本」框（不是邮箱框）打 me，在 `a` 上往上滑打出 `@`，再打 qq，按 **.**，打 com，按空格。
- **预期**：框里是「me@qq.com 」：`.` 前后都没有空格，qq 和 com 原样上屏、不被改正（空格结束地址时也不改；打 com 时候选栏最左边就是 com）。光标前这一串（从上一个空格起）含 `@` 时，`.` 和 `@` 一样只是地址里的一个字。以前是「me@qq. com 」，要自己删空格。邮箱框里本来就按键直接上屏，不经过这里。
- **JVM**：`EngineCasesUatTest.anAddressTypedInAPlainFieldIsLeftAsTyped`；设备上照跑。

### EN-33 [P2] [共用] 普通文本框里打网址：www. 后面不加空格
- **前提**：B0-英文。
- **操作**：在「普通文本」框打 www，按 **.**，打 qq，按 **.**，打 com，按空格。
- **预期**：框里是「www.qq.com 」。光标前这一串是 `www`、以 `www.` 开头或含 `://`（`https://` 后面）时也一样；只是 `example.com` 这样前面没有 `www`、`@`、`://` 的，`.` 仍当句号（后面加空格），分不出来。
- **JVM**：`EngineCasesUatTest.anAddressTypedInAPlainFieldIsLeftAsTyped`；设备上照跑。

### EN-34 [P2] [共用] 地址里点了候选（自动加了空格）再按点号：空格收回，后面照样是地址
- **前提**：B0-英文。
- **操作**：在「普通文本」框打 me，`a` 上滑打 `@`，打 hel，点候选「help」；再按 **.**，打 co，按 **.**，打 uk，按空格。
- **预期**：点候选后框里「me@help 」（候选照常带空格）；按 `.` 后这个空格去掉，成「me@help.」；接着打的仍算地址，最后是「me@help.co.uk 」：第二个点号后面也没有空格，co、uk 不被改正。
- **JVM**：`EngineCasesUatTest.anAddressTypedInAPlainFieldIsLeftAsTyped`；设备上照跑。

### EN-35 [P1] [共用] 地址后面接着打句子：句号照旧带空格
- **前提**：B0-英文。
- **操作**：在「普通文本」框打 me@qq.com（同 EN-32），按空格，打 hi，按 **.**。
- **预期**：框里是「me@qq.com hi. 」：空格之后是新的一串，不再算地址，句号后面照常自动加空格。
- **JVM**：`EngineCasesUatTest.anAddressTypedInAPlainFieldIsLeftAsTyped`；设备上照跑。

### EN-36 [P1] 搜索框、带下拉补全的框里照常提示和改正
- **前提**：B0-英文。
- **操作**：打开输入测试台的「搜索框和自动补全」页（`search`，见 TESTBED.md），依次在「自动补全框」（AutoCompleteTextView）、「系统搜索框」（SearchView）、「appcompat 搜索框的写法」（和 appcompat SearchView 一样的 inputType）里点 t e h，看候选栏，点空格。
- **预期**：三个框里候选栏都有「the」，空格后框里是「the 」（和普通输入框一样改正，不是「teh 」）。应用说了不要提示的框（EN-14、EN-41）也一样。
- **JVM**：`CapabilityFlagsTest.onlyAPasswordAUrlAnEmailOrATerminalKeepsWordHintsOut`（`0x30001`、`0x90001`、NO_SUGGESTIONS 都是普通框，单词提示按钮照常出现）+ `CapabilityFlagsWidgetsTest.completingAndSearchWidgetsAreOrdinaryFields`（四种控件实际给的 inputType）+ `NineKeysTapUatTest.aFieldsFlagsDecideMultiTapOrSpelling`（九键英文照常预测，不连按）；改正本身同 EN-02；设备上照跑（真控件、真引擎）。

### EN-41 [P1] 只有网址、邮箱、密码框和终端不提示不大写；不要提示的框照设置提示和句首大写
- **前提**：B0-英文，到英文设置里打开 **句首自动大写**（基线关着），**单词提示** 开着。
- **操作**：测试台 `types` 页点「不要提示」框（`no_suggestions`），切到英文，点 t e h，看候选栏，点空格；再到 `types` 页的「显示明文的密码」（`pw_visible`）、「网址」（`uri`）、「邮箱」（`email`）框和 `behavior` 页的终端框（`terminal`，TYPE_NULL）各点 t e h，看候选栏。
- **预期**：不要提示的框：开头 t 自动大写，候选栏有「The」，空格后框里是「The 」。明文密码、网址、邮箱、终端框：t e h 直接上屏，小写，没有候选。
- **JVM**：`CapabilityFlagsTest.onlyAPasswordAUrlAnEmailOrATerminalKeepsWordHintsOut`（哪些框不出单词提示）+ `EnglishCapsUatTest.everyFieldButACodeOneStartsASentenceWithACapitalWhateverItAsks`（EN-42）+ `EnglishUatTest.aFieldAskingNoSuggestionsGetsWordsAsAnyOther`（EN-14）；设备上照跑。
- **iOS**：BoardsUatHarnessTests.testEnglishInEachKindOfField。

### EN-42 [P1] 句首自动大写不看应用要不要：除网址、邮箱、密码框和终端外都大写
- **前提**：B0-英文，到英文设置里打开 **句首自动大写**（基线关着）。
- **操作**：在测试台的「普通文本」框（没要求大写）、「不要提示」框、「单词首字母」框各点 a b；在「网址」「邮箱」「显示明文的密码」框和 `behavior` 页的终端框（`terminal`）各点 a b。到英文设置关掉 **句首自动大写**，在「句首」框点 a，再打开。
- **预期**：前三个框是「Ab」（开头自动大写，应用没要求也一样）；网址、邮箱、明文密码、终端框是「ab」；关掉后「句首」框是小写「a」。
- **JVM**：`EnglishCapsUatTest.everyFieldButACodeOneStartsASentenceWithACapitalWhateverItAsks`（Robolectric，KeyboardHarness）；终端框由 Rust `a_password_a_url_an_email_or_a_terminal_is_code`、`a_field_asking_no_capitals_gets_a_sentences_start_a_code_field_none` 断言；设备上 EN-41 看不要提示的框和终端框。
- **iOS**：BoardsUatHarnessTests.testEnglishInEachKindOfField。

### EN-44 [P1] [共用] 句首的 iPhone 还是 iPhone，不变成 IPhone
- **前提**：B0-英文，到英文设置里打开 **句首自动大写**（基线关着），点「句子」框（空的，Shift 自己亮着）。
- **操作**：点 i p h o n e，点空格；清空，换九键英文，点 4 7 4 6 6 3，点空格；清空，点 h e l l o，点空格。
- **预期**：前两次框里是「iPhone 」：词中间有大写的名字照它本来的写法，句首不改；最后是「Hello 」。想要别的写法，候选里有你打的原样。
- **JVM**：Rust `a_name_with_a_capital_inside_keeps_its_own_at_a_sentences_start`；设备上不跑。

### EN-43 [P1] [共用] 关掉「自动加空格」：点候选、打完词接标点都不加空格
- **前提**：B0-英文，到英文设置里关掉 **自动加空格**（默认开）。
- **操作**：回测试页「普通文本」框，点 t e h，在候选栏点「the」；按空格；再按一次空格；再点 t e h，点 `,`。
- **预期**：点候选后框里是「the」（后面没有空格），候选栏照样出下一个词的联想（点联想词会先补一个空格）；按空格后「the 」，联想还在（和打开时点候选后一样）；再按空格变成「the. 」（连按两下空格打句号照旧）；打逗号后是「the. the,」（改正照常，逗号后面不加空格）。打开 **自动加空格** 后和以前一样：点候选是「the 」，接逗号是「the, 」。
- **JVM**：`EnglishUatTest.autoSpaceOffLeavesThePickAndTheMarkBare`（:lib:ime-eval:uatTest，真数据）+ Rust `english_auto_space.rs`（打开、关掉各一遍；空格键两种都打空格）；设备上照跑。

### EN-37 [P0] 鸿蒙：正在打的英文词 App 也拿得到
- **前提**：B0-英文，鸿蒙。
- **操作**：在 App 页的「多行」框点 o k，不按空格，看框下面的「App 收到：」；再按空格。
- **预期**：不按空格时就是「App 收到：ok」（App 的「发送」不会少最后一个词）；按空格后框里是「ok 」。
- **鸿蒙**：`harmony/tools/harness.sh` 的 BoardsHarness.englishWordInTheFieldWhileTyped。

### EN-39 [P1] 鸿蒙：网页框里九键英文快打，词不散
- **前提**：B0-英文，鸿蒙，UAT 包（`--ps uat web` 打开一个只有普通网页输入框的页）。
- **操作**：英文键盘选 **九键**；在网页框里连着快点 4 6 6 3 空格，三遍。
- **预期**：框里是「good good good 」：网页框删字一个一个删、每删一个报一次光标，这些不当成用户挪了光标，九键的词不会散成一个键一个字母（如「hmmD」「InnD」）。

### EN-38 [P1] 鸿蒙：设置页的开关关掉再打开，存下来的是打开
- **前提**：B0-英文，鸿蒙，**单词提示** 开着。
- **操作**：**设置 → 英文 → 单词提示** 关掉，不离开这一页再打开；回到「多行」框点 t e h。
- **预期**：候选栏有「the」。

### EN-40 [P1] iOS：网页聊天框发送清空后，下一个词不接在上一个后面
- **前提**：B0-英文，iOS；Safari 里打开一个发送后清空输入框的网页聊天（如 Telegram Web）。
- **操作**：在聊天框打 ok，发送；再打 yes 和空格。
- **预期**：框里是「yes 」：新词不接在 ok 后面（没有「okyes」，也没有接出来的词带的大写）。
- **iOS**：`ios/tools/sim-test.sh` 的 testEnglishWebSent（网页框，脚本在打完 ok 后清空它）；真的聊天网页手工照做。

### EN-63 [P0] iOS：输入框满了，改错和退格不删框里原来的字
- **前提**：B0-英文，iOS，**单词提示** 开着；Safari 里打开一个有字数上限的网页框（`<input maxlength=12>`，再换 `<textarea maxlength=12>`），里面已有「older words 」，光标在最后；另一个框一样，没有上限。
- **操作**：满的框里点 a d n 空格，再点 ⌫；没有上限的框里点 r e c i e v e 空格，再点 ⌫；**连按两下空格打出** 选「。」，满的框里连按两下空格；满的框换成以 😀 结尾的（`maxlength=8`，「older 😀」），点 a d n 空格，再点 ⌫；再点 t e h，按 🌐 换到拼音。
- **预期**：满的框：打字、空格、连按空格、按 🌐 以后都还是「older words 」，点 ⌫ 只删最后一个字符（用户自己删的），以 😀 结尾的删的是整个 😀；没有上限的框：空格后「older words receive 」，⌫ 后「older words recieve」。改的时候光标不闪、不跳。
- **iOS**：`ios/tools/sim-test.sh` 的 testEnglishFullWebField（真的网页框，input 和 textarea，满的、只剩两个字的、由脚本截断的、没有上限的）、testEnglishFieldsOfTheAppsOwn（App 自己不收多余字的框、总把光标放回末尾的框）；`unit` 的 harness 测试 testFullPage、testPageWithRoom、testPageEndingInAnEmoji、testAnAppThatHoldsTheCursor；规则本身：`lib/engine-rs/ffi-ios` 的 `editing` 测试。

### EN-60 [P0] 鸿蒙：改错了马上退格恢复原样，以后不再改；在英文词库里能恢复
- **前提**：鸿蒙，B0-英文。
- **操作**：点 t e h 空格，马上点 ⌫，再点空格，再打 t e h 空格；**设置 → 词库与短语 → 英文词库** 里「teh」那一行选 **恢复自动改**；回试用框清空，打 t e h 空格。
- **预期**：先是「the 」，退格后是「teh」，再打的 teh 不改；英文词库里有「teh」，标着不再自动改；恢复后又改成「the 」。

### EN-61 [P1] 从面板回来，句首字母还是大写
- **前提**：英文键盘，开着句首自动大写，空的普通文本框。
- **操作**：点开 **文本编辑**，返回键盘，点 h。
- **预期**：上屏 H。
- **JVM**：`EnglishCapsUatTest.backFromAPanelASentenceStillStartsWithACapital`；设备上不跑。
- **鸿蒙**：harness `MethodsHarness/backFromAPanelASentenceStillStartsWithACapital`。

### EN-62 [P1] 数字、电话、验证码框里打英文也提示单词
- **前提**：开着单词提示。
- **操作**：开着句首自动大写，点数字框，返回字母键盘，切到英文，点 h e l，点空格；电话框、验证码框、密码框各来一遍。在验证码框里再点 t e h 空格。
- **预期**：前三种框里候选有 hello，数字框、电话框空格后是 `Hel `，验证码框是 `hel `；密码框里没有候选，字母直接上屏。验证码框里 `teh ` 不改（实体键盘按空格、标点也一样）、不大写，也不学（安卓不知道哪个框是验证码，照数字框）。
- **JVM**：`CapabilityFlagsTest.onlyAPasswordAUrlAnEmailOrATerminalKeepsWordHintsOut`；设备上不跑。
- **iOS**：`FieldTests.testOnlyAPasswordAUrlOrAnEmailIsCode`（电话框、密码框由系统换成它自己的键盘）；验证码框 `BoardsUatHarnessTests.testEnglishGoesInAsTypedInACodesField`，App 要每个词大写的照它的。
- **鸿蒙**：harness `CommonHarness/englishIsOfferedInANumberFieldAndGoesInAsItIsInAPassword`。
