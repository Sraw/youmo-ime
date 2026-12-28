# 12 语音输入（要语音包）

区域代号 `VO`。本文件的测试都要先导入**语音包**（资源包页，见 ST-62），在有麦克风的真机上跑，周围安静。前提里的 **B0-语音**：B0（导入了文字包和语音包），并且已经给过麦克风权限（没给过的见 VO-01）。没有语音包时麦克风的样子见 VO-34。

自动跑（`uat/tools/uat.py run --devices 5554 --areas 12`，装 arm64 **debug** 包，运行器默认导入语音包）：要说话的用例由 debug 包的「片段麦克风」听：`Device.say` 把 `uat/tools/voice-clips.py` 离线合成的语音片段（Kokoro，每段先用同一个 X-ASR 模型确认听得出；放在 `dev/uat-out/voice-clips/`，不进 git，没有时先跑这个脚本）写进 App、排进队列，App 照常打开 AudioRecord，但改读这些片段，按实时速度送，放完送很轻的底噪直到说完（详见 uat/README.md「实体键盘和语音」）。片段麦克风测不到的留给真机真人：真实麦克风和它的硬件（AudioRecord 出错、时间戳、开麦前的全零，所以 VO-26 在模拟器上通常一按就是「正在听…」）、环境噪声和距离、口音；合成的声音干净、没有口音。搬家前经宿主声卡放音时的丢帧和声卡出错，片段麦克风不会有，那些重试已经删掉：一句只说一次（VO-23、VO-24 照旧每段数 3 次）。

### VO-01 [P0] 第一次用时请求麦克风权限
- **前提**：B0（导入了语音包），刚重置，没给过麦克风权限。
- **操作**：长按空格。
- **预期**：短暂打开一个页面请求麦克风权限；点"允许"（或"拒绝"）后回到原来的输入框，键盘自己回来，不用再点一下框（网页里的框也是），再长按空格可以说话；答完过一会儿（3 秒以上）才点进别的 App 的框、再回来，键盘不会自己弹出。（拒绝、关掉、转屏、不再询问是 VO-37，手工跑。）
- **JVM**：`VoiceHoldUatTest.theFirstHoldAsksForTheMicrophone`（没权限时长按空格打开请求页、不开麦；键盘只回到问的那个框是 `VoicePermissionUatTest.theKeyboardComesBackToTheFieldTheMicrophoneWasAskedForInAndToNoOther`；请求页要 RECORD_AUDIO；给了以后再长按就能说（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；模拟器上（导入了语音包）也跑一遍：系统的权限对话框和点允许后回到输入框是框架的，JVM 上没有。

### VO-37 [P1] 麦克风权限：拒绝、关掉对话框、转屏、不再询问
- **前提**：B0（导入了语音包），刚重置，没给过麦克风权限；真机或模拟器。
- **操作**：长按空格，请求时点对话框外面关掉它；再长按，点"拒绝"；再长按，对话框显示时转屏再点"允许"，按住说话。重置后拒绝两次（Android 10 上勾"不再询问"后拒绝），再长按空格。
- **预期**：关掉或拒绝时请求页关掉、回到输入框，不打开应用设置、不开麦（第一次点"拒绝"什么都不提示；点外面关掉的、第二次点"拒绝"的，回到键盘后上方提示「语音输入要先允许使用麦克风：…」，没有键盘就不提示；很慢的手机上请求页 1.5 秒还没出来时会先出这条提示，页面随后照常打开）；转屏后点允许照常能说，不弹应用设置页；拒绝两次以后系统不再弹对话框，直接打开本应用的应用信息页，不开麦，请求页不留在最近任务里。重置后在 **设置 → 语音输入 → 试一试灵敏度** 里拒绝两次的，第一次长按空格回到键盘后出同样的提示，再长按打开应用信息页。对话框显示时按 Home、到别的应用里再长按空格，请求框回到最前面，键盘上方什么都不说。
- 手工跑（系统权限对话框的几种关法），不在自动跑里。

### VO-02 [P0] 按住空格说话，松开上屏
- **前提**：B0-语音。
- **操作**：长按空格，出现"正在听…"后说"今天天气很好"，松开。
- **预期**：说的时候屏幕上先显示听到的内容；松开后框里是「今天天气很好」。
- **JVM**：`VoiceHoldUatTest.whatIsSaidShowsThenIsTyped`（部分：说的时候显示听到的、松开才上屏（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；设备上照跑：**语音的设备冒烟**（真麦克风、VAD、X-ASR 端到端）。

### VO-03 [P1] 说话时上滑取消
- **前提**：B0-语音。
- **操作**：长按空格说"你好"，手指上滑再松开。再在工具栏 **⋯** 里开 **悬浮键盘** 并缩小，长按空格说话、慢慢上滑，看「松开手指，取消输入」出现的位置，松开。再在框里选中几个字，长按空格说话、上滑取消；然后还选中着，再说一句，松开上屏。
- **预期**：什么都不上屏，框里为空。悬浮键盘缩小后，同样要上滑过看得见的键盘高度的四分之一才显示「松开手指，取消输入」。选中着字说话时，说的只显示在语音卡片上，框里不动；取消后选中的字还在，上屏的那次换掉选中的字。
- **JVM**：`VoiceHoldSelectionUatTest.whatWasSelectedStaysWhenTheTalkIsDroppedAndGoesForWhatIsSaid`、`VoiceHoldUatTest.slidingUpDropsIt`（上滑过键盘高度的四分之一显示「松开取消」，松开什么都不上屏，也不续录（松开时不调 `finish`）（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））、`VoiceHoldUatTest.onAScaledKeyboardTheCancelDistanceIsTheKeyboardAsSeen`（缩小的悬浮键盘上取消距离按看得见的键盘高度算）；设备上不跑。

### VO-04 [P1] 点工具栏麦克风说话
- **前提**：B0-语音。
- **操作**：点工具栏上的麦克风，看键盘；说"我们走吧"，等框里显示出「我们走吧」，再点一下麦克风。再点麦克风说"你好"，等它显示出来，点盖在键盘上的那一层（不点按钮）。
- **预期**：点了以后键盘上盖一层（工具栏还在上面，麦克风也在），显示声音条和「准备中…」→「正在听…」，没有另开语音面板；声音条跟着声音起伏（每秒约 30 帧，看着连贯），不出声时是一排不动的圆点；第一次框里是「我们走吧」，第二次接着是「你好」；点了结束马上上屏，那一层随即淡出（不再显示「识别中…」，见 VO-78），键盘照常能打。悬浮键盘说着时拖它的把手移动，不结束。
- **JVM**：`VoiceTapUatTest.tappingTheMicrophoneTalksTillItIsTappedAgain`（点麦克风开始、盖层在键盘上、没有面板，再点结束上屏，可以再来一次）、`VoiceTapUatTest.tappingTheMaskStopsIt`、`VoiceTapUatTest.gettingReadyShowsTillTheMicrophoneIsOn`、`VoiceTapUatTest.aSilentMicrophoneIsSaid`、`VoiceTapUatTest.floatingTheMaskGoesWithTheKeyboard`（悬浮键盘拖动、缩小后，盖层是键盘自己的子 View，在工具栏下面、盖住按键）、`VoiceTapUatTest.floatingDraggingItsHandleTalksOn`（拖把手不算点到盖层外）、`VoiceTapUatTest.startedFromAShortcutTheMicrophoneStillStopsItOnce`（从按键快捷键开始的，点麦克风只结束一次：按下那一下不算点到盖层外）、`VoiceWaveViewTest`（说话时声音条每秒最多重画 30 次左右，不出声时一次也不重画，结束后落定就停）、`VoiceHoldUatTest.floatingTheCardGoesWithTheKeyboard`（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`）；设备上看：盖层的位置（悬浮键盘拖动和缩放后、单手模式、横屏），说着时拖悬浮键盘的把手不结束。
- **模拟器**：点麦克风，播 `zouba`，等框里显示出「我们走吧」（最多 15 s），再点麦克风，等盖层收起，框里「我们走吧」（说话时的帧数可以手工用 `dumpsys gfxinfo` 看：每秒约 30）；再点麦克风，播 `nihao`，等框里显示出「你好」，点盖层的提示文字，框里接着是「你好」；结束后还能打字。悬浮键盘、横屏、单手模式不在模拟器上跑。

### VO-05 [P1] 说话时的那一层是毛玻璃，没有 ×
- **前提**：B0-语音；再换一个图片背景的主题、悬浮键盘、横屏各做一遍。
- **操作**：点工具栏上的麦克风；再长按空格（不说话），手指上滑到取消区停一下再滑回。
- **预期**：那一层下面的键是模糊的，只看得出大致的形状和颜色，位置和键盘对得上（悬浮、横屏、图片背景、圆角都一样）；「正在听…」和提示文字清楚，不和键帽上的字叠在一起；点按说话的那一层上没有 ×，只能点麦克风或这一层结束（不想要的结束后自己删）。长按空格的卡片同样是毛玻璃，上滑到取消区变红，滑回恢复。
- **JVM**：`VoiceGlassTest`（盒式模糊的结果、缩小和放大的坐标换算、键盘画进缩小图时不画那一层自己）、`VoiceTapUatTest.theMaskHasNoEnterStoppedTheKeyboardsSendsIt`（那一层上没有按钮）（`:app:testDebugUnitTest`）；真机上照"操作"截图看。
- **真机**：截图看盖层的毛玻璃（手工）。

### VO-06 [P1] 数字按习惯写
- **前提**：B0-语音。
- **操作**：按住空格说"二零零二年"，松开；再按住说"百分之五十七"，松开。再分别说"十二万三千""一百二十三万四千五百六十七"。
- **预期**：框里是「2002年57%」（或中间带标点）；后两句写成「12.3万」「1234567」（万、亿后面还有数时最多两位小数，两位不够精确就写全）。整理模型加载失败或出错时（真机上难造，只在 JVM 测）：照识别的原样上屏、数字保持汉字，语音卡片或那一层上提示一次「语音整理没有生效」，之后同一原因不再提示（直到输入法进程重启）。口语钱数（「十二块五」）可能保持汉字，是已知问题。
- **JVM**：`VoiceHoldUatTest.numbersAreWrittenInDigits`（识别出的「二零零二年」「百分之五十七」经整理模型的数字头（测试里的小标注器）和数字写法（Rust `numbers.rs`）上屏为「2002年57%」；`aTaggerFailingTypesTheRawText`：整理失败时原样上屏「二零零二年」，卡片上提示「语音整理没有生效」，同一原因（出错、模型没加载）只提示一次（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；数字写法的细则（「二十四点半」「二十四点三十」「八点五」「三点两」照说的，「一九二点一六八」写作 192.168，十二万三千 → 12.3万、一百二十三万四千五百六十七 → 1234567）见 Rust `what_does_not_read_as_its_kind_stays_as_said`、Rust `more_after_a_big_place_is_its_decimal_of_at_most_two_places`、Rust `digits_are_digit_by_digit`（`lib/engine-rs/voice`）；设备上不跑。听不听得出是 `~/voice-eval` 的基准。

### VO-07 [P1] 不是数字的不乱改
- **前提**：B0-语音。
- **操作**：按住空格说"这个电影十分有趣"，松开。再分别说"十全十美是不可能的""天慢慢一点一点黑下来了""一会儿见""一点都不好""十点半开会，十分钟就到""十点二十五开会，十五分钟就到""还有三四公里，来了七八个人"。
- **预期**：框里是「这个电影十分有趣」，"十分"没被写成 10 分。后两句照说的写：「十全十美」不写成「10全十美」，「一点一点」两个「一」都在；「一会儿见」「一点都不好」开头不是 1；「十点半开会，十分钟就到」是汉字，「10:25开会，15分钟就到」是数字；「还有三四公里，来了七八个人」是汉字，不写成 34、78。两种语音包一样。
- **JVM**：`VoiceHoldUatTest.wordsWithNumeralsAreLeftAlone`（整理模型一个字都没标成数字时，「十分有趣」原样上屏（假识别器加一个什么都不标的小标注器，其后整条链是 App 的；`:app:testDebugUnitTest`））；Rust `a_numbers_character_is_never_deleted_nor_an_idiom_marked_a_number`（模型删数字的字不删、成语里标成数字的不转，和模型无关；`lib/engine-rs/voice`）；固定搭配逐条的例子 `every_line_holds_in_its_first_example_and_not_in_its_second`，钟点、时长和识别自己写的数字 `hours_short_lengths_and_fixed_phrases_are_in_chinese_whoever_wrote_the_number`、`every_other_number_is_still_the_taggers_or_the_recognizers`、`the_words_around_a_number_say_it_is_in_chinese`、`a_day_and_its_hour_are_two_numbers_and_an_hour_goes_with_its_date`、`the_recognizers_digits_are_turned_all_or_none`，写出来的数和说的数相等（按语法随机生成一万两千句） `whatever_writes_a_number_its_value_is_the_one_said`，边说边显示只变一次 `a_number_changes_once_at_most_as_more_is_said`。「十分」算不算数字由整理模型判断，在 voice-eval 的 `num-data/cases-N.tsv` 里量；设备上不跑。

### VO-08 [P1] 中英夹杂
- **前提**：B0-语音。
- **操作**：按住空格说"我想买一个 iPhone"，松开。
- **预期**：框里有「iPhone」（英文写法）。
- **JVM**：`VoiceHoldUatTest.englishInChineseIsTypedAsWritten`（X-ASR 写出的「我想 买 一个 iPhone」去掉中文旁的空格，英文照写（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；设备上不跑。听不听得出英文是 `~/voice-eval` 的基准（ASCEND 中英夹杂集）。

### VO-09 [P1] 只有咳嗽或"嗯"不打字
- **前提**：B0-语音。
- **操作**：按住空格，只咳嗽一声，松开；再按住空格，什么都不说，听 3 秒房间里的底噪，松开。
- **预期**：两次都显示"没有听清"，框里为空（小声也听得出的增益不把底噪抬成字）。
- **JVM**：`VoiceHoldUatTest.aCoughTypesNothing`（识别器把噪声写成「嗯。」这类：显示「没有听清」，不上屏（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；咳嗽这一步设备上不跑。VAD 和模型对咳嗽的反应是声学的，由 `~/voice-eval` 的 noise 集（`noise_app.py`）量：识别成「咳咳咳」「哼哼哼」「Huh,」「Ah」的也不打字（Rust `mouth_noises_type_nothing`）。
- **模拟器**：只跑第二步：按住 6 s，一直播 `room-long`（10 s 粉红噪声，约 −60 dBFS，两端 50 ms 淡入淡出；数字静音测不到增益），边播边抬手，不上屏，抬手后显示过「没有听清」；调试日志里 env 峰值要在 −70 到 −50 dBFS 之间。再按住 6 s 播 `noise-throat`（一声清嗓子，FSD50K 的 cough-240276，第 3 响的窗口 −30 dBFS，前后各 0.5 s 静音；识别器写出「咳咳咳咳咳咳」；离线按这段片段本身、8 个窗口落点算，silero v6.3 在 0.35、最短人声 0.16 s 下一个人声窗都没有，v5 也没有。golden 的 `cough-fsd` 是同一声，但叠在白噪声 −66 dBFS 上，8 个落点里有 1 个出 9 个人声窗、会打字；底噪 −60 时 8 个里 4 个：屋里有底噪时这声清嗓子可能上屏，本例前后是数字静音，不在边缘上），不上屏，`voice segments:` 一行的 `dropped` 至少 1（识别器写出了字、被 VoiceQuiet 当成噪声拦下：VoiceQuiet 被去掉时本例失败；2026-11-27 模拟器上试的四段噪声里，三段 FSD50K 的咳嗽和清嗓子两次都拦下 1 到 3 段，DEMAND 公交车噪声的两段（golden 的 noise-26 和原来的 noise-bus）识别器在模拟器上 6 次只出字 1 次）。两次的 `voice capture:` 一行 `vadWindows` 都要大于 0（APK 里的 silero 没加载上时一律上屏，别的用例看不出来）。

### VO-10 [P1] 屏蔽的词不出现在语音结果里
- **前提**：B0-语音，在 **词库与短语 → 用户词库 → 屏蔽的词** 里加「天气」。
- **操作**：按住空格说"今天天气很好"，松开。
- **预期**：结果里没有「天气」这个词。（仅 JVM）屏蔽的词带字母（「A股」）、或是一整句，识别的别的读法里没有它就写那一个，都有就照听到的写，不留空；没屏蔽的更长的词（「A股票」）照常，在英文键盘上屏蔽的词不影响语音。
- **JVM**：`cargo test` 的 `a_blocked_word_is_written_another_way_that_sounds_the_same_else_recognized_again`；模拟器上（导入了语音包）也跑一遍，看真的识别流（热词/屏蔽词）改了听出的结果。屏蔽的词带字母或是一整句：`a_blocked_word_the_search_cannot_block_gives_way_to_another_reading`、`a_blocked_word_with_letters_is_changed_only_where_it_stands_and_leaves_no_gap`、`VoiceHotwordsTest.aBlockedWordWithLettersOrLongIsBlockedAsWritten`。

### VO-11 [P0] 密码框里不能语音输入
- **前提**：B0-语音，点「密码」框。
- **操作**：长按空格；再按住空格慢慢往左拖。
- **预期**：不进入语音输入（没有"正在听…"）；工具栏上没有可用的麦克风；慢拖时光标照常往前移（空格不被语音占住）。（自动跑查没打出空格、没进入听写，并在慢拖后截一张图；密码框的字被遮住，光标移动在图上看，结果记待看图。）
- **JVM**：`VoiceKeyboardUatTest.aPasswordFieldHasNoVoice`（普通框长按空格要麦克风、栏上有麦克风；密码框里都没有，慢拖发出光标键（`:app:testDebugUnitTest`））；设备上不跑。

### VO-12 [P1] 只上屏到开始说话时的输入框
- **前提**：B0-语音。
- **操作**：打开测试页的全部输入框（地址不带 `#`），在「普通文本」框长按空格说"你好"，不松手……说完前用另一只手点下面的「句子」框，再松开。
- **预期**：「你好」不会出现在「句子」框里；松手前已经听到的「你好」上屏到「普通文本」框（和点麦克风说话一样，VO-30）。按住时先上滑到「松开手指，取消输入」再点别的框：两个框都没有。同一个框被应用 restartInput（测试台（uat/TESTBED.md，`./gradlew :testbed:installDebug`）的 `restart_target` 框按住空格说"你好"，另一只手点它的按钮（对它 `restartInput`）后再松开）：语音卡片不关，松开后「你好」上屏一次。按住说"你好"、听到后不松手，用返回键收起键盘（或转屏）：「你好」马上上屏到这个框一次，松手后不再上屏；先上滑到取消区再收起键盘：什么都不上屏。说完松手、还没上屏完就收起键盘：等识别完，整理后的后半段照常上屏一次（和点按说话一样）。
- **JVM**：`VoiceHoldUatTest.onlyTheFieldItWasSaidForGetsIt`（说完前、还没听到时换到另一个框，松开后两个框都没有「你好」（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；`VoiceHoldUatTest.whatWasHeardBeforeAnotherFieldGoesIntoTheFirst`（按住时已听到「你好」再换框：「你好」上屏到原来的框，新框没有）、`VoiceHoldUatTest.anotherFieldWhileInTheCancelZoneTypesNothing`（上滑到取消区再换框：都没有）、`VoiceHoldUatTest.inputRestartedInTheSameFieldWhileHoldingKeepsWhatIsSaid`（按住时同一个框 restartInput：接着听，松开后上屏一次）、`VoiceHoldUatTest.theViewsMadeAnewWhileHoldingTypeWhatWasHeardOnce`（按住时 View 重建（转屏、换主题）：听到的马上上屏一次，松手后不再上屏）、`VoiceHoldUatTest.theScreenTurnedWhileHoldingTypesWhatWasHeardOnce`（按住时转屏：同上）、`VoiceHoldUatTest.theKeyboardHiddenWhileHoldingTypesWhatWasHeardOnce`（按住时收起键盘：同上）、`VoiceHoldUatTest.theKeyboardHiddenAfterTheLiftStillTypesTheTail`（松手后马上收起：后半段整理后照常上屏）、`VoiceLeaveUatTest.heldAndLeftWhileTheRunIsBusyWhatWasHeardIsTyped`（按住时换框、run 正忙着问引擎：听到的照样上屏到原来的框）；设备上不跑。
- **鸿蒙**：harness `VoiceHarness/whatWasHeardBeforeAnotherFieldGoesIntoTheFirst`、`VoiceHarness/aTalkWhoseFieldEndedIsKeptThereOrOfferedAtTheNext`、`VoiceHarness/aTalkLeftForAnotherFieldOfItsWindowIsOfferedThereNotTyped`、`VoiceHarness/aTalkWhoseFieldBecameAnotherIsOfferedOverIt`。

### VO-13 [P1] 改掉空格长按行为
- **前提**：B0-设置（导入了语音包），**按键 → 长按空格** 改成"显示输入法选择对话框"。
- **操作**：回测试页，长按空格。
- **预期**：弹出系统输入法选择框，不进入语音。
- **JVM**：`VoiceHoldUatTest.holdingTheSpaceForThePickerDoesNotTalk`（空格长按改成输入法选择：弹出选择框，不开麦（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；设备上不跑。

### VO-14 [P1] 自己的词优先听出
<!-- learning: U-30 D29 -->
- **前提**：B0-设置（导入了语音包），在 **词库与短语 → 用户词库** 里手动加「澜境花园」（拼音 lan jing hua yuan）。
- **操作**：回测试页，按住空格说"我住在澜境花园"，松开。
- **预期**：框里是「我住在澜境花园」（没加这个词时识别成「蓝镜花园」「兰静花园」之类的同音词）。
- **JVM**：`VoiceUatTest.aWordAddedByHandIsListenedForHardest`（手动加的词进热词、用 ADDED_SCORE（`lib/ime-core` 的确定链）；真的听出来是 `~/voice-eval` 的热词基准（hot.py））；模拟器上（导入了语音包）也跑一遍，看真的识别流（热词/屏蔽词）改了听出的结果。

### VO-15 [P1] 关于页列出语音模型用到的数据
- **前提**：B0-设置（导入了基础语音包），**⋮ → 关于**。
- **操作**：点"第三方库许可证"，找 LibriSpeech、语音整理、MagicData-RAMC、RealTalk-CN、CS2W、AliMeeting、FineWeb-2、Chinese ELECTRA。
- **预期**：列着 LibriSpeech，许可是 CC BY 4.0（CC-BY-4.0），链接到 openslr.org/12；「语音整理（口头禅、标点、数字）：本项目训练的模型……语音包单独授权，仅供非商业使用（CC BY-NC-SA 4.0）；应用的代码仍按它自己的许可（LGPL-2.1-or-later）」许可是 CC-BY-NC-SA-4.0，链接到 creativecommons.org 的 by-nc-sa/4.0；「MagicData-RAMC (Magic Data Technology)」CC-BY-NC-ND-4.0，链接到 openslr.org/123；「RealTalk-CN (BAAI)」CC-BY-NC-SA-4.0，链接到 huggingface.co 的数据集页；「CS2W (…; sentences from MagicData-RAMC)」CC-BY-SA-4.0，链接到 github.com/guozishan/CS2W；「AliMeeting (Alibaba DAMO Academy; Train set's transcripts, polished)」CC-BY-SA-4.0，链接到 openslr.org/119；「……和语音整理的合成口语用的网页文本：FineWeb-2」ODC-By-1.0，链接到 huggingface.co 的 fineweb-2；Chinese ELECTRA 是 Apache-2.0。没导入语音包时两种模型的行（X-ASR、LibriSpeech 和增强包的 Fun-ASR-Nano、Qwen3-0.6B）都列着；语音整理和数据的那几行不看装的哪种包、有没有包，一直列着。
- **JVM**：`LicensePageUatTest.theVoiceModelsDataIsCredited`（八行的许可和点开的链接）、`VoiceEngineSwitchTest.theLicencesNameTheInstalledPacksModelsAndEitherWithoutOne`（模型的行按装的包列：基础包、增强包、没有包各一次；语音整理和 MagicData-RAMC 那一行三种情况下都列着）；设备上不跑。

### VO-17 [P1] 加了自己的词，平常的话照样听对
- **前提**：B0-设置（导入了语音包），按 VO-14 加了「澜境花园」。
- **操作**：回测试页，按住空格说"今天天气很好"，松开；删光，再说"你好"。
- **预期**：两次分别是「今天天气很好」「你好」，没有被换成「澜境花园」里的字（加的词只帮听出它自己）。
- **JVM**：`VoiceUatTest.onlyTheWordAddedIsListenedFor`（识别器只拿到「澜境花园」一个热词，没有别的（`lib/ime-core` 的确定链；听不听得出是 `~/voice-eval` 的基准））；设备上不跑。

### VO-16 [P1] "没有听清"还显示着就再按住空格，照常开始听
- **前提**：B0-语音。
- **操作**：按住空格只咳嗽一声，松开，出现"没有听清"；它还显示着（1 秒内）就再按住空格，说"你好"，松开。
- **预期**：第二次按住马上出现"正在听…"，框里是「你好」。
- **JVM**：`VoiceHoldUatTest.holdingAgainWhileDidntCatchThatShowsListens`（「没有听清」还显示着再长按，马上「正在听…」，说的上屏（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；设备上不跑。

### VO-18 [P1] 导入的词不影响语音，手动加的词才听得出
<!-- learning: U-101 C19; 用户 2026-10-22 定：导入的词转正后算学到的，语音只给手动加的词高权重 -->
- **前提**：B0-设置（导入了语音包）。把 `uat/fixtures/voice-import.txt`（一行 `澜境花园 lan'jing'hua'yuan`）`adb push` 到 `/sdcard/Download/`，做一个只有一个词的词表；**导入词库** 选它，并入"用户词库"（成为导入的词）。
- **操作**：回测试页，按住空格说"我住在澜境花园"，松开；删光；到 **用户词库 → 手动添加的词** 点 **+** 加「澜境花园」（拼音 lan jing hua yuan）；回测试页再说一遍。
- **预期**：第一次识别成「蓝镜花园」这类同音词（导入的词不进语音）；手动加了以后，第二次是「我住在澜境花园」。
- **JVM**：`VoiceUatTest.anImportedWordIsNotListenedForTillAddedByHand`（导入的词不是用户词，不进热词；手动加了才进，用高的权重（`lib/ime-core` 的确定链；听不听得出是 `~/voice-eval` 的基准））；设备上不跑。

### VO-19 [P1] 语音打出的字不学，只当前文
<!-- learning: U-30 -->
- **前提**：B0-语音。
- **操作**：先点 **。**，清空，点 w a n g x i a o m i n g 记下候选，清空；按住空格说"汪小明"，松开，说两次（中间点 **。**）；然后点 w a n g x i a o m i n g 看候选；打开 **用户词库**，搜"小明"。
- **预期**：用户词库里没有因语音新增的词；拼音候选的顺序和没说过、只打过一个「。」时一样（说出的话只当前文：句末的「。」本身就会让第 4 个候选变化；如果识别出的正是「汪小明」，也不成你的词）。
- **JVM**：`VoiceHoldUatTest.whatIsSaidIsContextNotLearned`（说出的话由 commitOverEngine 直接进框：引擎只复位，没有选词、加词、学习（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））；设备上不跑。

### VO-20 [P1] 名字老被认错，用拼音打两次就听得出
<!-- learning: U-30 C50 -->
- **前提**：B0-语音。说"汪小明明天来"，松开，记下识别结果（常是「王小明」）；删光。
- **操作**：按 PY-34 用拼音把「汪小明」分段打两次；删光；再说"汪小明明天来"。
- **预期**：这次识别出「汪小明」。
- **JVM**：`VoiceUatTest.aNameTypedTwiceIsListenedFor`（打过两次的「汪小明」进热词（`lib/ime-core` 的确定链；听不听得出是 `~/voice-eval` 的基准））；设备上不跑。

### VO-21 [P1] 删除、屏蔽的词，语音里也不出
<!-- learning: U-30 U-104 -->
- **前提**：B0-语音，按 VO-20 让语音听出「汪小明」。
- **操作**：打开 **用户词库**，删掉「汪小明」；回测试页说"汪小明明天来"。
- **预期**：不再偏向「汪小明」（多半又是「王小明」）。
- **JVM**：`VoiceUatTest.aWordBlockedIsNotListenedFor`、`cargo test` 的 `a_blocked_word_is_written_another_way_that_sounds_the_same_else_recognized_again`；设备上不跑。

### VO-22 [P1] 不用我的输入习惯时语音也不偏向你的词，恢复后照旧
<!-- learning: U-93 F2656 -->
- **前提**：B0-语音，按 VO-20 让语音听出「汪小明」。
- **操作**：点 **⋯ → 不用我的输入习惯**；说"汪小明明天来"；删光，点 **⋯ → 恢复我的输入习惯**，再说一遍。
- **预期**：不用时不偏向「汪小明」（多半是「王小明」）；恢复后又是「汪小明」。
- **JVM**：`VoiceUatTest.habitsOffListensForNoneOfTheirs`（不用我的输入习惯时没有用户的热词，恢复后又有（`lib/ime-core` 的确定链；听不听得出是 `~/voice-eval` 的基准））；设备上不跑。

### VO-23 [P1] 说到最后一个字就松开，不丢字
- **前提**：B0-语音。
- **操作**：长按空格说"今天天气很好"，说到"好"时就松开；再用"我们走吧"做一遍。
- **预期**：框里分别是「今天天气很好」「我们走吧」，最后一个字没丢（松开后还录 0.3 秒）。
- **JVM**：`VoiceHoldUatTest.theTailCountsFromTheLiftAndTypesOnceRecorded`（松开时 `finish` 收到这次 ACTION_UP 的时间；马上显示「识别中…」；续录完之前不上屏，之后上屏（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`））、Rust `the_record_time_counts_the_tail_from_the_finger_not_from_what_was_read`（续录从手指抬起算，不从读到的声音算）。
- **模拟器**：播 `jintian`、`zouba`，用 sendevent 直接写触摸屏按住空格、到时抬起，抬起定在语音结束（片段的 `<clip>.json`）前约 450 ms：在设备上从片段麦克风开始放片段时的「voice clip started」一行起算（等这行的 logcat 先起，再排片段），抬起仍用 sendevent。
  - **判定只看上屏的字**：每段数 3 次，3 次都对才通过；≥ 2 次不对就是设计说的"红"（记为失败，结果里写"红"）；只错 1 次也记失败（"不稳定"）。要调试版的片段麦克风，R15 没有，跑不了。
  - 有调试日志（`voice capture:` 一行）时，从它算实际偏移：`stopAt − 0.3 s`（片段麦克风下没有时间戳）− (片段麦克风那行的 `frame` + E × 16000)；不在 [−500, −400] ms 的这次不算，日志里没有语音段的也不算，最多 10 次；不在区间时下一次的抬起挪偏差的一半。
  - 这个区间在 `~/voice-eval/tailquiet` 的 `cu2` 上验证过：不续录时两段都丢末字，续录 ≥ 200 ms 两段都对。
- **真机（发版时）**：AudioRecord 的时间戳和开麦前的全零只在真机上验，片段麦克风没有这些（片段模式下松手位置按读到的帧数算，不用 AudioRecord 的时间戳）。这条在发版的真机清单里（uat/README.md「设备」）。

### VO-24 [P1] 小声说也听得出
- **前提**：B0-语音。
- **操作**：手机放桌上约 50 cm，长按空格小声说"我们走吧"，松开。
- **预期**：框里是「我们走吧」，不是"没有听清"。
- **JVM**：`cargo test` 的 `gain_as_the_measured_one_sample_for_sample`。
- **模拟器**：播 `zouba-q44`、`nihao-q44`（衰减 44 dB），结果分别要是「我们走吧」「你好」。判定同 VO-23，只看上屏的字：每段 3 次都对才通过，≥ 2 次不对为红。有调试日志时，env 峰值要在 −65 到 −50 dBFS 之间（片段本身的峰值在 −55 ± 1）、该处增益 ≥ +15 dB，否则这次电平不对，不算，重来，最多 10 次。
- **真机（发版时）**：真麦克风下真的小声说话、有真实底噪时增益是否够、底噪会不会被抬上来，片段的衰减模拟不了。这条在发版的真机清单里（uat/README.md「设备」）。

### VO-32 [P1] 屋里有底噪时小声说也听得出
- **前提**：B0-语音。
- **操作**：在有风扇或空调声的屋里（约 −60 dBFS），手机放桌上约 50 cm，长按空格小声说"我们走吧"，松开。
- **预期**：框里是「我们走吧」，不是"没有听清"。
- **JVM**：`cargo test` 的 `quiet_golden_cases`。
- **模拟器**：播 `zouba-q44-room`、`nihao-q44-room`（VO-24 的片段叠上 `room` 的粉红噪声，噪声贯穿整段），判定同 VO-24。

### VO-33 [P1] 正常音量单说一个英文词
- **前提**：B0-语音。
- **操作**：长按空格，正常音量只说"OK"，松开。
- **预期**：框里是「OK」或「Okay」，不是"没有听清"。
- **JVM**：`cargo test` 的 `quiet_golden_cases`。
- **模拟器**：播 `ok`（Kokoro 的英文声音说的 OK），结果要是「OK」或「Okay」（不计句末标点、大小写）。

### VO-25 [P1] 松开后马上再按
- **前提**：B0-语音。
- **操作**：长按空格说"你好"，松开后马上再按住空格约 1 秒，松开。
- **预期**：框里是「你好」；第二次按下不算（不开始新的一次听写，也不打出空格）。
- **JVM**：`VoiceHoldUatTest.pressingAgainEndsTheTailAndCountsForNothing`（续录中再按空格：`cut()` 正好一次，不再开麦，第一句照常上屏；之后再长按照常「正在听…」并上屏）（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`）；点麦克风说话的续录中再点见 VO-31。
- **模拟器**：只做冒烟：第一句照常上屏；从调试日志（`read` 与 `stopAt`）看这次再按落在续录中还是识别中，写进结果。

### VO-26 [P1] 麦克风真正开了才显示「正在听」
- **前提**：B0-语音。
- **操作**：长按空格（不说话），看提示；出现「正在听…」后说"你好"，松开。（真机，手机连着电脑的 adb，Android 12+）先 `adb shell cmd sensor_privacy enable 0 microphone` 关掉麦克风，好让麦克风先开不起来（2 秒后可能显示「麦克风没有声音」，同 VO-27，照常继续）；再长按空格，手指上滑到「松开手指，取消输入」并停住，在电脑上 `adb shell cmd sensor_privacy disable 0 microphone` 打开麦克风，对着手机出点声，等一会儿再滑回空格，松开。再点工具栏的麦克风（不按住）把前一半做一遍。
- **预期**：按下后先是「准备中…」，麦克风收到第一个声音时变成「正在听…」并轻震一下；框里是「你好」。（真机）手指停在取消区时打开麦克风：空格卡片上仍是「松开手指，取消输入」，不震；手指滑回才震一下。点麦克风说话时同样先「准备中…」，收到声音才「正在听…」。
- **JVM**：`VoiceHoldUatTest.gettingReadyShowsTillTheMicrophoneIsReallyOn`、`VoiceHoldUatTest.slidingBackBeforeTheMicrophoneIsOnStillShowsGettingReady`、`VoiceTapUatTest.gettingReadyShowsTillTheMicrophoneIsOn`、`VoiceHoldUatTest.theCancelHintOutlastsTheMicrophoneComingOn`（取消区里开麦：提示不变、不震，滑回时补震一次）（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`）。
- **模拟器**：片段麦克风一开就送很轻的底噪（真机的麦克风也不会长时间读到全零），所以长按空格多半直接「正在听…」：要求「正在听…」出现时已有调试日志 `voice ready`（先「准备中…」也对）；播"你好"时要是「正在听…」、有 `voice ready: fromStartMs=`（写进结果），框里是「你好」。震动和等第一个声音在真机上看。
- **真机（发版时）**：AudioRecord 的时间戳和开麦前的全零只在真机上验，片段麦克风没有这些（片段麦克风一开就送底噪，「准备中…→正在听…」等第一个声音这一步模拟器上看不到）。这条在发版的真机清单里（uat/README.md「设备」）。

### VO-27 [P2] 麦克风没有声音时说出来
- **前提**：B0-语音；手机连着电脑的 adb（Android 12+）。先 `adb shell cmd sensor_privacy enable 0 microphone` 关掉麦克风。
- **操作**：长按空格不放 3 秒；手指不松，在电脑上 `adb shell cmd sensor_privacy disable 0 microphone` 打开麦克风（从下拉栏或别的应用打开会把这次按住打断），对着手机说"你好"，松开。
- **预期**：约 2 秒后显示「麦克风没有声音」；有声音后变回「正在听…」，框里是「你好」。
- **JVM**：`VoiceHoldUatTest.aSilentMicrophoneIsSaidAndListeningComesWithTheFirstSound`、`VoiceTapUatTest.aSilentMicrophoneIsSaid`（`:app:testDebugUnitTest`）；设备上不跑：要用真机系统的麦克风开关（`sensor_privacy`）；模拟器的片段麦克风在片段之间也送一点底噪，读不到 2 秒全零，真机上照"操作"跑一遍。

### VO-28 [P1] 点麦克风说话后发送
- **前提**：B0-语音。
- **操作**：打开测试页的「聊天」框（fields.html#chat，回车发送后清空），点工具栏上的 **麦克风**，说"我们走吧"，等框里显示出这句，点那一层（或麦克风）结束（字马上上屏、那一层收起），再点键盘上的回车（发送）。
- **预期**：那一层上没有任何按钮（没有回车，也没有 ×）；聊天记录里发出的是「我们走吧」，只发了一条，聊天框清空了。（长按空格的语音卡片不在此列：那里的按下只结束续录，见 VO-25。）
- **JVM**：`VoiceTapUatTest.theMaskHasNoEnterStoppedTheKeyboardsSendsIt`（那一层上没有按钮；结束、上屏、那一层收起后，键盘的回车照常发出）（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`）。
- **模拟器**：只做冒烟：聊天框里点麦克风，播 `zouba`，等框里显示出「我们走吧」再点那一层结束，等那一层收起、框里的字 1 s 不变且没有组字（测试页的「组字中」），再点键盘的回车（20 s 定不下来算阻塞：主机太慢）；只看聊天记录里「我们走吧」正好一条、聊天框空了。

### VO-29 [P1] 点麦克风说话，定下来的边说边上屏
- **前提**：B0-语音，多行的「句子」框（textarea）。
- **操作**：点工具栏上的麦克风，连着说几句（中间正常停顿），比如"今天天气很好 我们出去走走 晚上回来吃饭"，说的时候看框里，等最后几个字显示出来再点麦克风结束（点了只上屏已经显示的）。再到「聊天」框，说到一半、最后几个字还没显示出来时点 **发送**。鸿蒙：浏览器打开测试页，在「有字才发送的框」（`fields.html#returnkey`，空着时回车是换行，有了字变成「发送」）点麦克风，不停顿地连说两句，看回车键，说完点麦克风结束。
- **预期**：说着的时候，前面已经定下来的句子变成普通文字（没有下划线），只有最后还在变的一段带下划线；结束后整段是说的话，没有重复、没有漏字，句末按输入框加不加句号（只在结束时加）。说着的时候点框里别的位置：带下划线的那段撤掉，接着说的从新位置开始，结束后不重复。待定的字撤掉以后选中一段字：接着说的只显示在那一层上，选中的字不动，结束时才换掉它。在聊天框里说着时应用把框清空（发出去了）：发出去时已经显示的字不会再上屏一遍，说了但那一刻还没显示出来的几个字，接着出现在清空的框里，只一次；接着说下去，新的一句从头开始，开头没有「，」，发出去的部分（包括还没说完的那一段里已经说过的字）不再上屏。说英文时前面的字留在框里的，后半句和它之间有空格（少见，不专门试）。一分钟没说话自动结束时整理失败（退回原文）也只补后面的，不重复；已经用数字上屏的（如「3个苹果」「50%」「8:05」「12.3万」「1/3」「3:2」，原文是汉字）后整理失败也一样。说着的时候转屏或切深色模式（键盘的 View 重建）：结束后整段只出现一次。鸿蒙「有字才发送的框」：头几个字一出来回车键就变成「发送」，说话不停，两句都在框里、各一次，没有「刚才没上屏的：…」。
- **自动**：鸿蒙 `a_talk_over_before_it_heard_the_text_was_taken_types_what_had_not_shown`、`harness/Typing.test.ets` 的 `aReturnKeyThatChangesUnderATalkLeavesItInItsField`、youmo-voice `a_message_sent_before_the_enhanced_block_closes_is_not_typed_again`（增强语音：说完停顿时发出去，最后半句不会又出现在清空的框里）、`text_left_in_the_field_is_not_typed_again_however_it_is_written_later`（应用重新开始输入、不说光标在哪：留在框里的字，整理后加了标点或改成数字也不再上屏一遍，它和后面的字之间的标点、英文空格还在）、`the_mark_that_ends_what_was_left_goes_in_with_what_follows`、`what_follows_a_number_typed_in_digits_is_typed_once`；`what_went_is_not_heard_again_however_the_closed_block_writes_it`（增强语音收段时改了一个字或标点，已发出去的也不再上屏）、`what_had_not_shown_as_the_app_took_the_text_is_typed_after_it`、`what_had_not_shown_is_what_leaving_types_before_the_polish_answers`（发出去那一刻刚识别出、还没显示的字接着上屏，只一次）、鸿蒙 `what_had_not_shown_as_the_app_took_the_text_is_shown_after_it`。
- **JVM**：`VoiceListenerTest.whatSettledAsTheAppTookTheTextIsGivenThoughTheTalkEndsWithNoCommit`、`VoiceTapFieldUatTest.textSelectedWhileTalkingIsNotComposedOver`、`VoiceFieldOrderTest.wordsNotShownAsTheAppSentTheTextComeAloneAfterIt`、`VoiceFieldOrderTest.theEndsTextAnsweredAsTheAppSentTheRestTypesOnlyWhatHadNotShown`、`VoiceFieldOrderTest.sentAndLeftWhileTheRunDecodesItIsNeitherTypedAgainNorOffered`、`VoiceFieldOrderTest.postedThenTheBoxEmptiedItIsTypedOnlyIfItWasNotWhatWasSent`、`VoiceListenerTest.whatWasAnsweredBeforeTheAppTookTheTextIsNotShownAfterIt`、`VoiceListenerTest.aLeaveTellsFirstWhatTheAppDidWithTheText`、`VoiceTakenTest.whatTheAppTookIsNeitherTypedNorOfferedAgain`、`VoiceTapUatTest.whatIsSettledIsTypedAsItIsSaid`（一段话在下一段开始前整段待定，下一段一来前一段连标点上屏，最后只补剩下的、句号只在结束时加）、`VoiceTapUatTest.polishedTheFrozenPartIsTypedAsItIsSaid`（语音整理冻结的部分边说边上屏）、`VoiceTapUatTest.polishedThenThePolishFailingAtTheEndOnlyWhatFollowsIsTyped`（已上屏「我到了。」，一分钟没说话自动结束时整理失败、原文「嗯我到了马上走」，只补「马上走」）、`VoiceTapUatTest.underEnglishWhatIsSaidIsTypedOnce`（英文输入法：结束时不把待定文字原地定成文字再上屏一遍）、`VoiceTapUatTest.theCursorMovedWhileTalkingTheTailComposesWhereItWent`、`VoiceTapUatTest.whatTheAppSentIsNotTypedAgain`（说着时框被清空，结束后框还是空的）、`VoiceTapUatTest.whatTheAppRewroteIsNotTypedAgainTheTalkGoesOn`、`VoiceTapUatTest.afterTheAppSentItWhatIsSaidNextStartsAfresh`、`VoiceTapUatTest.afterTheAppSentMidSegmentWhatThePolishRewroteIsNotTypedAgain`（发出去后接着说：新的一句从头开始，不带「，」，整理改写过的尾巴不再上屏）、`VoiceHoldUatTest.afterTheAppSentWhileHoldingWhatIsSaidNextStartsAfresh`（按住说时发送，框清空，restartInput 与否都一样）、`VoiceTapUatTest.afterTheAppSentWhatTheRecognizerHeardBeforeItKnewIsNotLost`、`VoiceTapUatTest.afterTheAppSentTheLastUtterancesTextAtTheEndTypesNothing`、Rust `segments_joined_with_nothing_where_they_have_no_mark`（段与段之间不再自动加「，」，停顿处的标点由整理模型定）、Rust `digits_across_a_pause_stay_one_number_when_the_tagger_says_so`、`VoiceTapUatTest.theViewsMadeAnewWhileTalkingTheTailIsTypedOnce`（说着时转屏、换主题：重建 View 时撤掉待定的尾巴，结束后只上屏一次）；上面的 `VoiceTapUatTest` 等用假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的（`:app:testDebugUnitTest`）；真机上照"操作"跑一遍（整理冻结的时机看真的模型；微信里发送后框清空；转屏：`adb shell settings put system user_rotation 1`）。

### VO-30 [P1] 点麦克风说话时换输入框、收起键盘
- **前提**：B0-语音。
- **操作**：打开测试页的全部输入框（地址不带 `#`），在「普通文本」框点工具栏的麦克风说"你好"，说完马上点下面的「句子」框。再回「普通文本」框点麦克风说"再见 明天见"，说完马上按系统的返回收起键盘。
- **预期**：「你好」上屏到「普通文本」框，「句子」框里没有；「再见，明天见」也完整上屏到「普通文本」框（收起时还没识别完的部分识别完再上屏，不丢）；两次那一层都没了。（换框那一刻还没识别完的最后几个字可能丢。）收起键盘后、还没识别完就点别的框：已经听到的上屏到原来的框。网页里同一个框重新开始输入（浏览器有时会这样）时不结束，接着说；网页里换到另一个框（类型、名字或提示不同）算换框。说的只显示在那一层上、没进原来的框时（选中着字，或正有一个英文词没打完）换了框：新框里不会自己出现，键盘上方提示「刚才没上屏的：你好」，点 **放到这里** 才上屏；两个框里有一个是密码、无痕或终端的，不提示，直接丢掉。先点到没有输入框的地方（网页空白处）、再点别的框，5 分钟内在那个框里提示。收起键盘后、识别完之前，网页里换到另一个框（包括密码框）：识别出来的字不会写进新框；新框不是密码框时在键盘上方提示。说完点停、字还没上屏就换了框：同样提示「刚才没上屏的：…」；同一个框重新开始输入的，照常上屏一次。
- **JVM**：`VoiceTapFieldUatTest.anotherBoxOfTheSameViewIsOfferedWhatOnlyTheCardShowed`、`VoiceTapFieldUatTest.offeredTwiceAtOnceItStillGoesInAPassword`、`VoiceTapFieldUatTest.withNoKeyboardShownItIsOfferedForFiveMinutes`、`VoiceTapFieldUatTest.hiddenThenAnotherBoxOfTheSameViewIsOfferedWhatOnlyTheCardShowed`、`VoiceTapFieldUatTest.heardJustAfterASelectionThenAnotherBoxItIsOffered`、`VoiceTapFieldUatTest.whatComposedStaysInItsBoxAloneWhenAnotherOfTheSameViewIsTapped`、`VoiceTapFieldUatTest.anotherBoxOfTheAppIsOfferedWhatTheFirstCouldNotTake`、`VoiceTapFieldUatTest.leftForAPageWithNoBoxTheNextBoxIsOfferedIt`、`VoiceTapFieldUatTest.anotherFieldGetsNothingTheFirstGetsWhatWasSaid`、`VoiceTapFieldUatTest.theKeyboardHiddenStopsItAndTypesTheRestOnceRecognized`（收起：待定的撤掉，续录、识别完后剩下的直接上屏，只一次）、`VoiceTapFieldUatTest.theKeyboardHiddenThenAnotherFieldTheFirstKeepsWhatWasHeard`（收起后、识别完前换框：听到的进原来的框，新框没有）、`VoiceTapFieldUatTest.theKeyboardHiddenJustAfterWordsSettledTheyAreTypedOnce`（刚定下的字还没写进去就收起：照样上屏，一次）、`VoiceTapFieldUatTest.theKeyboardHiddenAfterTheStopTheRestStillComesIn`（结束后识别中收起：不再结束一次，剩下的照常上屏）、`VoiceTapFieldUatTest.theMaskThrownAwayWithTheKeysWhatWasHeardIsTyped`（键盘的 View 被换掉：听到的立刻上屏）、`VoiceTapFieldUatTest.inputRestartedInTheSameFieldTalksOn`（同一个框 restartInput：按包名、fieldId、输入类型、字段名和提示认作同一个框，接着说）、`VoiceTapTest`、`VoiceCommitTest.theSameFieldIsTheSameAppAndViewIdAcrossARestart`、`VoiceCommitTest.aWebViewsInputsAreToldApartByWhatTheySayOfThemselves`、`VoiceLeaveUatTest.leftWhileTheRunIsBusyWhatComposedIsTypedOnce`（换框时 run 正忙着问引擎：组字的文字照样上屏到原来的框，一次）、`VoiceFieldOrderTest.hiddenWhatIsRecognizedJustAfterAnotherBoxStartedIsNotTypedThere`、`VoiceFieldOrderTest.firstWordsLateForABoxAlreadyReplacedAreOfferedButNotPastAPassword`、`VoiceFieldOrderTest.sentAndLeftWhileTheRunDecodesItIsNeitherTypedAgainNorOffered`、`VoiceFieldOrderTest.postedThenInputRestartedItIsInOnceAndOnlyWhatHadNotShownIsOffered`、`VoiceFieldOrderTest.postedThenAnotherFieldItIsOfferedThereButAPassword`、`VoiceFieldOrderTest.postedAndPastFcitxThenAnotherFieldItIsOfferedThereButAPassword`、`VoiceListenerTest.aLeaveThatCannotWaitForAnotherFieldHandsTheTextBackLate`；真机上照"操作"跑一遍（微信、浏览器里的输入框）。
- **自动**：鸿蒙 `harness/Typing.test.ets` 的 `aFieldStartedWithAnotherReturnKeyIsNoneOfATalks`。

### VO-31 [P2] 点麦克风说话后一分钟没说话自动结束
- **前提**：B0-语音。
- **操作**：点工具栏上的麦克风，说"你好"，然后不说话，等 1 分钟多一点。
- **预期**：最后一次听到说话后约 60 秒自动结束，「你好」上屏，那一层没了。（停止后 15 秒还没识别完就放弃：把最后听到的上屏，有东西上屏过（边说边上屏的或这次补的）就提示「最后几个字可能没识别完」；什么都没听到的提示「没有听清」。一直说着、识别从中间卡住的，最后一次出字后 60 秒也自动结束，麦克风照样关。按住空格说话、英文下点麦克风说话也一样：松开或结束后 15 秒还没识别完，已听到的上屏并提示「最后几个字可能没识别完」。）
- **JVM**：`VoiceTapFieldUatTest.aMinuteWithNothingSaidStopsIt`、`VoiceTapUatTest.aTapAfterTheQuietStoppedItEndsTheTail`（自动结束后续录、识别中再点：只截掉续录，听到的照常识别上屏）、`VoiceTapFieldUatTest.givenUpWhatWasHeardIsTypedAfterWhatWent`、`VoiceTapFieldUatTest.givenUpWithNothingTypedSaysNothingWasHeard`、`VoiceTapFieldUatTest.givenUpWithOnlyTheTailHeardItIsTypedAndSaidCutShort`、`VoiceHoldUatTest.aHoldCutShortTypesWhatWasHeard`（按住说话识别器不答：放弃时已听到的上屏并提示）（假识别器在 sherpa-onnx 处把识别结果交给真的 VoiceSession，其后整条链是 App 的；`:app:testDebugUnitTest`）；设备上不跑。
- **鸿蒙**：harness `VoiceHarness/theQuietEndsATappedTalkAloneAndOnce`、`VoiceHarness/theBoardsTappedTalkIsStoppedByTheQuietToo`。

### VO-78 [P1] 点麦克风结束：屏上显示的马上上屏，不再识别
- **前提**：B0-语音，多行的「句子」框；基础语音包、增强语音包各做一遍。
- **操作**：点工具栏的麦克风，说"今天天气很好，我们出去走走"，等最后几个字显示出来再点麦克风；再点麦克风说一遍，说完**马上**点那一层（最后几个字还没显示出来）；再点麦克风，什么都不说，马上点麦克风。
- **预期**：第一次点下去框里马上是整句，句末补了句号（「今天天气很好，我们出去走走。」，中间的标点、数字写法可能和按住空格说的不同），那一层马上淡出，不显示「识别中…」；第二次只上屏点的时候已经显示出来的部分，句末补句号，没显示的字丢掉，之后也不会再冒出来；第三次提示「没有听清」，框里不变（模型还在「加载中…」时点的，见 VO-95；手机发热、省电时用增强语音的，见 VO-62）。按住空格说话不受影响（松开照旧续录、识别完再上屏）。
- **JVM**：`VoiceTapUatTest.aTapTypesWhatShowsWithNoTailNorLastRecognition`（点了：不续录、不再识别，`finish` 一次都不调，屏上的待定文字补句号上屏，识别器关掉，之后识别器再交来的字不上屏）、`VoiceTapUatTest.aTapBeforeAnythingShowsSaysNothingWasHeard`、`VoiceTapTest.whileListeningATapTypesWhatShowsTheQuietStops`（麦克风、盖层、盖层外点都是马上上屏；一分钟没说话仍是续录后识别）（`:app:testDebugUnitTest`、`:lib:ime-core:test`）、Rust `a_tap_past_what_the_load_held_up_types_what_shows`。
- **真机（6T）**：两种语音包各点 20 次（长短都有），debug 包或打开 **详细记录日志**：日志 `voice timing: tapToTypedMs`（点下到上屏、那一层开始收起，应在几十毫秒内）；录屏看点下到那一层开始淡出；和 0.7.0 同样说法下点麦克风结束到上屏的时间（基础语音包 `stopToSaidMs`）对比。再按 dev/design/071-work/voice.md「丢字」一节说的，点得早的情况看丢字。

### VO-34 [P0] 没有语音包时麦克风提示导入
- **前提**：B0，导入了文字包、没导入语音包。
- **操作**：点工具栏上的麦克风；再长按空格；打开 **设置 → 语音输入**，看顶上的卡片和 **语音包** 那一行。装着用不了的语音包时（太旧的 v1、损坏的，手工装）各再看一次。
- **预期**：键盘照常能打字。点麦克风时提示「语音输入需要导入语音包：设置 → 资源包」并打开资源包页，不问录音权限；语音包版本太旧时（如装着 0.6.0 测试版 1 的语音包 v1，这一版要 v2）提示「语音输入需要把语音包更新到 v2：设置 → 资源包」并打开资源包页，资源包页写「需要更新到 v2（现在是 v1）」，长按空格同样什么都不做，导入 v2 后恢复；语音包比应用新（格式更新）时提示「语音包 vN 是给更新版应用的：请更新幽默输入法」；语音包已损坏时提示重新导入；输入引擎没能加载时只提示「输入引擎没能加载，这里现在用不了」，不打开资源包页。长按空格什么都不做（和 0.5.x 文字版一样）：没有提示、不打开页面，松手时照常打一个空格，空格上没有麦克风角标，按住后照样能左右慢拖移动光标。导入语音包后空格上出现麦克风角标，长按就能说话。各打开一次 **设置 → 语音输入**，看顶上的卡片和 **语音包** 那一行：没导入时卡片写「导入语音包后才能使用语音输入」、那一行写「没有语音包：在「资源包」里导入」；v1 时卡片写「语音输入需要把语音包更新到 v2」、那一行写「语音包（基础） · 需要更新到 v2（现在是 v1）」；损坏的 v4 卡片写「语音包已损坏，请重新导入」、那一行写「语音包（基础） · v4 已损坏，请重新导入」；比应用新的卡片和那一行都写资源包卡片上那句；都不写「当前：…」，也没有「说话时就出字」这类估计；这几种时下面的设置都灰掉。
- **JVM**：`PacksUatTest.withoutTheVoicePackTheMicrophoneAsksForItAndTheSpaceDoesNothing`、`aVoicePackForANewerAppAsksForTheAppsUpdate`、`theMicrophoneWithTheEngineNotLoadedSaysSoAlone`、`aVoicePackOlderThanTheAppTakesAsksForTheNewOneAndVoiceStaysOff`、`KeyboardUatTest.withoutTheVoicePackTheDefaultHoldLeavesTheSlowDragItsCursor`、`VoiceEngineSwitchTest.thePackRowSaysWhichVoiceAndForTheEnhancedOneHowThisPhoneKeepsUp`（损坏、要更新、要新版应用时语音包那一行写包名和卡片那句，不写「当前」）、`VoiceSettingsFragmentTest.eachReasonVoiceCannotRunIsItsOwnSentence`（每种原因卡片一句）（`:app:testDebugUnitTest`）。

### VO-35 [P1] 句末句号按输入框，语音整理去掉口头禅
- **前提**：B0-语音（**语音输入 → 句末句号** 是默认的"按输入框"）。
- **操作**：在测试页的「聊天」框、「搜索」框（单行）、多行的「句子」框里各长按空格说"嗯 我到了"，松开；再说"你到了吗"；在句子框里再说"我已经到公司楼下了"、"二零二六"和英文的"OK"。把 **语音输入 → 句末句号** 改成"照说的保留（单行框仍不加）"、再改成"都不加"，在三个框里各说一遍"我到了"，句子框里再说一遍"OK"。
- **预期**：口头禅「嗯」不上屏。默认时：聊天框里是「我到了」（句号去掉）、「你到了吗？」（问号保留）；搜索框里句末不带任何标点（「我到了」「你到了吗」）；句子框里长句照说的「我已经到公司楼下了。」，一次只说五个字以内的「我到了」或只有数字的「2026」，句末不加句号（边说边上屏的长段落最后一句短，仍带句号）；说的英文短回复也一样，是「OK」，不是「OK.」或「OK。」。"照说的保留（单行框仍不加）"时聊天框、句子框都是「我到了。」（短句也照说的保留），句子框里的 OK 照识别出来的保留（加了句号就是「OK.」），搜索框仍不带标点；"都不加"时三个框都是「我到了」，OK 也不带句号。
- **JVM**：Rust `norms_applies_and_freezes_as_python`（语音整理去掉口头禅、加标点，和评测脚本逐字一致；`lib/engine-rs/voice`）、Rust `a_text_cleaned_marked_and_ended`（句末标点在聊天框、单行框、别的框里，按输入框 / 照说的保留 / 都不加各是什么）、`VoiceHoldUatTest.theEndMarkGoesAsTheFieldHasIt`；真机上照"操作"跑一遍（真的模型）。

### VO-36 [P1] [共用] 英文听写的标点是英文的
- **前提**：B0-语音。
- **操作**：长按空格说 "Yes, I know."，松开；再长按空格说"我买了 iPhone，很好用"，松开。
- **预期**：框里是「Yes, I know.」：逗号和句号是半角 `,` `.`，逗号后有空格；没有「，」「。」，也没有「。。」。中文句里英文词后面说的全角逗号保持全角（「我买了iPhone，很好用」）。
- **JVM**：Rust `a_mark_keeps_the_width_the_recognizer_wrote_it_in`（半角、全角照识别器写的）、Rust `nothing_is_written_after_a_full_stop`（句号后不再加，没有「。。」）（`lib/engine-rs/voice`）；设备上不跑（还没有英文整句的语音片段）。

### VO-38 [P1] [共用] 同音的字换成你的词
<!-- learning: 060-voice-userdict.md；用户 2026-11-10 定「同意你语音的方案」 -->
- **前提**：B0-设置（导入了基础语音包；增强语音包不做同音替换，见 VO-66），在 **词库与短语 → 用户词库** 里手动加「徐婧」（拼音 xu jing）、「攻势」（拼音 gong shi）和「方方」（拼音 fang fang）。
- **操作**：回测试页，按住空格说"麻烦你去找一下徐婧"，松开；删光，再说"许静来了"；删光，再说"推导这个公式"；删光，再说"敌人的攻势很猛"；删光，再说"我想芳芳"。
- **预期**：第一次框里是「麻烦你去找一下徐婧」（没加时是「徐静」；说的时候显示的也已是「徐婧」）；第二次仍是「许静来了」（声调不同不换）；第三次仍是「推导这个公式」（换了整句说不通，不换）；第四次是「敌人的攻势很猛」（加了热词，识别器通常直接听成「攻势」；听成「公式」时换成「攻势」由 uatTest `VoiceRememberUatTest` 管，设备上这一步测不到换）；第五次是「我想方方」，不多写成「方方方方」。换不换由拼音引擎的语言模型看整句定，你的词加分：手动加的多加，打字学到的少加。五笔等码表里逐字打出学到的词也是你的词，语音和拼音学到的一样用；打过的字不换（五笔里打出过「徐静」时，说「徐静来了」仍是「徐静来了」，不换成手动加的「徐婧」）。只有 0.7.3 的码表记住、升级时算不出读音转不过来的旧词（用户词库里写着「五笔 · 编码」的）语音不用：不当热词，也不会把听到的换成它（只在 JVM 上断言）。
- **JVM**：Rust `voice/homophones_tests.rs`（读音带声调逐字相同、学到的词打过 3 次以上、自己的词不换、更长的词里不换；按来源加分、几处一起换的组合最多 16 种（再多的位置照听到的写、不换）、换出屏蔽的词不换、「总是换」的词直接换；转不过来的旧码表词不当替换的目标、但自己不被换：Rust `what_reads_as_a_word_of_the_users_becomes_it_but_where_the_dictionary_or_their_own_words_say_otherwise` 的「a word a table remembered is never put in」「yet it is the user's own word」两行）、`VoiceHotwordsTest.aWordATableRememberedIsNoHotword`（转不过来的旧码表词不当热词，拼音里同样的字照旧）、youmo-voice `voice/tests/choice.rs`（前文是上一段；引擎没答或超时照原样；说的时候显示的不等引擎：同一处前后几个字不变只问一次，只问最新的，答回来时还是那段才显示，出错后这一次说话不再问）、ime-eval uatTest `VoiceRememberUatTest`（app 的真数据：「莉莉」换成加了的「丽丽」；「她长得亭亭玉立」不换成「婷婷」；「推导这个公式」不换、「敌人的公式很猛」换成「攻势」）；放进去的词不被写成数字（「十一郎」不写成「11郎」）：Rust `the_users_words_voice_put_in_are_no_number`；叠字热词不多写：`lib/sherpa-onnx/host-test.sh` 的 `ContextGraph.APhraseAgainRightAfterItselfGainsNothing`（紧接着又一遍的热词不再加分）；模拟器上（导入了语音包）也跑一遍。

### VO-39 [P1] 语音出错时的提示
<!-- R25 voice-3/voice-5：识别出错不再报成模型或麦克风的问题 -->
- **前提**：无（JVM；真机上造不出这三种错）。
- **操作**：按住空格说话，分别遇到：语音模型载入失败（还没听到什么）；说了「今天天气」后麦克风出错；说了「今天天气」后识别出错。每次出错后再松开手指。
- **预期**：卡片上分别提示「语音模型载入失败」「无法使用麦克风」「语音识别出错」，「松开上屏」的提示收起；框里是出错前已经听到的（第一种是空的，后两种是「今天天气」），松开后不再上屏一遍。松开手指以后（收尾时）麦克风才出错的，不算出错：不提示，麦克风照常关掉，听到的照常上屏。
- **JVM**：`VoiceFailureUatTest.eachFailureSaysItsOwnMessageAndWhatWasHeardIsTyped`（一张表三行，即上面三种错：假识别器 `FakeRecognizer.fail` 报出错，其后是真的 VoiceSession 和卡片）、`DeviceVoiceModelsMicrophoneTest.aReadThrowingIsTheMicrophoneLost`（真的 DeviceVoiceModels，读麦克风时抛异常报的是麦克风丢了，不是识别出错），在 `:app:testDebugUnitTest`；youmo-voice `voice/tests/run.rs` 的 the_microphone_lost_while_spoken_into_ends_the_talk_saying_so（说话中丢了报「无法使用麦克风」）和 the_microphone_lost_in_the_tail_ends_the_capture_and_still_types（松开手指以后才丢：不报失败，照样上屏）、`VoiceTapUatTest.aTalkThatCannotBeMadeSaysSoAndTheNextTapTalks`（Rust 库载入失败：卡片说语音识别出错，键盘还在，再点能说）、`VoiceTapUatTest.aFunCallThatThrowsEndsTheTalkAndTheModelsClose`（增强语音的调用抛异常：说出错，模型照样关掉）；设备上不跑。

### VO-95 [P0] 「加载中…」时说完就停下，说的照样上屏
- **前提**：B0-语音，debug 包；基础语音包、增强语音包各做一遍；每次先冷启动（以 root 杀掉输入法进程，或 `adb shell am force-stop <包名>` 再切回幽默输入法），让模型不在内存里。
- **操作**：点麦克风，「加载中…」时说「今天天气很好」，还在「加载中…」就点那一层；再冷启动，说完等到一变成「正在听…」就马上点那一层；再冷启动，按住空格，「加载中…」时说完就松开。
- **预期**：停下后写「识别中…」，那一层（卡片）留到识别完才收起；三次框里都是完整的「今天天气很好」，不提示「没有听清」。停下 15 秒模型还没读进来的，提示「语音模型载入失败」，什么都不上屏。
- **JVM**：`VoiceLoadingUatTest`（两种引擎各跑一遍：加载中点停、刚读进来点停、按住的松开、模型一直不来）；youmo-voice `voice/tests/run.rs` 的 `a_tap_while_the_models_load_recognizes_what_was_said`、`a_tap_just_after_the_models_came_recognizes_what_was_said_while_they_loaded`、`a_tap_past_what_the_load_held_up_types_what_shows`；增强语音，加载时一口气说了 8 秒以上、中间切开的那一段也识别完才算完 `a_part_the_soft_cut_opened_is_behind_till_its_own_tick`（上面那句太短，到不了这里）。鸿蒙见 VO-89。

### VO-96 [P1] 「加载中…」时换了输入框或离开，说一声没上屏
- **前提**：同 VO-95；鸿蒙也做一遍。
- **操作**：点麦克风，「加载中…」时说「今天天气很好」，马上点另一个输入框；再冷启动，说完点那一层，写着「识别中…」时点另一个输入框；再冷启动，「加载中…」时说完回桌面，再打开一个输入框。然后不冷启动（刚说过一次，模型还在内存里）：点麦克风，说「你好」，字还没出来就点另一个输入框；多试几次，卡住没出字的那一次。鸿蒙：浏览器打开测试页（地址不带 `#`，后面还要点别的框），往下滚到「会换类型的框」（聚焦 8 秒后从普通文本变成网址框）点一下就点麦克风说话，一直说到它变了以后；收起键盘，点「普通文本」框。
- **预期**：两个框里都没有字；键盘上方提示「离开了输入框，上次说的没有上屏」（回桌面的，下次打开键盘时提示），只提示一次，接着能照常打字、说话；过了 5 分钟才打开键盘的不提示，「加载中…」时没说话就离开的不提示。模型已经读进来、已经显示出字的，照旧上屏到原来的框（VO-30），不提示。模型在内存里、说了还没出字就换框的：两个框里都没有字，同样提示一次「离开了输入框，上次说的没有上屏」，不会一声不响地丢掉。安卓在「加载中…」时换主题、转屏：提示「上次说的没有上屏」，不说离开了输入框。鸿蒙上识别出来的字只显示在那一层上、没进原来的框（「不支持预上屏」的框）就换框的，提示「刚才没上屏的：…」，点 **放到这里** 上屏到新框；有一个框是密码、验证码的不提示。鸿蒙说着时点一个点了就全选的框（UAT 页的「全选」）：选中的字还在。鸿蒙上框的类型变了、没有换框的：说话停下，框里没上屏的预览去掉，键盘上方提示「刚才没上屏的：…」（键盘还开着的当场就提示，已经收起的下次弹出时提示），不会一声不响地丢掉。
- **JVM**：`VoiceLoadingUatTest` 的 `anotherFieldWhileLoadingSaysTheTalkWasDropped`、`homeWhileLoadingItIsSaidWhenAKeyboardNextShows`、`nothingSaidWhileLoadingNothingIsSaidOfIt`、`hoursLaterItIsSaidNoMore`、`theKeyboardMadeAnewWhileLoadingDoesNotSayTheFieldWasLeft`；模型在内存里、还没出字就离开 `VoiceLeaveUatTest.leftBeforeItsFirstTextThatIsSaidOnce`、`VoiceLeaveUatTest.theKeyboardMadeAnewBeforeItsFirstTextThatIsSaid`；youmo-voice `leaving_the_field_before_the_models_types_nothing_and_says_so`、`leaving_before_the_models_with_nothing_said_says_nothing_of_it`。
- **自动**：鸿蒙：`entry/src/test/Voice.test.ets` 的 `aFieldChangedUnderATalkIsWaitedForTillItIsKnownWhichItIs` 和 `onlyAFieldThatGoesKeepsItForTheNextStart`、youmo-engine-ohos `voice::tests::the_field_left_before_the_models_are_in_types_nothing_and_says_so`、`harness/Typing.test.ets` 的 `whatTheLastFieldLeftToSayIsSaidAtTheNext`、`whatTheLastFieldLeftToSayIsNotSaidMuchLater`、`aTalksPreviewPutAsTheFieldChangedIsTakenOffTheNext`、`whatTheNextFieldHasSelectedStaysThoughATalksPreviewWasJustPut`、`whatAFieldCouldNotTakeIsOfferedToTheNextButAPassword`、`anOfferGoesAsItsFieldTurnsIntoAPasswordAndAfterFiveMinutes`（`harmony/tools/harness.sh`）。
- **2026-12-17 鸿蒙模拟器（Pura 90，环境见 VO-79 前）和安卓模拟器**：通过，两种引擎都是。模拟器读模型只要 0.4–1.8 秒，点停和换框都卡着这段时间点。鸿蒙在同一个窗口里换框，系统不发 inputStop，说话在新框 inputStart 时结束；回桌面时连接先断，识别出来的字插不进去，下次打开键盘时提示。
- **2026-12-17 鸿蒙模拟器（Pura 90，UAT 页）**：通过，两种引擎都是。「全选」框在聚焦时全选，ArkUI 的 `setPreviewTextSync('')` 会删掉选中的字，所以新框里真有那段待定文字才清。「不支持预上屏」框里显示过识别的字、没上屏就换框，提示没有上屏；点那一层结束的照常上屏。放只有噪声的录音（`hiss60`）换框、回桌面，不提示。

### VO-40 [P1] 模型还在载入时结束说话，麦克风随即关掉
<!-- R25r2 F7829 (voice-7)：载入模型时关掉，麦克风一直开着 -->
- **前提**：B0-语音，Android 12 起的设备（状态栏有麦克风使用指示；更早的系统看不到，记为阻塞）：root 过的真机，或 API 31 起的模拟器（`adb root`，多数手机没有 root）；以 root 杀掉输入法进程（同 LC-11 的做法，不要用强行停止），让语音模型不在内存里。
- **操作**：点「普通文本」框，按住空格，还没出现「正在听…」（模型还在载入）就上滑松开取消；看状态栏右上角的麦克风指示。再杀一次进程，按住空格，还没出现「正在听…」就用另一只手指点系统的主屏幕键（或从底边上滑回桌面）；再看指示。
- **预期**：两次都在几秒内麦克风指示消失（下拉通知栏也不再说本应用在用麦克风），不一直亮着；回到测试页再按住空格照常能说。
- **JVM**：`DeviceVoiceModelsMicrophoneTest.closedWhileTheModelsLoadTheMicrophoneIsStopped`（真的 DeviceVoiceModels，读麦克风卡住不返回时关掉它，`AudioRecord` 在 `close()` 里就停下，不等读返回；`:app:testDebugUnitTest`）；系统的麦克风指示在设备上手工看（`needs="manual:…"`，发版时排进手工那一批）。

### VO-41 [P1] 改对语音的词后问要不要记住，点「记住」才加
<!-- learning: 061-voice-learn-from-edits.md 第 3 版；用户 2026-11-14 答 Q1–Q6（DECISIONS.md） -->
- **前提**：B0-语音；用户词库里没有「徐婧」。
- **操作**：在「普通文本」框按住空格说"麻烦你去找一下徐婧"，松开（框里是「…徐静」，见 VO-38）。按 ⌫ 删掉句末标点和「徐静」，用拼音打 x u j i n g，选「徐婧」（一个字一个字选也行）。看键盘上方；点 **记住**；再点 **撤销**。再点一次 **记住** 后打开 **用户词库 → 手动添加的词**。
- **预期**：重打以后键盘上方问「让语音记住『徐婧』？」（重打的地方语音加了以后真会换才问：按那一句、前面的字由语言模型判断），带 **记住** 按钮；点了提示变成「语音记住了『徐婧』」带 **撤销**，候选栏清空（不留重打前的联想），手动添加的词里有「徐婧」（拼音 xu jing）；点 **撤销** 又拿掉（学到的不动，不算删过）；再记住后再说"麻烦你去找一下徐婧"直接是「徐婧」。
- **JVM**：`VoiceAskFieldTest.aFieldLeftBeforeTheEngineAnswersIsNotReadNorAskedOver`（提交后、问之前离开输入框：不读新框、不问）、`VoiceAskFieldTest.theCodeInTheFieldIsNotReadAsItsText`（引擎回答前又打了一个键、编码写在框里（编码行：输入框里）：交给引擎的是「我找徐婧」，不带框里的编码，照样问）、`VoiceAskUatTest.aWordTypedAgainIsAskedAboutAndRememberedOnATap`（整段说完、全部进框后才把这段字和光标前的字交给引擎；之后上屏的报给引擎，弹提示前读框；提示、**记住**、加词后复位清掉候选栏、撤销、开发者页的两个计数）、Rust `a_word_deleted_and_typed_again_read_the_same_is_asked_about`；模拟器上（导入了语音包）留作冒烟：真的语音片段、真拼音、真提示；ime-eval uatTest `VoiceRememberUatTest.aNameTypedAgainIsAskedAboutCommonOrNot`（app 的真数据，全拼、连句号删、九键、手写四种改法：「丹丹」改「单单」问；「莉莉」是词库里的常见词，改「丽丽」也问，加了「丽丽」（手动加的、学到的都一样）语音把「莉莉」换成它；「徐静蕾」里的「徐静」、「和瑞典」里的「和瑞」不换）。

### VO-42 [P1] 不点就什么都不记，下次再这样改还问
- **前提**：B0-语音。
- **操作**：照 VO-41 改出「徐婧」，问的时候不点，接着打一个字；再照样改一次，等 6 秒。
- **预期**：提示随打字消失；3 秒后也自己消失；都没有加词。同一次说的里面只问一次，下次说、再这样改还会问。
- **JVM**：`VoiceAskUatTest.notTappedNothingIsAdded`（打字收起、3 秒收起、不加词）、Rust `asked_once_in_a_window_again_in_the_next`；设备上不跑。

### VO-43 [P1] 这些改法不问
- **前提**：B0-语音。
- **操作**：语音打出「徐静」后分别：重打成「许金」（拼音不同）、「徐婧婧」（字数不同）；语音打出「徐静蕾」「和瑞典」后把「徐静」改「徐婧」、「和瑞」改「何芮」；用码表（五笔）、联想、粘贴打进去；打进标点或数字；只删不打。
- **预期**：都不问「记住」。只问点了以后语音真会换的词：拼音逐字一样（声调不同的见 VO-67）、两个字以上、加了以后语音在改的那一处真会把听到的那段换成它（词库里的常见词也可能换：「敌人的公式很猛」改「攻势」要问；在更长的词里、跟前面或后面的字连成常见词的不换，所以不问）。加了语音在那一处也不会换的（「推导这个公式」改「攻势」），问的是「以后总是换」（VO-59）。打进来的不是汉字（标点、数字）就不再跟着看。
- **JVM**：Rust `what_is_not_asked_about`（拼音不同、字数不同、听到的就是你的词、只删不打、打的不是汉字……一张表）、Rust `the_word_to_ask_about`（问的词和拼音按每个字共有的带调读音）、Rust `typed_by_what_is_no_word_typed_the_window_ends`（码表、联想、粘贴打的不算，窗口结束）、ime-eval uatTest `VoiceRememberUatTest.aNameTypedAgainIsAskedAboutCommonOrNot`（app 的真数据，全拼、连句号删、九键、手写四种改法：「丹丹」改「单单」问；「莉莉」是词库里的常见词，改「丽丽」也问，加了「丽丽」（手动加的、学到的都一样）语音把「莉莉」换成它；「徐静蕾」里的「徐静」、「和瑞典」里的「和瑞」不换）；设备上不跑。

### VO-44 [P2] 同一处改两次：点了记住换掉上一次加的
- **前提**：B0-语音。
- **操作**：照 VO-41 改成「徐婧」点 **记住**，再把「徐婧」删掉重打成「徐靖」，点 **记住**。另做一遍：先手动加好「徐婧」，第一次问的是 **总是换**，点它，再照样改成「徐靖」点 **记住**，最后点 **撤销**。第三遍：「徐婧」没加过，点 **记住**，同一处再问时点 **总是换**，再改成「徐靖」点 **记住**，点 **撤销**，同一处再改成「徐敬」点 **记住**。
- **预期**：第二次照样问（判断时不算上一次加的「徐婧」）；手动添加的词里只有「徐靖」，上一次加的「徐婧」拿掉（本来就有的词不动）；第二个词加不上时，第一个留着。另做的那遍里手动加的「徐婧」还在，只是不再总是换；撤销以后「徐靖」拿掉，「徐婧」又是总是换。第三遍手动添加的词里只有「徐靖」：「徐婧」是问的时候加的，点过总是换也不算你自己加的；撤销以后「徐靖」拿掉，「徐婧」回来，还是总是换；再改成「徐敬」后只有「徐敬」，「徐婧」又拿掉。
- **JVM**：Rust `asked_again_at_the_same_place_the_word_it_adds_takes_the_firsts_place`、`a_word_added_here_then_always_put_in_is_still_added_here`、`asked_again_at_the_place_the_first_word_added_gives_way_to_one_that_adds_till_its_undo`、`a_word_a_correction_added_is_known_as_that_till_its_undo_or_the_field_is_left`（加了、换掉、撤销、再改、本来就有的词、不理、离开框，一张表）；设备上不跑。

### VO-45 [P1] 打开手写改字也问
- **前提**：B0-语音。
- **操作**：照 VO-41 说话，删掉「徐静」，点工具栏的 **手写**，在字母区写「徐」「婧」上屏。
- **预期**：照样问「让语音记住『徐婧』？」；拼音按两个字和语音听到的共有的读音（xu jing）。
- **JVM**：ime-eval uatTest `VoiceRememberUatTest.aNameTypedAgainIsAskedAboutCommonOrNot`（app 的真数据，全拼、连句号删、九键、手写四种改法：「丹丹」改「单单」问；「莉莉」是词库里的常见词，改「丽丽」也问，加了「丽丽」（手动加的、学到的都一样）语音把「莉莉」换成它；「徐静蕾」里的「徐静」、「和瑞典」里的「和瑞」不换）；设备上不跑。

### VO-46 [P1] 不记录的框里、不用我的输入习惯时不问
- **前提**：B0-语音。
- **操作**：在要求不记录的框（`IME_FLAG_NO_PERSONALIZED_LEARNING`：输入测试台 `types` 页的 `no_learning` 框，「不要个性化学习」）照 VO-41 改；再在 **⋯ → 不用我的输入习惯** 时照样改；再在改到一半（删掉了「徐静」）时切到不用我的输入习惯，打「徐婧」。
- **预期**：都不问；不记录的框里语音打的字也不交给引擎。
- **JVM**：`VoiceAskUatTest.aFieldThatLearnsNothingIsNotFollowed`（不交给引擎，只告诉它结束）；设备上不跑。

### VO-47 [P1] 点麦克风说话也问；说话中途改不问；没出字的一段不挡
- **前提**：B0-语音。
- **操作**：点麦克风说「我找徐静」，点停；照 VO-41 改。再点麦克风说话，说的时候用拼音打字，再点停。另说一段「我找徐静」，再按住空格什么都不说（或没听清）松开，然后照 VO-41 改。
- **预期**：说完以后改照样问；说话中途打了字，上一段就不再跟着、也不报给引擎，这一段说完以后才交给引擎；中途没打字，上一段照样跟着。一段没上屏任何字的说话（没听清、没权限、识别出错）不影响上一段：之后改照样问。
- **JVM**：`VoiceAskUatTest.aWordTypedAgainIsAskedAboutAndRememberedOnATap`（点麦克风说的）、`VoiceAskUatTest.whatGoesInWhileTalkingIsNotReported`、`VoiceAskUatTest.aTalkThatPutsNothingInLeavesTheLastFollowed`；Rust `a_gap_filled_and_not_reported_voice_going_on_after_it_the_next_change_is_asked_about`。设备上跑「按住空格没说话之后照样问」。

### VO-48 [P1] 屏蔽过的词、已经手动加过的词不问
- **前提**：B0-语音。
- **操作**：先手动加「徐婧」，照 VO-41 改；再拿掉它、屏蔽「婧」，照样改。
- **预期**：都不问。
- **JVM**：Rust `what_is_not_asked_about`（「已手动加」「含屏蔽的字」两行）；设备上不跑。

### VO-49 [P2] 别的改法：在中间改、选中改、移开光标、表情、不报告选区的框
- **前提**：B0-语音。
- **操作**：语音打出「我找徐静了」后，把光标移到「徐静」后面删掉重打「徐婧」；或选中「徐静」直接打「徐婧」；或在中间打字后把光标移到别处再回来；删一个表情；语音打出「😀我找徐静」后在末尾删掉「徐静」重打「徐婧」；在不报告选区的框里点到中间改字。
- **预期**：看得准是删掉「徐静」重打成「徐婧」的（光标在那一段后面删、选中替换）照样问；弄不清删的是哪一段、光标去了别处、框没报告光标在哪，就不再跟着，不问（宁可不问，不问错）。前面有表情的「😀我找徐静」删掉「徐静」重打「徐婧」照样问「让语音记住『徐婧』？」：表情在别处不碍事，只有删的是表情本身才不再跟着。
- **JVM**：Rust `edits_made_other_ways_than_backspace_at_the_end`（中间删掉重打照样问）、Rust `the_window_ends_where_what_happened_is_not_sure`（框不报告选区：读到的上下文对不上就不问）、Rust `the_anchor_not_read_as_voices_text_waits_for_a_context`、Rust `an_emojis_backspace_is_not_counted`（删的是表情本身不再跟着；「😀我找徐静」删「徐静」重打「徐婧」照样问）、Rust `only_the_last_characters_are_kept`、Rust `what_the_host_read_is_cut_at_its_length`；设备上不跑。

### VO-50 [P0] 别的应用里也问：Chrome（模拟器）；微信、备忘录（真机）
- **前提**：B0-语音；模拟器装了 Chrome（没有就用系统的 WebView Browser Tester）。
- **操作**：在网页输入框里照 VO-41 说话、删掉「徐静」、重打「徐婧」。
- **预期**：问「让语音记住『徐婧』？」（读光标前的字的时机对不对只有在别的应用里看得出）。微信、备忘录要在 6T 上各跑一遍，三处都出提示才发版。
- **设备**：`uat/scripts/12-voice.py` 的 `vo50`（模拟器上的浏览器）；6T 上的微信、备忘录待做。

### VO-51 [P1] 只改一个字不问，第一次说一句怎么让语音记住
- **前提**：B0-语音；这台手机上还没出过这句提示。
- **操作**：语音打出「徐静」后只删「静」、打「婧」。以后再这样只改一个字。把「她」改成「他」。
- **预期**：第一次键盘上方说「把整个词删掉重打，语音才能记住」（没有按钮，不算问过）；以后不再说，引擎也不再找；「她」改「他」不说。
- **JVM**：`VoiceAskUatTest.howToHaveAWordRememberedIsSaidOnce`、Rust `one_character_typed_again_is_told_once_how_to_have_it_remembered`；设备上不跑。

### VO-52 [P1] 没点的下次还问；记住再撤销，打字学到的还在
- **前提**：B0-语音。
- **操作**：照 VO-41 改出「徐婧」不点；再说一次照样改；点 **记住** 再点 **撤销**；之后用拼音再打几次「徐婧」。
- **预期**：第二次照样问；撤销以后，打「徐婧」学到的和从没点过记住时一样（学到的词、次数都一样）。
- **JVM**：Rust `asked_once_in_a_window_again_in_the_next`；设备上不跑。

### VO-53 [P2] 编码行在输入框里：语音的待定文字在框里时打拼音
- **前提**：B-IF，B0-语音的语音包。
- **操作**：按住空格说「今天天气」，还在说时（待定文字在框里）点 n i；说完。
- **预期**：拼音在键盘上方的小条里，不写进框里；说完上屏后框里是说的话，没有多出拼音字母。
- **JVM**：Rust 的金样 `lib/engine-rs/parity/editing/field-in.txt` 的 `route` 行，最后一个数是 1 的（框里有别的待定文字，编码走小条）；反过来的 `CodeInFieldUatTest.voiceTypedOverTheCodeTakesItAwayAndTheCodeFloatsOn`（框里是拼音时语音上屏：拼音拿走、浮到小条）；设备上手工看。

### VO-54 [P1] 生僻字屏蔽：语音结果里没有挡掉的字，含挡掉的字的你的词不替换
<!-- 061-rare-char-block.md §5.3：默认（只挡扩展区）下语音不受影响，要自己造条件 -->
- **前提**：B0-设置（导入了语音包）；在 **用户词库 → 手动添加的词** 里加「徐竫」（xu jing；竫 读 jìng，是三级字，和「静」同音）。
- **操作**：回测试页，按住空格说"麻烦你去找一下徐婧"（VO-38 的片段），松开；按 ⌫ 删掉「一下」后面的，用拼音打 x u j i n g，选「徐竫」，点键盘上方的 **总是换**；删光，再说一遍。删光。**词库与短语 → 生僻字屏蔽** 打开开关，勾上「三级字」，返回；再说一遍。
- **预期**：第一次框里是「麻烦你去找一下徐静」（或别的说法），不是「徐竫」：换不换由语言模型看整句定（VO-38），「竫」这样的字模型给分太低，你的词加分也比不过（用户定：接受，重打一次点 **总是换** 就行）。重打以后键盘上方问「以后总是把『徐静』写成『徐竫』？」（第一次听成别的就写别的），点 **总是换** 后再说是「麻烦你去找一下徐竫」。屏蔽三级字以后是「徐静」（或别的说法），没有「竫」：含挡掉的字的词不当热词，也不当同音替换的目标，标了总是换也一样（屏蔽先把它从用户词里拿掉）。识别结果本身含挡掉的字时换成识别器的下一个说法（几个说法都有它时照识别器写的给），这一项片段里造不出，只由下面的 JVM 行查。
- **JVM**：`cargo test` 的 `held_characters_are_written_first_then_the_blocked_words_in_what_they_made`；模拟器上（导入了语音包）跑重打、总是换和屏蔽这几步。

### VO-55 [P1] 松开后很快出字
<!-- 061-voice-960-impl-report.md：松开到出字的时间（1920 ms 分块、补零 2.42 s；960 ms 分块量过没采用） -->
- **前提**：B0-语音（基础语音包 v4）。
- **操作**：长按空格说"今天天气很好"，说完就松开；再用"我们走吧"做一遍。
- **预期**：松开后很快（真机约 1.4 秒）框里是「今天天气很好」「我们走吧」。
- **JVM**：无（时间只在设备上量）。
- **模拟器**：播 `jintian`、`zouba`，抬起定在语音结束时（同 VO-23 的计时，偏移在 [−100, +100] ms 的才算），每段数 3 次：字要对，调试日志 `voice timing:` 的 `stopToSaidMs`（松开到上屏）中位数 ≤ 1500 ms（粗线：2026-11-14 同一台模拟器两次的中位数 1029 和 509 ms，差一倍；真机那条才是门槛）。字对、只是时间超了，先在只开一台模拟器时重跑，重跑还超才算变慢。
- **真机（发版时）**：OnePlus 6T 上同样做 30 句以上，长短都有，`stopToSaidMs` 平均 ≤ 1.45 s、九成 ≤ 1.85 s（2026-11-14 实测 40 句：1920 ms 分块 1.38 s、1.74 s；量过没采用的 960 ms 分块 1.24 s、1.37 s）。

### VO-56 [P2] 用户词以「酒店」开头时，说「九键」不被听成酒店
<!-- 20bbb03e0：热词只开了个头就到了一段的末尾，不再加分（n-best 按 FinalizedLogProb 排） -->
- **前提**：B0-设置（导入了语音包），在 **词库与短语 → 用户词库** 里手动加「酒店式公寓」（拼音 jiu dian shi gong yu）。
- **操作**：回测试页，按住空格说"九键输入法"，松开。
- **预期**：框里是「九键输入法」或「9键输入法」（数字怎么写只由整理模型定），没有「酒店」（以前用户词或语音包的热词以「酒店」开头时，没说完的热词也加分，「九键」常被听成「酒店」）。
- **JVM**：无（在语音识别的原生代码里，`~/voice-eval` 的九键片段集量过：手动加词后 396 段里对的从 283 到 306）。
- **模拟器**：播 `jiujian`（`uat/tools/voice-clips.py` 生成，要 `~/voice-eval` 的模型），同 VO-14。

### VO-57 [P1] 说话时别的应用的声音暂停，说完交还
- **前提**：B0-语音。
- **操作**：点工具栏的麦克风，出现盖层和「正在听…」时看系统的音频焦点（`adb shell dumpsys audio` 里的 Audio Focus stack）；再点一下麦克风结束，盖层收起后再看一次。
- **预期**：说话时音频焦点在本应用，是短暂获得（`GAIN_TRANSIENT`，在放的音乐因此暂停，不是只压低音量）；结束后本应用不再占着焦点（交还，音乐可以接着放）。**语音输入 → 说话时暂停播放** 关掉时说话不要焦点；说着时别的应用要走焦点（来电响铃、闹钟）就马上结束、不再续录，已经说的上屏，之后手指上滑、松开都不取消、不再上屏一遍（那一刻已经上滑到取消区的，当作取消、不上屏）；通知音、导航播报这类只压低音量的不打断。
- **JVM**：`VoiceFocusTest`（要的是短暂焦点、被拒照常录、哪些失去焦点算打断）、`DeviceVoiceModelsMicrophoneTest.theFocusIsHeldWhileRecordingAndGivenBackHoweverItEnds`（松开续录完、取消/收起键盘/读卡住时关掉、麦克风出错，三种结束都交还）、`.switchedOffNothingIsAsked`、`.anotherAppTakingTheFocusIsToldOnce`、`VoiceFocusUatTest`（开关、按住和点麦克风时被打断、已在取消区时被打断即取消、打断后识别中手指上滑松开或触摸被收走、点一下）、ime-core 的 `VoiceTapTest.anInterruptionStopsWithNoTail`；`:app:testDebugUnitTest`、`:app:testDebugUnitTestAt29`。
- **模拟器**：设备上照跑，看系统真把焦点给了输入法（目标 API 35 起系统可能拒绝不在前台的应用）、结束后真交还；模拟器上没有放音乐的应用，音乐真的暂停、接着放在 VO-58 真机上看。

### VO-58 [P1] 真机：放着音乐说话，音乐暂停，说完接着放
- **前提**：B0-语音，真机；用一个音乐应用（系统自带的或常用的）在后台放着歌，声音外放。
- **操作**：① 回测试页按住空格说「今天天气很好」，松开；② 点工具栏的麦克风说「我们走吧」，再点麦克风结束；③ 再按住空格说话，说到一半让另一部手机打进电话（或者用系统时钟设一个一分钟后的闹钟，等它响），挂断/关掉后看框里；④ 在 **语音输入** 里关掉 **说话时暂停播放**，回测试页按住空格说话；⑤ 打开开关，按住空格说话时让微信或 QQ 收一条消息（应用在后台，提示音开着）。
- **预期**：①② 一按下（麦克风打开）音乐就停，框里是说的话、没有歌词；松开或点结束后约半秒内音乐接着放（个别播放器要手动点播放，记下是哪个）。③ 铃声一响语音就结束，已经说的上屏，之后松开手指不再上屏一遍；铃声没进框里（来电时手指已上滑到取消区、卡片是红的：什么也不上屏）。④ 音乐不停。⑤ 记下说话有没有被提示音打断（应用自己放的提示音可能要短暂焦点，会当作来电结束说话）。
- **JVM**：同 VO-57（焦点的请求、交还和打断）；音乐应用怎么响应焦点是它们自己的，只能在真机上看。

### VO-59 [P1] 语音没换的地方再改一次，问「以后总是换」
<!-- learning: 063-voice-model-replace；用户 2026-11-20 定 Q6 按推荐 -->
- **前提**：B0-语音；在 **用户词库 → 手动添加的词** 里加「攻势」（gong shi）。
- **操作**：在「普通文本」框按住空格说"推导这个公式"，松开（框里是「推导这个公式」，见 VO-38）。按 ⌫ 删掉「公式」（连句末标点也行），用拼音打 g o n g s h i，选「攻势」。看键盘上方；点 **总是换**。删光再说一遍"推导这个公式"。最后打开 **用户词库 → 手动添加的词**，点「攻势」，点 **取消语音总是换**，回到「普通文本」框再说一遍。再把它标回总是换：照上面说"推导这个公式"、删掉「公式」重打「攻势」、点 **总是换**；回到手动添加的词，在「攻势」的 **编辑** 里只改读音（改成 gong si，字不动），看它下面那行；再编辑把字改成「功势」，看它下面那行。
- **预期**：重打以后键盘上方问「以后总是把『公式』写成『攻势』？」，带 **总是换** 按钮（不问「记住」：已经加过）；点了提示变成「语音以后总是写『攻势』」带 **撤销**；再说就是「推导这个攻势」（不再看整句）。手动添加的词里「攻势」下面写着「gong shi · 语音总是换」，点它的菜单里有 **取消语音总是换**，点了回到看整句换。只改读音时「语音总是换」还在；改了字就没有了（改出来的是另一个词）（只在 JVM 上断言）。没加过的词改在语音不换的地方也问「以后总是把…写成…？」，点了加进手动添加的词并且总是换；点 **撤销** 只取消总是换（原来就加了的词还留着，这次加的拿掉）。只标在手动加的词上，删掉这个词、全部清空时一起拿掉；删了再点 **撤销**（词库页或候选长按删的都一样）跟着回来。学习备份（`.fxlb`）和设置备份 zip 带着它，恢复时和手机上的合起来。
- **JVM**：Rust `where_the_word_model_would_not_put_it_in_asked_whether_always_to`（模型不换的地方问「总是换」；已加过的问「总是换」，已总是换的不问）、app `UserDataManagerTest.aBackupsLearningIsLeftToMergeThePhonesKept`（zip 恢复合并）、ime-eval uatTest `VoiceRememberUatTest.aWordTheModelDoesNotTakeThereIsAskedAboutAlwaysAndPutInAfter`（app 的真数据）；模拟器上（导入了语音包）跑问、点、再说，再到词库里看「语音总是换」、取消、再说这一段。

### VO-60 [P1] 增强语音包：按住说一句短的
- **前提**：B0-语音，但语音包是**增强语音包**（`youmo-voice-enhanced-v1.youmopack`，资源包页导入，见 ST-230；模拟器上 `uat.py packs --port <端口> --voice-fun`）；arm64、有 dotprod 的手机或模拟器。
- **操作**：在「普通文本」框长按空格，出现"正在听…"后说"今天天气很好"，松开。再到 **语音输入** 页看 **语音包** 那一行。
- **预期**：同 VO-02：说的时候框里先出带下划线的待定文字，松开后框里是「今天天气很好」，没有重复；标点是增强包自己写的；增强包没写句末标点时，语音整理按 **句末句号** 补（见 VO-69）。**语音包** 那一行写「当前：增强语音（Fun-ASR-Nano）」；说过几次以后后面加「估计：这台手机说话时就出字」或「说完一段出一段」。打开详细日志（或 debug 包）时 logcat 有一行 `voice timing: engine=fun tier=stream …`，只有数字。
- **JVM**：`VoiceEngineSwitchTest`（按装的包选 X-ASR 或 Fun、format 1 的包当基础包、按键页那一行和估计）。模拟器上 `uat.py run --voice-fun` 跑（手机上手工跑，资源包页导入增强包）；debug 包可以 `content call --uri content://<包名>.voiceclip --method marks --arg strip` 改成去掉增强包的标点、由语音整理加（对比用，正式版总是保留）。
- **鸿蒙**：估计写在 **设置 → 语音输入** 的 **语音包** 一行后面，没说过话时没有，基础包也没有；由 youmo-engine-ohos 的 `the_settings_row_says_whether_the_enhanced_pack_writes_while_one_speaks` 断言。

### VO-61 [P1] 增强语音包：点麦克风说一分钟，中间多次停顿
- **前提**：同 VO-60。
- **操作**：点工具栏的麦克风，照一段约 60 秒的文字念，中间停顿四五次（每次 1–2 秒）；念完等最后一段显示出来、定下来，再点麦克风结束。
- **预期**：说着时框里大约每 2 秒更新一次正在说的那段（手机慢时间隔变长）；停顿后前面的一段定下来（整块重认一遍可能换掉几个字），之后不再变；结束后框里是整段话，**没有重复的句子或片段**，停顿处的段落都在；点了结束马上上屏（VO-78）。
- **JVM**：`cargo test` 的 `talks_as_kotlin_has_them`（按假时钟跑的说话金样）；模拟器上 `uat.py run --voice-fun` 跑（同 VO-60）。

### VO-62 [P1] 增强语音包：调慢、发热、积压时的提示各只出一次
- **前提**：同 VO-60，**debug** 包。
- **操作**：① `adb shell content call --uri content://<包名>.voiceclip --method slow --arg 3`，按住空格说 30 秒，松开；② `--method slow --arg 1`、`--method hot --arg on`，再按住空格说 30 秒，松开；③ `--method slow --arg 8`、`hot off`，按住空格连着说不停，直到状态行有提示，继续说到麦克风停。每段看状态行和 `voice timing:`（按住说、松开后才有 `stopToSaidMs` 那一行；点麦克风结束只有 `voice timing: tapToTypedMs` 一行，没有 stopToSaidMs 那行）。
- **预期**：① 出字间隔变长（`intervalMaxMs` 大于 2000），说完仍是整段、不重复，松开后超出松手预算的段落按片的文字上屏（`wholesDropped` 可能不为 0）。② 状态行一次「手机有点热，说完一段出一段」，之后每说完一段出一段（`tier=part_by_part`）。③ 积压过 30 秒时一次「识别跟不上，说完会慢一些」，满 60 秒时「识别跟不上太多，已停止收音」，麦克风停（像来电打断：已经说的照常识别上屏，手指还按着也不再收音）；每句只出一次。
- **点麦克风**：`--method slow --arg 1`、`--method hot --arg on`，先说一遍让模型读进来，再点麦克风说「今天天气很好」，说完**马上**点那一层：那一层留到识别完才收起，整句上屏，不提示「没有听清」。再说一句、停到字显示出来再点：马上上屏、收起（youmo-voice `voice/tests/run.rs` 的 `a_tap_on_a_hot_phone_recognizes_the_part_that_shows_nowhere_yet`）。
- **JVM**：`VoiceFunUatTest.itsNoticesShowAndFallingTooFarBehindStopsTheMicrophone`（提示显示、停止收音当作打断，说过的照常上屏）、`VoiceHeatTest`（温度状态、API 30 起的余量、省电模式经 `heat_tier` 定档；API 29 没有余量）、`SlowedRecognizerTest`。设备上手工跑（同 VO-60）。
- **鸿蒙**：harness `TypingHarness/thePhonesHeatIsToldAtTheStartAsItChangesAndEveryTenSeconds`、youmo-engine-ohos `voice::tests::a_hot_phone_hears_the_enhanced_voice_part_by_part`。温度到「热」（`ThermalLevel` 3）以上或开着省电模式时说完一段出一段；真机上打开省电模式按住空格说两段，状态行一次「手机有点热，说完一段出一段」。

### VO-63 [P1] 增强语音包：识别正在跑时松手、取消、换输入框、收起键盘
- **前提**：同 VO-60（debug 包可以先 `slow --arg 3`，让每次识别跑得久一点）。
- **操作**：分别在说话中途（框里刚更新）：① 松开手指；② 上滑取消；③ 点麦克风说话时点另一个输入框；④ 收起键盘；⑤ 说一段很长的话后松手，等它一段段出完。
- **预期**：① 已经定下的段和最后一段都上屏一次，不重复。② 什么都不上屏。③④ 已经听到的上屏到原来的输入框，一次。⑤ 松手 15 秒后还在一段段出字时不放弃（从最后一次定下一段算 15 秒）；真的卡住时已经定下的照常上屏，提示"最后几个字可能没识别完"。之后马上再说一句照常能用（上一次的识别不挡着这一次）。
- **JVM**：`VoiceFunUatTest.itIsGivenUpByItsOwnClock`（松手 15 秒后增强包放弃；被打断的识别也一直不回时，会话再等 15 秒，把定下的上屏并提示"最后几个字可能没识别完"）、`VoiceFunUatTest.itsClockRunsFromTheLastFinalTextNotTheLift`（松手后 10、20 秒还各定下一段：松手 34 秒仍不放弃，从最后一段起 15 秒放弃、再等 15 秒提示）、`VoiceLeaveUatTest.aFunCallRunningWhenTheTalkEndsHoldsTheModelsTillItReturns`（说话结束时识别还在跑：模型等它回来才释放，并打断它）；youmo-voice `voice/tests/run.rs`（模型一直没进来时 15 秒放弃，说模型载入失败；`the_enhanced_voice_gives_up_by_its_release_and_its_clock`：松手后尾巴还没读完时按基础的 15 秒放弃，读完后问增强包自己的时钟，没超时 1 秒后再问，超时或活已做完就放弃、再等 15 秒收尾）。设备上手工跑（同 VO-60）。

### VO-64 [P1] 增强语音包：屏蔽词不上屏，生僻字按文档
- **前提**：同 VO-60；屏蔽一个词（候选长按 → 屏蔽，或用户词库），生僻字屏蔽打开。
- **操作**：说一句含这个屏蔽词的话；再说一句会认成生僻字的话（比如人名里少见的字）。
- **预期**：屏蔽词不上屏：换成词典里同音同长的另一种写法（声调也要一样），换不了就重认这一段时不许出它，还有就删掉，删掉处不留多余的标点（docs/other-input-methods.md「增强语音包」）。生僻字换成同音的常用字（一、二级字），换不了就保留。
- **JVM**：youmo-voice `voice/tests/rules.rs` 的 `held_characters_are_written_first_then_the_blocked_words_in_what_they_made`（先换生僻字再换屏蔽词）、`a_blocked_word_is_written_another_way_that_sounds_the_same_else_recognized_again`、`each_word_is_asked_once_a_talk_as_the_shown_text_grows`（每个词一次说话只查一次）、`a_word_with_no_answer_is_asked_again_once_as_a_timed_out_answer_is_empty_too`（查不到的再问一次，超时不算数）、`the_same_texts_held_characters_are_not_scored_again`（同一段文字的生僻字不重复打分）。模拟器上 `uat.py run --voice-fun` 跑（同 VO-60）。

### VO-65 [P1] 第一次用语音时先显示「加载中…」，模型读进来才显示「正在听…」
- **前提**：同 VO-60（基础语音包也一样）；冷启动：刚导入语音包、刚装好，或者 `adb shell am force-stop <包名>` 后第一次用语音（模型不在内存里；用完 2 分钟内再用不加载，增强语音包 1 分钟内）。
- **操作**：长按空格不松手，看语音卡片的状态行和麦克风那块的波形，直到状态行变成"正在听…"，说"今天天气很好"，松开。再点工具栏麦克风做一遍（冷启动重来）。设置里打开 **关闭动画** 再做一遍。
- **预期**：模型读进来之前状态行是"加载中…"，波形处有一个亮条从左往右走（颜色跟卡片主题的麦克风颜色），**不显示"正在听…"**，也不振动；模型读完、麦克风也开了，才变成"正在听…"并短振一下，这时开始说。上屏「今天天气很好」。关闭动画时波形不动，只有"加载中…"文字。增强包的「手机有点热…」「识别跟不上…」提示出了以后，点麦克风说话时也一直留在状态行上，不被"正在听…"或"麦克风没有声音"盖掉。模型已经在内存里时不出现"加载中…"。
- **JVM**：ime-core `VoiceCardStatusTest`（状态行的先后：取消 > 提示 > 麦克风没有声音 > 加载中 > 正在听 > 准备中；只在模型和麦克风都好了才振一次）、app `VoiceFunUatTest.whileTheModelsLoadTheCardSaysLoadingThenListening`（按住的卡片）、`VoiceTapUatTest.theTappedCardSaysLoadingTillTheModelsAreInAndKeepsANotice`（点麦克风的卡片，提示留着）；模拟器上 `uat.py packs --voice-fun` 后冷启动第一次用语音截图。

### VO-66 [P1] 增强语音包：你的词告诉模型，同音替换只剩「总是换」
- **前提**：同 VO-60；用户词库里手动加「徐婧」（xu jing）、「攻势」（gong shi），另加「何芮」（he rui）并设成「语音总是换」。
- **操作**：按住空格说"麻烦你去找一下徐婧"，松开；删光，说"许静来了"；删光，说"推导这个公式"；删光，说"和瑞一起去"。
- **预期**：第一次是「麻烦你去找一下徐婧」：松手后整段重新识别时，读音（不看声调，z/zh、c/ch、s/sh、n/l、in/ing、en/eng 也算）跟听到的对得上的你的词最多 5 个告诉模型，模型自己写成「徐婧」；说的时候显示的可能还是「徐静」。第二次多半也是「徐婧来了」或「许静来了」，由模型听，不再按声调替换。第三次仍是「推导这个公式」（模型不会因为告诉了它就硬换）。第四次是「何芮一起去」（总是换的照样直接换）。**⋯ → 不用我的输入习惯** 时都照听到的写，不告诉模型。
- **JVM**：Rust `only_the_always_words_stay_hard_replaced_beside_the_hotword_prompt`；`lib/funasr/host-test.sh` 的 `Hot.ListedAsTheEvalWroteThemWhatBreaksTheListLeftOut`；模型上的效果用 `fa-replay --hot`（lib/funasr/README.md）。设备上手工跑（同 VO-60）。

### VO-67 [P1] 改错时声调不同也问要不要记住
- **前提**：B0-语音（两种语音包都一样）。
- **操作**：说"我找许静"，整个删掉「许静」，用拼音 xujing 重打「徐静」。再手动加「徐静」后照样改一次。
- **预期**：第一次问「让语音记住『徐静』？」，点 **记住** 加进手动添加的词；不问「以后总是换」（同音替换要声调一样，换不了，记住以后是识别时往它上面听）。已经加过的第二次不问。拼音不同的（「徐静」重打成「许金」）照旧不问（VO-43）。
- **JVM**：Rust `another_tone_of_the_same_syllables_is_asked_about_voices_judgement_not_asked`。设备上照 VO-41 的方法跑。

### VO-68 [P1] [共用] 隔开又说一遍的同一个词不被语音整理删掉
- **前提**：B0-语音（两种语音包都一样）。
- **操作**：按住空格说"这个东西可能有两三种可能吧"，松开；删光，说"可能可能可能是这样"。
- **预期**：第一次两个「可能」都在；第二次紧挨着的重复删掉，只剩一个「可能」。「嗯」「啊」这类声音再说一遍照样删。
- **JVM**：Rust `a_word_said_again_apart_is_kept_a_stutter_still_goes`（20 个字以内说过、中间隔着不是声音的字的保留，前一遍被删了也保留；叠词「妈妈」、A不A「喜欢不喜欢」保留；紧挨着的、两份并排里的、中间只隔「嗯」的、声音、超过 20 个字的照删；第一次出现在上一个窗口里也认得）；Rust `a_sentence_said_again_after_a_stop_or_a_pause_is_kept`；`youmo-eval voice-post --source tagged --guard off|on` 量整个守卫（F2-1000：增强包 blk12 写法 CER 14.30 → 13.92%，基础包 14.15 → 13.67%）。设备上手工跑。

### VO-69 [P1] [共用] 增强语音包：识别没写句末标点时补上
- **前提**：同 VO-60；**语音输入 → 句末句号** 先用默认「按输入框」，再改成「照说的保留」。
- **操作**：在普通多行框里按住空格说一句较长、一口气说完的话（"需要改正的也就是通顺和标点符号的正确位置"），松开；删光，说"好的"；改成「照说的保留」后再说一次"好的"；点麦克风连说两段中间停一下。
- **预期**：第一次句末有句号（识别本身没写时由语音整理补上）；"好的"按输入框处理时不加句号（很短的一句），照说的保留时是「好的。」；两段之间的接缝处不补标点（只看识别本身写的；停顿不到 3 秒、去掉了识别写的句号的接缝除外，见 VO-70），只补整段话的最后。识别本身写了句末标点的照它的。
- **JVM**：`cargo test` 的 `a_talk_fun_left_unmarked_ends_with_the_taggers_stop`。设备上手工跑（同 VO-60）。

### VO-70 [P1] [共用] 增强语音包：中间停顿不到 3 秒的地方不断句
- **前提**：同 VO-60；**语音输入 → 句末句号** 用默认。
- **操作**：点工具栏麦克风，说"我们明天早上八点在公司门口集合"，在「集合」前停 2 秒左右再说完，等最后几个字显示出来再点麦克风结束；删光，说"今天天气不错"，停 4 秒，再说"我们去公园吧"，同样等显示出来再点结束。
- **预期**：第一句中间不出现句号（「我们明天早上八点在公司门口集合」或在停顿处是逗号）；停顿前已经上屏的部分只有到最后一个逗号为止，停顿后那一小截和后面一起重新识别，之后整句不重复、不丢字。上屏过的字不会再变。第二句停了 4 秒，前一句照识别写的保留句号（「今天天气不错。我们去公园吧」）。接缝怎么认（`seamsMid`/`seamsLast`、`seamDownsMid`/`seamDownsLast`，停顿超过 3 秒的不算）只在 JVM 上断言：点麦克风结束只有 `voice timing: tapToTypedMs` 一行，没有 stopToSaidMs 那行。手机慢、来不及带上前一块时，停顿处识别写的句号去掉，由语音整理按前后文决定写不写、写什么（两边都是数字或英文时句号保留，「100。200」不会连成「100200」；语音整理没生效时照识别写的句号上屏）。
- **JVM**：`cargo test` 的 `a_seams_taken_out_stop_is_the_taggers_mark_there_and_never_typed`、`cargo test` 的 `a_block_after_a_pause_under_3_s_is_recognized_with_the_end_before_it`；`lib/funasr/host-test.sh` 的 `Seam.ForcedPrefixStaysInTheSequenceNotInTheText`、`Seam.ARepeatInThePrefixIsNeverCut`；模型上的效果用 `fa-replay --seam`（lib/funasr/README.md）。设备上手工跑（同 VO-60）。

### VO-71 [P1] 语音写法：单位写成符号
- **前提**：B0-语音（两种语音包都一样）。
- **操作**：在「普通文本」框按住空格说"这个药每次吃五十毫克"，松开；到 **语音输入 → 语音写法** 打开 **单位写成符号**，回来删光再说一遍；删光，说"买了五克拉的钻石"。再删光，点工具栏的麦克风（边说边上屏）连着说这两句，再说「这个电影十分有趣」「今天天气很好」，每句中间停一下，说完等「天气很好」显示出来再点盖层。两种语音包各跑一遍（`uat.py run --voice-fun` 跑增强包）。
- **预期**：开关关着（默认）时是「这个药每次吃50毫克」；打开后是「这个药每次吃50mg」，说着时待定文字和语音卡片上也是「50mg」，不出现「50毫克」；「克拉」不换（「买了5克拉的钻石」，不是「5g拉」）。点麦克风说时，第一句后面又说了 16 个字以上它才定下来先上屏（基础语音包按这个冻结），先上屏的和卡片上的都是「50mg」，说的过程中不出现「50毫克」，最后框里四句都在；点的时候还待定的那段直接上屏、不经过整理，数字可能还是汉字（0.7.1 起点麦克风结束不再整理，见 docs/other-input-methods.md）。数字是汉字的（「几厘米」）、单位后面紧跟数字的（「1米8」）、度、秒都不换（只在 JVM 上断言）。
- **JVM**：`VoiceWritingPageUatTest.theSwitchIsTheSetting`、`VoiceWritingPageUatTest.aTalkWritesAsTheFileAndTheSwitchSayNow`；`.aSaidWrittenAsItselfIsNoRewrite`；`youmo-eval voice-post --writing units` 量误换（F2-2500 基础包：见 specs/voice.md）。模拟器上跑开关前后各一次。

### VO-72 [P1] 语音写法：你定的写法，导入和读不懂的行
- **前提**：B0-语音；`uat/fixtures/voice-writing.txt` 放进手机的「下载」（三行：`微信<Tab>WeChat`、`微 信<Tab>x`、`公斤<Tab>kg<Tab>数字后`）。
- **操作**：**语音输入 → 语音写法 → ⋮ → 导入**，选这个文件，看确认框，点确定；看列表；回到「普通文本」框按住空格说"发微信给我"，再点麦克风说三遍（每遍中间停 2.5 秒）。两种语音包各跑一遍。再点 **+** 加一条说法带空格的（「微 信」），看提示；**⋮ → 导出** 存一份看内容。**⋮ → 删除全部** 后点 **撤销**。
- **预期**：确认框写「新增 2 条，更新 0 条，跳过 1 行」，下面「第 3 行「微 信	x」：说法里不能有空格和标点」；列表里「微信 → WeChat」和「公斤 → kg」（下面一行「只在数字后面换」）。说出来是「发WeChat给我」，点麦克风说的三句也都是（三句都留着），说着时不出现「微信」。基础语音包要识别器把三句分成三段（`voice talk:` 的 `kept=3`）才算数，没有 `voice talk:` 一行算失败：停得太短连成一段时，同一段里说两遍算口吃、删掉一遍，这是规定如此，不算失败。在这一页改了写法以后很快离开、回来再改再离开，存下的是最后一次改的；存不进去（比如手机没空间）时提示存失败，这一页仍显示没存进去的那些，下次离开这一页时再存一次（只在 JVM 上断言）。加的那条在说法框下提示「说法里不能有空格和标点」、不加进去。导出的文件第一行 `# youmo-voice-writing 1`，后面一行一条。手机上的文件有读不懂的行时（新版本存的、手改坏的），那几行不用、其余照常，键盘上方提示一次，这一页顶上写着有几行读不懂；新版本存的这一页不打开、不写（只在 JVM 上断言）。**备份全部** 带着它，从旧备份（0.7.0 以前）恢复后没有语音写法（只在 JVM 上断言，和 WD-55 的生僻字屏蔽同一套备份规则）。删除全部能撤销，读不懂的那几行也回来。
- **JVM**：`VoiceWritingTest.aRuleIsCheckedAsTheFileAndThePageKeepIt`、`.theFileReadsBackAsWritten`、`.linesThatDoNotReadAreSkippedAndKeptTheRestRead`、`.aLaterVersionReadsAsNone`、`.atMostSoManyRules`、`.anImportReplacesTheSameSaidAndAddsTheRestTillFull`、`.theFlagWrittenInTraditionalCharactersReadsAndIsWrittenBackSimplified`、`.theHeaderIsFoundUnderCommentsAndLinesNotReadAreKeptAsTheyWere`、Rust `the_writing_rules_read_written_and_used`、Rust `a_sentence_said_again_after_a_stop_or_a_pause_is_kept`；app `VoiceWritingManagerTest`（写了读回来、读不懂的行留着、新版本的不写）、`VoiceWritingPageUatTest.aRuleIsEditedAndDeletedInItsDialog`、`.savesOneAfterAnotherGoInAsMade`（连着离开几次，留下的是最后一次改的）、`.aSaveThatFailedIsMadeAgainAtTheNextLeave`（存失败时提示，下次离开再存）、`VoiceTapUatTest.whatIsSaidIsWrittenByTheRulesTheListenerHandedOver`（说出来的按交给识别那边的写法换）、`VoiceWritingPageUatTest.aLaterVersionsFileIsNotOpened`（新版本存的：提示后退出这一页，文件不变）、`.theKeyboardSaysOnceWhatDoesNotRead`（读不懂几行、新版本的、读不了的，键盘上方各提示一次）、`.aSaveTheFileTimeMissesIsReadAll`、`UserDataManagerTest.theConfigDataAndThemesAreBackedUpWhereBackupsHaveThemAndRestoredIntoTheirOwnDirectories`／`.theUsersTextFilesFollowTheBackupItsCollectionsAndDotEntriesStay`（`data/voice/writing.txt` 跟着备份走）；模拟器上跑导入和说。

### VO-73 [P1] 增强语音包：只有底噪不打字
- **前提**：同 VO-60。
- **操作**：点工具栏麦克风，什么都不说，听 10 秒房间里的底噪（或开着水龙头、风扇、坐在车上），点麦克风结束。
- **预期**：框里为空：声音不小、没有听出人声的那一段，增强语音识别成什么（「I'm sorry.」「哈哈」）都不显示、不上屏，和基础语音一样（VO-09）。
- **JVM**：`cargo test` 的 `talks_as_kotlin_has_them`、`quiet_golden_cases`。
- **模拟器**：点麦克风后播 `noise-throat`（同 VO-09），播完点麦克风结束，框里为空，`voice talk:` 的 `vadWindows` 大于 0（点麦克风结束没有 `voice capture:` 那行）。分段用的 silero 概率（第二个实例，每窗带上前 64 个样本）和判人声用的标记（基础 VAD 自己缓冲，晚一窗）都没听出人声，这段噪声连块都开不了（`voice talk:` 的 `blocks=0`；点麦克风结束只有 `voice timing: tapToTypedMs` 一行，没有 stopToSaidMs 那行），开了块却没听出人声的那条路只有 JVM 测得到。

### VO-74 [P1] 增强语音包：小声说也听得出
- **前提**：同 VO-60。
- **操作**：手机放桌上约 50 cm，长按空格小声说"我们走吧"，松开；再小声说"你好"。
- **预期**：框里分别是「我们走吧」「你好」，不是"没有听清"、不是什么都没有。0.7.0 测试包 3 的增强语音在这里一个字都不出：分段的 silero 只拿到窗本身、没有前面的 64 个样本，小声时概率掉到阈值以下，块都开不了。
- **JVM**：`cargo test` 的 `the_cut_odds_scored`、`each_whole_window_is_asked_once_with_its_context`；真的 silero 在 JVM 上跑不了，概率本身只在设备上测。
- **模拟器**：同 VO-24 播 `zouba-q44`、`nihao-q44`，判定和电平条件同 VO-24；另外每次都看总开着的 `voice talk:` 一行：`engine=fun`、`oddsSpeech` 大于 0（分段的 silero 听出了人声）、`blocks` 至少 1，否则这次算错，写上是 VAD 没听出还是安静判断丢了。再长按空格说「今天天气很好」，说完不松手就收起键盘：这一行是 `end=closed`（或 cancelled），`oddsSpeech` 和 `blocks` 仍是这次听到的数（都大于 0），不是 -1。

### VO-75 [P1] 增强语音包：屋里有底噪时小声说（约 0 dB 时已知会不出字）
- **前提**：同 VO-60。
- **操作**：同 VO-32，在有风扇或空调声的屋里小声说"我们走吧""你好"。
- **预期**：说得和底噪差不多响（约 0 dB）时可能什么都不出，这是已知限制：分段的 silero 在这样的小声上概率随窗口落点变（「我们走吧」在 0.12 到 0.39 之间，「你好」到 0.3 的窗也只有几个），只有部分落点能到阈值（v5 时 0.3，现在 v6.3 的 0.35），到不了就一块都不开；不另加「听到声音但没开块就整段识别」的兜底（用户 2026-11-28 定，怕噪声和旁人说话上屏）。出字时要对，不能出别的字：v6.3 在这里比 v5 更常开块，开头往前只留 0.3 s 时，块开得晚的那几次「我」只剩一半、写成「你们走吧」，所以开头往前留 0.5 s。
- **JVM**：`cargo test` 的 `quiet_golden_cases`、`the_enhanced_voices_cuts`。
- **模拟器**：播 `zouba-q44-room`、`nihao-q44-room`，判定同 VO-74；什么都没打、`voice talk:` 里 `blocks=0`（一块没开）且 `end=done` 时记为已知限制、算对；开了块就要打对；「你好」算数的 3 次里至少要有 1 次打出来（不然分段在底噪里整个听不见了也看不出）。

### VO-76 [P1] 增强语音包：最后一个字说得轻也不丢
- **前提**：同 VO-60。
- **操作**：长按空格说"今天天气很好"，最后的"很好"说得明显轻，说完停一下再松开。
- **预期**：框里是「今天天气很好」，最后的「很好」不丢。说得轻的尾字，silero 的概率比声音先落下去；分段在停顿开始处往后多留 0.3 s（开头往前留 0.5 s），尾字才在块里。
- **JVM**：`cargo test` 的 `the_enhanced_voices_cuts`、`a_block_after_a_pause_under_3_s_is_recognized_with_the_end_before_it`。
- **模拟器**：播 `jintian-t15`（`jintian` 讲话最后 0.8 s 及其后降 15 dB），3 次都要是「今天天气很好」；`voice talk:` 一行要 `engine=fun`、`blocks` 至少 1。

### VO-77 [P1] 开车时低沉的轰鸣声里说话照常打字，只有轰鸣不打字
- **前提**：B0-语音（基础语音包、增强语音包都要跑）。
- **操作**：坐在开着的车里（发动机、路面的低沉轰鸣），长按空格说"我们走吧"，松开；再长按空格不说话，听 6 秒车里的声音，松开。
- **预期**：第一次框里是「我们走吧」，不是"没有听清"；第二次框里什么都不多。判断人声的 silero 拿的是滤掉 150 Hz 以下的一份（识别用的声音不变）：车里轰鸣的能量大多在 150 Hz 以下，不滤时人声的概率被压到阈值以下，基础语音把识别出的字当噪声拦下，增强语音一块都不切，松手就是"没有听清"。风噪、路噪、空调这类宽频的噪声滤不掉，不在这条里。这项修复离 silero 的边缘不远：同一句话叠在同一段车内噪声的 30 个不同位置上，滤后在噪声比人声高 25 dB 时 30 次都听得出，高 30 dB 时只有一半，高 35 dB 时都听不出；开头轻的一两个字也可能不在块里（`car-speech` 的「党和人民」，增强语音丢了，v5 和 v6.3 一样）。
- **JVM**：`cargo test` 的 `a_sentence_in_a_cars_rumble_is_cut_once_high_passed`、`quiet_golden_cases`、`a_read_gained_and_high_passed`。
- **模拟器**：播 `zouba-car`（`zouba` 叠 TCAR、噪声比整段（含前后补的静音）高 25 dB，只比说话那段约高 22 dB；离线算 silero v6.3 概率，不滤最高 0.61、没有人声标记，滤后 1.00），3 次都要是「我们走吧」，增强语音包上 `voice talk:` 一行的 `blocks` 至少 1；再按住 6 s 播 `car-only`（同一段车内噪声 8 s），框里不多字。每次 `voice capture:` 的 `vadWindows` 都要大于 0。

### VO-85 [P1] 灵敏度：三档，试一试灵敏度
- **前提**：B0-语音（两种语音包都一样）。
- **操作**：打开 **设置 → 语音输入**，看 **灵敏度** 和 **试一试灵敏度**；点 **试一试灵敏度**，对着手机正常说「你好」，再很小声地说「我们走吧」，看框里三档；点「很高」，关掉框；再打开试一试，框开着时回桌面，回来再旋转屏幕；回到「普通文本」框很小声地按住空格说「我们走吧」。最后把 **灵敏度** 改回「标准」。
- **预期**：**灵敏度** 默认「标准」，三档是「标准」「高：小声说话也能听到」「很高：很小声时用，适合安静的地方」；**试一试灵敏度** 在 **说话** 一组、灵敏度下面。框里一条音量跟着声音动，正常说话后三档都写「听到了」；小声说话时，标准档听到的，高和很高也一定听到（灵敏度越高听到的越多）。点「很高」后关掉框，**灵敏度** 一行写「很高…」，说话时按很高的门槛判断。框开着时回桌面或旋转屏幕，框关掉、麦克风指示灯熄灭（试一试不在后台一直听）；麦克风自己停了时框里写「麦克风停了：关掉再试一次」。语音包用不了时这两行和别的行一起灰掉。真机上：轻声说话在标准档常没反应的人，调到高或很高后能打出字；吵的地方很高档可能把杂音当成说话。
- **JVM**：youmo-voice `quiet::Sensitivity`（`tests/run.rs` `the_sensitivity_sets_the_enhanced_voices_cut`：概率 0.2 时只有很高档切段打字）、`probe::tests`（每档连续 0.16 s 过门槛才算听到）、ffi `voice_door::tests::the_settings_reach_the_run_and_the_platforms_detector`/`the_probe_hears_at_each_sensitivity`、ffi-ohos `silero_is_kept_for_the_next_talk_at_the_same_sensitivity_only`；app `VoiceSettingsFragmentTest.theSensitivityIsStandardAtFirstAndEachLevelSaysWhenItHeard`、`.theTestSaysWhichLevelsHeardPicksOneAndLetsTheMicrophoneGoWithThePage`（假的概率源：高和很高写听到了、点一档就用它、页面停下时放开麦克风）、`.aMicrophoneThatStopsBySelfIsSaid`、`VoiceSettingsUatTest.theVoiceSettingsReachTheDetectorAndTheRun`、ime-core `VoiceSpareTest.oneThatDoesNotFitIsLetGoAtTheTakeOrBefore`、`.inChineseTheRowsAndGroupsInOrder`。模拟器上片段麦克风放 `nihao`、`zouba-q44` 给试一试框。

### VO-86 [P1] 标点换成空格
- **前提**：B0-语音（两种语音包都一样）。
- **操作**：**设置 → 语音输入** 打开 **标点换成空格**，看 **句末句号** 一行；在「普通文本」框按住空格说「今天天气很好」；删光，点工具栏的麦克风连着说「你好」「我们走吧」「现在是十点十分」「今天天气很好」，每句中间停一下，说完点盖层。最后关掉开关。
- **预期**：开关默认关；打开后 **句末句号** 灰掉，写「开着「标点换成空格」时句末什么都不加」，关掉后恢复。按住说的是「今天天气很好」（没有句号）；点麦克风说的句子之间（整理模型加了标点的地方）是一个空格、没有逗号句号，末尾没有空格也没有标点；数字中间不会被空格拆开。
- **JVM**：youmo-voice `spaces::tests`（哪些换、连着的合成一个、引号括号、3.5/10:30/1,000/网址不动、标点挨着右引号直接去掉）、`tests/spaces.rs`（边说边上屏的一段把空格留给下一段、卡片和点一下结束不补「。」、语音写法写进去的标点不动）、`tests/run.rs` `marks_as_spaces_types_spaces_and_no_end_mark_whatever_the_end_setting`、`marks_as_spaces_on_the_enhanced_voice_too`、`tests/spaces.rs` `a_thousands_mark_cut_between_pieces_stays`、`the_raw_texts_rest_is_spaced_after_what_was_typed`；app `VoiceSettingsFragmentTest.punctuationAsSpacesGreysTheEndMarkAndSaysWhy`、`VoiceSettingsUatTest.theVoiceSettingsReachTheDetectorAndTheRun`。模拟器上跑。

### VO-87 [P1] 基础语音包：生僻字屏蔽读到识别器的字
- **前提**：B0-语音，基础语音包（v4 的 `tokens.txt` 里汉字都带 ▁）。
- **操作**：按住空格说「你好」，看 logcat 的 `voice hotwords read:` 一行；打开 **生僻字屏蔽** 再说一次。
- **预期**：`voice hotwords read: N characters` 的 N 是几千（0.7.1、0.7.2 是 0：生僻字屏蔽对基础语音不起作用）；打开生僻字屏蔽后 `M held` 的 M 大于 0。
- **JVM**：youmo-voice `post::recognizer_chars`（`tests/parity.rs` `the_characters_the_streaming_voice_writes`）、engine-binding `RustVoiceRunTest.theRecognizersCharactersTakeTheWordStartMarksToo`。模拟器上跑第一步。

### VO-90 [P0] 没给麦克风权限、请求页打不开时说出来
- **前提**：B0（导入了语音包），刚重置，没给过麦克风权限。
- **操作**：让系统拦下输入法打开的页面（模拟器：把测试页固定在屏幕上，`am task lock <taskId>`，系统不打开新页面、也不报错；真机：MIUI、ColorOS、OriginOS 上不允许「后台弹出界面」），长按空格后松开，等两秒。再点工具栏的麦克风。解除固定后再长按空格，在请求页点"允许"，回来再按住说话。
- **预期**：没有页面打开时，约 1.5 秒后键盘上方提示「语音输入要先允许使用麦克风：手机设置 → 应用 → 幽默输入法 → 权限」，留 4 秒左右，接着打字也不消失；再点麦克风也这样提示；连着按两次只出一条。解除后请求页照常打开，键盘上方什么都不说；允许后能说话。手机重启后没解锁过、或在锁屏上面的输入框里（应用盖在锁屏上的页面）时提示「手机解锁后才能用语音输入」，不打开请求页。日志里每次没开始的都有一行 `voice refused: …` 写着原因。
- **JVM**：`VoicePermissionUatTest`（请求页没打开、打开了、等着时又按一次、没解锁、锁屏上、给了权限；密码框里不提示、只记日志）；设备上照跑：系统真的拦下页面。

## 鸿蒙

鸿蒙版的语音（0.7.3 起）。没有自动跑的驱动（`HarmonyDriver` 不会 `say`），在模拟器上手工照做：`TEXT_PACK=<文字包> UAT=1 VOICE_PACK=<语音包> VOICE_CLIP=<16 kHz 单声道 WAV> harmony/tools/build-hap.sh` 打的调试 HAP，录音代替麦克风，装的时候先装 HAP、再装文字包的 HSP（见 README「鸿蒙上跑」；不带文字包的包没有数据组就打不了字）；模拟器的安装没有数据组时，首页没有导入按钮（写着「读不到和键盘共用的数据目录，导入不了语音包」），那几条在真机上跑。用 `YOUMO_OHOS_SIGNING` 指向一份把 profile 换成 `~/.ohos/config/youmo-agc-debug.p7b`（AGC 调试 profile，带数据组）的签名文件，打出的 signed HAP 模拟器也装得上、有数据组（2026-12-13 在 Pura 90，HarmonyOS 6.1.1 上试过），首页导入、设置、备份就都能在模拟器上跑；有数据组时录音也可以不打进 HAP，用 `hdc file send -b <包名> <wav> data/storage/el2/base/files/clip.wav` 加 `aa start … --ps uat voice-clip` 换（先 `aa force-stop`）。导入的语音包要正式签名的（测试 key 的被拒）。用到的规则另有 youmo-engine-ohos 的 `voice` 测试和 hypium `Voice.test.ets`（`harmony/tools/replay.sh`）。

### VO-79 [P0] 鸿蒙：首页导入、替换、删除语音包
- **前提**：鸿蒙，B0（有文字包），没有语音包；真机（要数据组）。
- **操作**：首页「语音包」一栏点 **导入语音包** 选基础语音包；导入时点 **取消导入**；再导入一次到完；再选增强语音包；最后点 **删除 → 删除**。
- **预期**：取消后写「已取消，原来的语音包没动」，那一栏照旧「还没有语音包：语音输入要用它，可以不导入」；导完写「已导入基础语音包 v…」，那一栏写包名、版本和大小，下面出 **允许使用麦克风**；选增强包时先问「导入增强语音包（v…，…）会替换现在的基础语音包（v…，…），要替换吗？」，点替换后写「已导入增强语音包 v…」；删除后那一栏回到「还没有语音包…」，键盘上点 🎤 提示导入。
- **自动**：youmo-engine-ohos `voice::tests::a_cancelled_import_leaves_the_pack_as_it_was`、`the_pack_row_and_the_microphone_say_what_there_is`；hypium `Voice.test.ets` 的 `a_recording_through_the_pack_is_typed`（真的基础包：取消、导入、再导入是 already、删除）；`entry/src/test/Voice.test.ets`（一次只导一个，导入时不能删）。
- **2026-12-13 鸿蒙模拟器（Pura 90，环境见本节开头）**：通过。基础包 v4、增强包 v1 用的是正式签名的包（测试 key 签的包被拒，写「导入失败：签名不对：不是幽默输入法发布的包」）。没有包时导入、马上点 **取消导入**：「已取消，原来的语音包没动」，那一栏照旧；导入基础包 →「已导入基础语音包 v4」，出 **允许使用麦克风**；选增强包先问「导入增强语音包（v1，589 MB）会替换现在的基础语音包（v4，185 MB），要替换吗？」，替换后导入中途取消 →「已取消，原来的语音包没动」，基础包还在；再导一次 →「已导入增强语音包 v1」；**删除 → 删除** →「已删除语音包」，那一栏回到「还没有语音包…」，键盘点 🎤 提示导入。没测：替换时空间不够的提示。

### VO-80 [P0] 鸿蒙：在 App 里允许麦克风，键盘里没允许时去 App
- **前提**：鸿蒙，有语音包（模拟器用 `VOICE_PACK` 的调试 HAP），没允许过麦克风。
- **操作**：在框里点工具栏 🎤；点提示条的 **去允许**；在首页点 **允许使用麦克风**，系统框点允许；回到框里再点 🎤。另做一遍：系统框点拒绝，再点 **允许使用麦克风**。
- **预期**：第一次提示「先在幽默输入法 App 里允许麦克风」，**去允许** 打开 App 首页；允许后首页那一行不见了；再点 🎤 显示「准备中…」/「正在听…」，不再提示。拒绝过以后再点 **允许使用麦克风** 弹出系统设置的权限框（系统框不再弹），在那里允许后那一行不见了；**设置 → 语音输入** 的同一行和 **试一试** 的开始也一样。
- **模拟器**：照做（V6 在 Pura 90 模拟器上跑过）。
- **2026-12-13 鸿蒙模拟器（Pura 90，环境见本节开头）**：通过。HAP 里没打录音、也关了组里的录音（`--ps uat voice-clip-off`）时，点 🎤 提示「先在幽默输入法 App 里允许麦克风」和 **去允许**；首页 **允许使用麦克风** 弹系统框，Allow 后那一行不见了；再点 🎤 是「准备中…」（模拟器的麦克风读得到、但没有声音，一直停在「准备中…」）。基础访问模式的提示没法在模拟器上看：`ime -e io.github.sraw.youmo -b` 后键盘面板建不出来（hilog `panel create: {"code":1,…}`），框里没有键盘，点不到 🎤；要真机看基础模式下面板是否能出来。另：有录音（HAP 的 `VOICE_CLIP` 或组里的）时，基础模式和麦克风权限两个检查都跳过，所以测这两样的 HAP 不能打 `VOICE_CLIP`。

### VO-81 [P0] 鸿蒙：按住空格说话，松开上屏，上滑取消
- **前提**：鸿蒙，有语音包、允许了麦克风；**设置 → 语音输入 → 怎么开始说话** 是「长按空格说话」（默认）。
- **操作**：长按空格，出「松开 上屏 · 上滑 取消」后放录音（或说「今天天气很好」），松开；再长按空格，说着上滑过键盘高度的四分之一，看提示，松开。
- **预期**：第一次松开的那一刻盖层就写「识别中…」、声音条停住不动，字出来前不跳回「正在听…」或「松开 上屏 · 上滑 取消」，然后框里是说的话；第二次上滑后状态变红写「松开手指，取消输入」，松开什么都不上屏。改成「长按空格不说话」后，长按空格不开麦，松开照常是一个空格。
- **自动**：`entry/src/test/Voice.test.ets` 的 `a_held_talk_says_it_is_recognizing_from_the_lift`、`a_line_of_the_listening_dequeued_after_the_lift_does_not_cover_recognizing`（松手后的状态和声音条）；hypium `a_held_talk_types_soon_after_the_lift`（真的增强包）；youmo-engine-ohos `voice::tests::a_held_space_types_on_the_lift_and_drops_it_slid_up`、`the_held_finger_decides_as_android_hold_session`、`a_press_after_the_lift_cuts_the_tail_and_the_field_left_types_what_shows`、`how_to_start_follows_the_long_press_and_the_bar`。

### VO-82 [P1] 鸿蒙：说话时光标被点走、框被清空、换了框
- **前提**：鸿蒙，有语音包、允许了麦克风；UAT 包 `aa start … --ps uat fields` 打开的页（聊天框 `uat-chat` 的变化和选区记在 hilog，「UAT 清空」按钮像 App 发出去那样清空它，另一个框用多行框 `uat-lines`）。
- **操作**：点 🎤 说一句，预览还在时点到框里别处；再说一句，说着时让 App 清空框（比如发出去）；再说一句，说着时点另一个框。打 nihao 不上屏，直接按住空格说「今天天气不错」。选中几个字，按住空格说话、上滑取消；还选中着再说一句，松开上屏。
- **预期**：点走后预览那段从框里拿掉，接着说的另起，不接在别处；清空后不再把说的补回框里；换框后说的那段停下，已经显示的字照常留下，不跑到新框里。没上屏的拼音先上屏，说的接在后面（「你好今天天气不错」）。选中着字说话时说的只显示在那一层上，取消后选中的字还在，上屏的那次换掉它。
- **自动**：`harness/Typing.test.ets` 的 `whatIsTypedGoesInBeforeATalk`、`aTalkShowsNothingOverWhatIsSelected`、`aTalkShowsInTheFieldAgainOnceNothingIsSelected`；youmo-engine-ohos `voice::tests::a_press_after_the_lift_cuts_the_tail_and_the_field_left_types_what_shows`（换框上屏显示的）；youmo-voice 的 `VoiceRun` 测试管 Taken 的几种。
- **2026-12-13 鸿蒙模拟器（Pura 90，环境见本节开头）**：模拟器能跑（录音代替麦克风，测试页加了临时的发送框和「清空」按钮，记 onChange/onTextSelectionChange）。结果：① 点走：**不通过**。点到「ABC」前面，框报 sel 0-0，预览随即被拿掉，但 10 ms 后光标回到 3（预览原来的位置），接着说的从头（被拿掉的那段又出来）接在原处，最后框里是「ABC今天上午…」整段，没有另起。② 清空：通过，已上屏的「今天上午我们去公园散步，」没有补回；当时还在预览的那句和后面说的照常打进清空后的框。③ 换框：新框里什么都没有，已上屏的留着；但旧框里当时显示的预览只留下一部分（显示到「…味道很好。」，留下的到「…在跑步。」），后半段丢了。
- **2026-12-13 鸿蒙模拟器（Pura 90，feat/073-hm-fix 的 UAT 调试 HAP，首页的「聊天：回车发送」框 `uat-chat`、「一行：回车发送」框 `uat-send-line` 和「UAT 清空」按钮只在 UAT 调试 HAP 里有；截图 dev/uat-out/20261213-hm-fix/，不入库）**：修好后再跑（基础包 v4 打进 HAP，`long.wav`），都通过。① 框里先有「你」，预览接在后面，点到「你」前面：框报 0-0、预览拿掉后 ArkUI 报 1-1（把光标放回预览开头，有时在键盘放回光标之前、有时在之后），键盘把光标放回 0（在之后的再放一次），接着说的从 0 另起，最后是「今天上午…回家你」（连跑 4 次都对）。② 说着时点「UAT 清空」（App 用 TextAreaController.deleteText 清空：预览显示着时只改 text 状态 ArkUI 不收），已上屏的没补回，之后说的照常打进空框。③ 上屏过一段（「今天上午…跑步，」）后点多行框：旧框留下上屏的加当时显示的预览（到「…味道很好。」），新框是空的。原来 ③ 丢后半段是因为上屏后读到的光标是旧的，键盘把新预览的位置记错，自己的光标回声被当成点走、预览被拿掉。**自动**：youmo-engine-ohos `voice::tests::a_tap_away_is_put_back_where_it_was_after_arkui_moves_the_cursor_to_the_preview`、`the_put_s_echo_first_then_arkui_s_move_is_answered_once`、`the_user_s_own_move_back_after_the_echo_window_is_left_alone`、`arkui_s_move_back_after_the_next_preview_leaves_the_preview`、`the_preview_after_typed_text_starts_past_it_while_the_cursor_read_is_late`、`a_send_or_a_tap_while_no_preview_shows_leaves_the_next_preview_to_the_read`、`a_restart_in_the_same_field_forgets_the_preview_arkui_dropped`、`a_tap_after_a_preview_of_a_surrogate_pair_counts_utf16_units`、`another_fields_selection_says_nothing_of_the_preview_left_in_the_first`。审查修复（等 ArkUI 回弹限 300 ms、只答一次，上屏后的位置只在读数没变时用一次）后再跑 ①②③ 都通过（① 连跑 3 次，两种回弹先后都有）。

### VO-83 [P1] 鸿蒙：设置 → 语音输入、语音写法
- **前提**：鸿蒙；先在没有语音包时，再在有语音包时。
- **操作**：打开 **设置 → 语音输入**；有语音包后再打开，把 **句末句号** 改成「去掉」，打开 **语音写法**，打开 **单位写成符号**，加一条「微信 → WeChat」，导出，删掉，再导入导出的文件；点 🎤 说「我在用微信，走了3公里。」
- **预期**：没有语音包时页面最上面有卡片和 **去首页导入**，下面几行灰掉；有语音包后卡片不见，各行能改。说出来是「我在用WeChat，走了3km」（没有句号）。导入时说导入了几条；文件里读不懂的行在页面上说出来。
- **自动**：youmo-engine-ohos `voice::tests::the_writing_page_edits_imports_and_writes_back_what_it_did_not_read`、`the_writing_reads_its_file_and_says_once_what_it_could_not`；`entry/src/test/Settings.test.ets` 的 `voice_settings_read_as_androids_and_the_writing_has_a_file_of_its_own`；hypium `the_writing_page_reads_edits_and_writes_its_file`。
- **2026-12-13 鸿蒙模拟器（Pura 90，环境见本节开头）**：通过。没有语音包时最上面有卡片和 **去首页导入**，下面几行灰掉（「怎么开始说话」不灰）；有包后卡片不见。句末句号选「不加」（下拉里没有「去掉」这个词），单位写成符号打开，加「微信 → WeChat」，导出到 Download（`# youmo-voice-writing 1` 加一行），删掉，再导入：「新增 1 条，更新 0 条，跳过 0 行」；另一个文件有一行没有制表符：「跳过 1 行 / 第 3 行「这一行没有制表符」：填上写法」。播「我在用微信，走了三公里。」（macOS 婷婷合成，增强包）打出「我在用WeChat走了3km」：替换、单位、没有句号都对；中间的逗号是识别没出，不是写法的事。

### VO-84 [P1] 鸿蒙：语音写法跟着备份走
- **前提**：鸿蒙，语音写法里有「微信 → WeChat」。
- **操作**：**备份全部**；删掉这条写法；**从备份恢复** 选刚才的文件；再在安卓上恢复同一个文件。
- **预期**：确认框里列着「语音写法」；恢复后那条回来；安卓上恢复后安卓的语音写法里也有这条。
- **自动**：youmo-engine-ohos `tests/backup.rs` 的 `the_voice_writing_goes_into_a_harmony_backup_and_comes_back`；youmo-backup 的平台表（鸿蒙不再跳过语音写法）。
- **2026-12-13 鸿蒙模拟器（Pura 90，环境见本节开头）**：鸿蒙这半通过。**备份全部** 的文件里有 `data/voice/writing.txt`；删掉那条后 **从备份恢复**，确认框写「会换成备份里的：设置、语音写法…」，恢复后语音写法里「微信 → WeChat」回来。安卓上恢复同一个文件这次没跑（要另起安卓模拟器，不要真机）。

### VO-88 [P1] 鸿蒙：灵敏度、试一试、标点换成空格
- **前提**：鸿蒙，有语音包、允许了麦克风；**语音写法** 里没有自己加的写法、**单位写成符号** 关着（默认；VO-83 改过的要先改回）。
- **操作**：**设置 → 语音输入** 看 **灵敏度**、**试一试灵敏度**、**标点换成空格**；点试一试的 **开始**，正常说一句、再很小声说一句，点「很高」，点 **停止**；打开 **标点换成空格**；点 🎤 说「我在用微信，走了3公里。」试一试开着时让别的应用占用麦克风（来电，或模拟器上另开一个录音的应用）。
- **预期**：灵敏度默认「标准」；开始后这一行下面一条音量、三档各一行，说话后听到的档写「听到了」，点一档就选它（加粗），停止或离开这一页就不听了；没允许麦克风时提示先允许。打开标点换成空格后 **句末句号** 灰掉、写「开着「标点换成空格」时句末什么都不加」；说出来是「我在用微信 走了3公里」。麦克风被占用时试一试停下，按钮回到「开始」，提示「麦克风停了：点开始再试一次」。
- **自动**：youmo-engine-ohos `voice::tests::silero_is_kept_for_the_next_talk_at_the_same_sensitivity_only`；`entry/src/test/Settings.test.ets` 的 `voice_settings_read_as_androids_and_the_writing_has_a_file_of_its_own`（两个键的默认值和读写）；规则同 VO-85、VO-86 的 youmo-voice 测试。

### VO-89 [P1] 鸿蒙：加载中停下再点、增强语音连着说两次
- **前提**：鸿蒙，增强语音包，允许了麦克风；键盘刚起来（模型还没加载过，或上次说话已过 1 分钟以上）。
- **操作**：按住空格，「加载中…」时上滑松手取消，马上点 🎤，说「今天天气很好」，还在「加载中…」就点盖层；出字后不到一分钟再点 🎤 说「我们走吧」，显示出来后点盖层。过一分钟以上（模型放掉了）再来一遍：「加载中…」时说完，一变成「正在听…」就马上点盖层。
- **预期**：点盖层后写「识别中…」，盖层留到模型读进来、这句识别完才收起，不提示「没有听清」；模型不从头再加载一遍（hilog 里这一段 `voice load:` 只有一行）；两句都完整上屏，第二句开头不丢；刚变成「正在听…」就点的那句也完整上屏。点了以后 15 秒模型还没读进来（不是在等测速收尾，那种见 VO-93），提示「语音模型载入失败」，不是「没有听清」。
- **自动**：youmo-engine-ohos `voice::tests::a_talk_begun_while_an_ended_one_loads_takes_its_models_and_loads_none`、`a_tap_before_the_models_are_in_types_what_was_recorded`、`a_tap_just_after_the_models_are_in_types_what_was_recorded_before`、`a_tap_before_the_models_fail_to_load_says_they_did`、`the_tap_ends_a_talk_as_android_does`、youmo-voice `voice/tests/run.rs` 的 `the_models_never_coming_in_give_up_after_15_s`、`the_enhanced_voice_decodes_on_its_thread_and_types_its_text`（同一个 Fun 线程上连说两次）、`an_abort_a_talk_left_on_the_kept_fun_thread_skips_none_of_the_next_talk_s_calls`。

### VO-91 [P1] 鸿蒙：上次识别写最近一次说话的时间和用时
- **前提**：鸿蒙，有语音包、允许了麦克风、有数据组。
- **操作**：按住空格说一句，松开，出字后到 **设置 → 关于 → 诊断** 看 **上次识别**；再各做一次、每次都回来看：点 🎤 说一句再点盖层；点 🎤 说一句后点工具栏别的按钮；点 🎤 说一句长的，出了半句就按返回收起键盘，再点一下输入框；按住空格说着上滑取消；点 🎤 后不说话，等它自己停。
- **预期**：每次都换成刚才那一次，开头是说完的日期和时间，依次写「松手到出字」「点停到出字」「停下到出字」「停下到出字」「取消到出字 没出字」「停下到出字 没出字」；前四次出了字，不写「没出字」。收起键盘那次，框里是完整的一句，或者是收起时显示的半句：是半句的，再点输入框时提示「刚才没上屏的：」和后半句，点 **放到这里** 就接上，前半句不重复。上屏的半句和后半句数字写法不同（「两点半」和「2:30」、「三比二」和「3:2」、「三点钟」和「3:00」）时，后半句从这个数字后面接起；上屏的只有整点、后半句有几分（「三点」和「3:15」）时，整个「3:15」再写一遍，不丢掉几分。只有数字、核、分组、电源模式和温度，没有说的内容。说完那一刻盖层马上收起，不因为写这几行多停。
- **自动**：`entry/src/test/Voice.test.ets` 的 `the_last_talk_is_a_line_to_screenshot`、`the_phones_state_is_a_line_with_the_last_talk`；`harness/Typing.test.ets` 的 `aTalksRestIsOfferedOnceItsFieldIsSeenWithoutIt`；youmo-engine-ohos `voice::tests::a_talks_numbers_are_there_once_it_ended_by_a_lift`；youmo-voice `taken::tests::the_rest_of_a_text_is_what_its_preview_lacks`。

### VO-92 [P1] 鸿蒙：测速跑完一遍
- **前提**：鸿蒙，幽默输入法是当前键盘，有数据组；基础语音包、增强语音包各做一遍。
- **操作**：刚在键盘上说完一句就到 **设置 → 关于 → 诊断**，点 **测速** 的 **开始**；测着时再点一次 **开始**。另做一遍：把别的输入法设成当前键盘再测。
- **预期**：先写「正在 App 里测…」，再自己调出键盘写「正在键盘里测…」，表里 App 和键盘各 6 列（1、2、3、4、2优、3优）填满，写「测完了…」；测着时 **开始** 点不动。增强包哪一列一次识别超过 15 秒，那一格写「太慢」，接着测下一列。别的输入法当键盘时 15 秒后写「键盘没有回应：先把幽默输入法设成当前键盘，再测一次」。
- **自动**：`entry/src/test/Voice.test.ets` 的 `the_speeds_are_rows_of_the_app_and_the_keyboard`、`a_decode_cut_short_is_told_as_too_slow`、`the_page_stops_waiting_saying_why`；youmo-engine-ohos `voice_room::tests::a_recognition_is_cut_short_at_its_time_or_by_a_stop`、`voice::tests::a_measurement_waits_for_the_kept_models_to_be_let_go`。

### VO-98 [P1] 鸿蒙：语音能说了振一下，滑进取消区也振
- **前提**：鸿蒙真机，语音包已导入，**按键时振动** 启用。
- **操作**：1. 按住空格，等「正在听…」，说一句，松手。2. 按住空格马上滑到取消区，等两秒再滑回来，再滑进去松手。3. 点工具栏的麦克风说一句。4. **按键时振动** 改成 **禁用** 再各做一遍。
- **预期**：1. 变成「正在听…」时振一下（重一档），一次说话只有这一次。2. 滑进、滑出取消区各轻振一下；在取消区里时不提示能说了，滑回来那一下是重的。3. 盖层写「正在听…」时振一下。4. 都不振。
- **自动**：`entry/src/test/Voice.test.ets` 的 `speak_now_is_felt_once_a_talk_and_not_in_the_cancel_zone`；振动手感要在真机上试。

### VO-121 [P1] 鸿蒙：框没收下一句、收下了后一句，只提示没上屏的那一句
- **前提**：鸿蒙，语音能用。框在说话中途不收字，手工做不出来，由自动测试断言；真机上碰到时照预期看。
- **操作**：点麦克风说「今天」「很好」两句，框没收下第一句，收下了第二句；说完，或收起键盘再点一个框。在数字框、日期框里同样来一次。
- **预期**：键盘上方提示「刚才没上屏的：今天」，不带已经上屏的「很好」；点 **放到这里** 只补「今天」。提示出来以前框其实收下了的，不提示。数字框、日期框里没收下的只说没有上屏，不写出文字，也不给别的框。
- **自动**：`entry/src/test/Voice.test.ets` 的 `aRefusedTextsRestIsOfferedAfterItsPreviewAndCountsAsTyped`、`eachRefusedPieceIsToldWithWhatIsKnownOfItAlone`、`whatAPrivateFieldRefusedIsSaidButNotOffered`；`harness/Typing.test.ets` 的 `aTextAFieldMayStillTakeIsOfferedOnlyAtAStart`、`aPieceOfATalkGoneInLateIsTakenOffItsOfferAlone`。

### VO-170 [P1] 鸿蒙：语音没写进去时又打了字，没写进去的还会提示
- **前提**：鸿蒙，语音能用。应用卡住、不收字手工做不出来，由自动测试断言；真机上碰到时照预期看。
- **操作**：点麦克风说「你好」，应用正卡着没回答；接着打「很远」，应用恢复。
- **预期**：框里没有「你好」时，键盘上方提示「刚才没上屏的：你好」，点 **放到这里** 就补上；框里其实已经有「你好很远」时不提示。应用没恢复前不提示。「你好」晚了才写进去，之后按了回车、发了出去、删了字、挪了光标、又说了一句，都不提示；打了字或挪了光标、应用一直没恢复就离开了，或在很长的文字里挪了光标，说不准进没进去：提示「可能没上屏：你好」，没有 **放到这里**；说了两句只进去一句的，只提示没进去的那句；已经在提示时「你好」出现在框里，提示收起，点 **放到这里** 也不会打两遍。
- **自动**：harness `TypingHarness/whatWasTypedAfterATextThrownAtNeitherHidesNorLosesIt`、`TypingHarness/aTextAFieldMayStillTakeIsOfferedOnlyAtAStart`、`TypingHarness/aTextTakenLateIsNotOfferedAgainWhateverIsDoneAfterIt`、`TypingHarness/wordsThatMayBeInAreSaidWithNothingToPutThemInBy`、`TypingHarness/anOfferIsTakenBackOnceItsTextIsInAndTappedPutsNoneTwice`、`TypingHarness/aFieldThatCannotBeReadIsAskedLessAndLess`；youmo-engine-ohos `unwritten::tests::what_was_typed_after_it_does_not_hide_whether_the_field_has_it`、`what_may_be_in_is_not_offered_whatever_was_done_after_it`、`words_that_may_be_in_a_field_never_read_are_said_and_offered_where_a_read_lacked_them`、`of_two_thrown_at_each_is_looked_for_alone`。

### VO-97 [P1] 鸿蒙：键盘里说话和 App 里一样快
- **前提**：鸿蒙真机（模拟器设不了 QoS），基础语音包、增强语音包各做一遍。
- **操作**：在备忘录里按住空格连着说十秒左右，松开；到 **设置 → 关于 → 诊断** 看 **上次识别**；键盘收起等一分钟再说一次。
- **预期**：基础包松手后一秒左右出字（以前要好几秒到十几秒），第一次说话读模型也在一秒左右；增强包以「上次识别」的数字为准，和在 App 里差不多。**上次识别**写「线程 1」和「qos 5」；模拟器上写「qos 没设上」，说话照常。不说话时语音不占大核、手机不发热。
- **自动**：youmo-engine-ohos `voice::tests::a_voice_thread_asks_for_the_qos_while_busy_and_lets_it_go_after`、`voice::tests::the_kept_fun_thread_and_its_pool_are_raised_for_a_call_alone`；`entry/src/test/Voice.test.ets` 的 `the_last_talk_is_a_line_to_screenshot`。

### VO-93 [P0] 鸿蒙：测速时要说话，先听你说
- **前提**：同 VO-92。
- **操作**：测到「正在键盘里测…」时，在那个框里点 🎤（再做一遍按住空格），马上说「今天天气很好」，停下（再做一遍：「加载中…」时说完就点盖层）。再点 **开始**，测到键盘时不停地说话；另外，说着话时开始测（从通知或分屏回到这一页点 **开始**，键盘还在听）。
- **预期**：盖层马上出来、麦克风马上开，最多等正在测的那一种收尾（写着「加载中…」），说的话一个字不少地上屏（「加载中…」时点停的写「识别中…」等着；停下后收尾超过 2 分钟才放弃，写「语音模型载入失败」），不提示「测完再说话」「没有听清」；页面写「你在键盘上说话了，测速停了：说完可以再测一次」，已经测出的列还在，那个框和键盘也还在。说着话时开始的，页面写「键盘正在听你说话，说完就接着测…」，说完自己接着测。
- **自动**：`entry/src/test/Voice.test.ets` 的 `the_users_talk_comes_before_the_measuring`、`the_page_says_what_the_keyboard_is_at_while_it_waits`；youmo-engine-ohos `voice::tests::a_talk_begun_while_measuring_stops_it_and_types_all_that_was_said`、`a_tap_before_the_models_are_in_types_what_was_recorded`、`a_talk_on_the_load_of_one_cancelled_while_measuring_types_what_was_recorded`、`voice_room::tests::a_talk_stops_those_asked_and_comes_in_once_the_running_one_is_out`、`a_talk_comes_in_once_the_measured_models_are_gone_and_another_measurement_only_after_it`；youmo-voice `a_wait_for_the_models_room_is_not_the_recognizers_time`、`a_room_that_never_comes_is_given_up_two_minutes_after_the_stop`；hypium `a_recording_through_the_pack_is_typed`（真的模型：开说就停测速，录音照样全打出来）。

### VO-94 [P1] 鸿蒙：测速中途离开
- **前提**：同 VO-92。
- **操作**：在 App 里测时按返回，马上再进这一页点 **开始**；测键盘时回桌面，过十几秒看 hilog，再回到这一页，再点 **开始**；测键盘时收起键盘；测键盘时从最近任务里划掉 App，到别的应用里点 🎤 说话。
- **预期**：离开后最多把正在测的那一种收尾就停（hilog 不再有新的 `voice speed:`），回来时写「离开了这一页，测速停了：要测就再点一次开始」，不写超时；再点 **开始** 从头测一遍，数字只有这一次的，同一个进程里不会有两份一起跑（每种只有一行 `voice speed:`）。键盘还在收尾时写「键盘在收尾上一次测速，马上就好…」，接着自己开始。收起键盘的写「键盘收起了，测速停了：要测就再点一次开始」，已经测出的列还在。划掉 App 后键盘照常能说话。
- **自动**：`entry/src/test/Voice.test.ets` 的 `the_keyboard_stops_once_the_page_is_left_or_the_app_is_silent`、`the_keyboard_hidden_ends_the_measuring`、`a_next_asking_ends_the_one_on_and_waits_for_it`、`the_keyboard_measures_one_asking_while_the_app_asks_on`；youmo-engine-ohos `voice_room::tests::one_measurement_at_a_time`。

### VO-120 [P0] 鸿蒙：没有语音包时，点麦克风提示去导入
- **前提**：鸿蒙，B0，没导入语音包。
- **操作**：点工具栏的麦克风；再打 nihao 空格。
- **预期**：键盘上方提示要先导入语音包；字照常打得出。

### VO-160 [P1] [共用] 语音模型还在加载时连说两句，两句都出来
- **前提**：B0，基础语音；刚装好语音包，或者先在最近任务里划掉 App（模型要重新加载）。
- **操作**：点麦克风马上说「今天天气不错」，停一秒多，再说「我们出去走走」，说完等字出齐，点麦克风结束。
- **预期**：两句都在。以前加载时停顿过的，只剩第一句或第二句开头少字。
- **JVM**：`cargo test`：`voice/tests/run.rs` 的 `two_sentences_said_while_the_models_load_are_both_typed`。

### VO-161 [P1] 识别卡住回不来：麦克风照样关，听到的照样上屏
- **前提**：语音能用。识别卡死手工做不出来，由自动测试断言；真机上碰到时照预期看。
- **操作**：说「今天天气」，松开（或点麦克风结束），识别从这时卡住；悬浮语音键盘上再点一下 **？**。来电话、换输入框各做一遍。
- **预期**：麦克风很快关掉（安卓最多 2.3 秒，鸿蒙 1 秒），来电话、离开输入框时马上关。约 15 秒后「今天天气」上屏、语音结束，提示「最后几个字可能没识别完」；什么都没听到时提示「语音识别出错」；悬浮语音键盘上点过的「？」跟在后面打出来。只是慢、还在往前走的不结束；应用被系统冻结一阵再回来也不会马上结束。安卓上接着再说一次照常能用，卡住的那次后来回来了也不会再打字。
- **JVM**：`VoiceListenerTest.theMicrophoneClosesWithoutTheRunSoonAfterTheLift`、`.theMicrophoneClosesAtOnceWhereNoTailIsHeard`、`.aRunThatHangsAfterTheStopIsGivenUpWithWhatWasHeardTypedOnce`、`.aRunHungWithNothingHeardSaysRecognizingFailed`、`.aRunThatGetsOnIsNotGivenUpHoweverLong`、`.aTalkAfterOneThatHungRunsWhileItHangsAndIsNotTouchedByItComingBack`、`.anEnhancedTalkIsNotTouchedByTheHungOneComingBackDuringItsCall`、`.aTalkCancelledOrLeftWhileItHangsDoesNotKeepTheThreadFromTheNext`；鸿蒙 harness `VoiceHarness/aHungTalkIsGivenUpWithWhatShowsTypedAndSaidSo`、`VoiceHarness/aTalkHungWithNothingHeardSaysRecognizingFailed`、`VoiceHarness/aTalkFarBehindIsNotGivenUp`、`VoiceHarness/theBoardsKeyWaitingForAHungTalkIsStillDone`、`VoiceHarness/aTalkHungWhileItListensIsStoppedByTheQuietAndGivenUp`；麦克风自己关、放弃只一次在鸿蒙单测 `entry/src/test/Voice.test.ets`；`cargo test`：youmo-engine-ohos `voice::tests::a_talks_beats_go_on_till_its_thread_hangs`。

### VO-162 [P1] [共用] 两段话接起来的地方只有一个标点
- **前提**：B0-语音。
- **操作**：点麦克风说「我们明天早上八点见」，停一秒多，说「你来不来」，再停一下说「嗯，那就这样」，等字出齐再点麦克风结束；说到一半点结束再做一遍。
- **预期**：说着时和上屏后，两段之间都只有一个标点，没有「，。」「。。」「？？」「……？」；「？！」和「……」照写。
- **JVM**：`cargo test`：`voice/tests/seams.rs` 的 `no_two_marks_meet_where_the_recognizers_and_the_taggers_do`、`no_two_marks_meet_with_no_polish`。

### VO-122 [P0] 悬浮语音键盘：按住说、松开上屏
- **前提**：B0-语音；聊天应用的输入框。
- **操作**：点工具栏 **⋯** 里的 **悬浮语音键盘**，按住 **按住说话** 说「今天天气很好」，松开；换成深色主题、带背景图的主题再各说一句。
- **预期**：平常的键盘换成浮在应用上的两行，应用没有被顶起；说的时候字出现在输入框里（带下划线），键上写「松开上屏」「上滑取消」；松开后写「识别中…」，框里是「今天天气很好」，麦克风关掉。按键、圆角、阴影、短横条跟着主题，字看得清，背景图不铺在这块键盘上。
- **JVM**：`VoiceBoardUatTest.heldTalkedAndLiftedItIsTypedAndTheAppIsNotPushedUp`；鸿蒙 harness `VoiceBoardHarness/heldItTalksAndLiftedItsTextIsTyped`；`cargo test`：`board/tests/voice_board.rs`。

### VO-123 [P0] 悬浮语音键盘：密码框和数字框里换成平常的键盘
- **前提**：同 VO-122，悬浮语音键盘开着。
- **操作**：依次点进密码框、数字框、电话框、日期框，每次再点回聊天框；在密码框里再滑一次「悬浮语音键盘」的命令。
- **预期**：这些框里是平常的键盘，点命令只在键盘上方说一句「密码框和数字框里不用悬浮语音键盘」；密码框上的自动填充照常出来；回到聊天框又是悬浮语音键盘。
- **JVM**：`VoiceBoardUatTest.aPasswordsAndANumbersFieldKeepTheOrdinaryKeyboard`；鸿蒙 harness `VoiceBoardHarness/aPasswordAndANumberKeepTheOrdinaryKeyboard`。

### VO-124 [P0] 悬浮语音键盘外面照常能点
- **前提**：同 VO-122，悬浮语音键盘开着。
- **操作**：点聊天内容、发送按钮，滑动列表，点键盘左右两边和下面。
- **预期**：都有反应，和没有键盘时一样；键之间的缝不会点到后面的应用。
- **JVM**：`VoiceBoardUatTest.onlyTheBoardTakesTouches`；鸿蒙 harness `VoiceBoardHarness/itsPlaceIsItsOwnSizeAlone`。

### VO-125 [P0] 没有语音包时打不开悬浮语音键盘
- **前提**：B0，没导入语音包。
- **操作**：点 **⋯** 里的 **悬浮语音键盘**。
- **预期**：键盘不变，上方提示先导入语音包。
- **JVM**：`VoiceBoardUatTest.withoutTheVoicePackItIsNotOpened`；鸿蒙 harness `VoiceBoardHarness/withNothingToTalkWithItIsNotOpened`。

### VO-126 [P1] 悬浮语音键盘：上滑取消、滑回来
- **前提**：同 VO-122。
- **操作**：按住说话，手指上滑，看键上的字，松开；再按住说一句，上滑再滑回来，松开。
- **预期**：上滑后键变红、写「松开手指，取消」，松开什么都不上屏；滑回来的那句照常上屏。
- **JVM**：`VoiceBoardUatTest.slidUpItTypesNothingAndSlidBackItDoes`；鸿蒙 harness `VoiceBoardHarness/slidUpItIsDroppedAndSlidBackItIsNot`。

### VO-127 [P1] 悬浮语音键盘：点一下开始、再点一下结束
- **前提**：同 VO-122。
- **操作**：点一下 **按住说话** 马上说「今天天气很好」，说完再点一下。
- **预期**：手指抬起后接着听，键上写「正在听…」「再点一下结束」，开头的字不丢；再点一下字上屏。
- **JVM**：`VoiceBoardUatTest.tappedItTalksOnTillTappedAgain`；鸿蒙 harness `VoiceBoardHarness/tappedItTalksOnTillTappedAgain`；`cargo test`：`voice/tests/run.rs` 的 `a_press_found_a_tap_goes_on_as_a_talk_that_types_as_it_goes`。

### VO-128 [P1] 悬浮语音键盘：说完马上点标点、删除、回车
- **前提**：同 VO-122，聊天框以外的多行框（句末带「。」）。
- **操作**：说「我们明天早上八点见」，松开后不等上屏就点 **？**；再说一句，松开马上点删除，再来一次改成按住删除不放；再说一句，点回车。
- **预期**：先出说的字，再做那个键：「我们明天早上八点见。」变成「我们明天早上八点见？」；删掉的是最后一个字，按住也只删一个，前面的字不动；回车在整句之后。
- **JVM**：`VoiceBoardUatTest.aMarkPressedAfterATalkTakesTheTalksOwnMarksPlace`、`aKeyPressedBesideATalkIsDoneAfterItsText`、`backspaceHeldBesideATalkIsOnePressOfIt`；鸿蒙 harness `VoiceBoardHarness/aMarkAfterATalkTakesItsOwnMarksPlace`。

### VO-129 [P1] 悬浮语音键盘：撤销刚说的一段
- **前提**：同 VO-122；框里先有「前面」。
- **操作**：说一句，点提示条上的 **撤销**；再说一句，把光标挪到开头，点 **撤销**；在 **语音输入 → 悬浮语音键盘** 关掉 **说完后提示撤销**，再说一句。
- **预期**：提示「打出了 N 个字」，撤销后只剩「前面」；光标挪过的不删，提示「没有可恢复的内容」；关掉后不提示。
- **JVM**：`VoiceBoardUatTest.undoTakesBackWhatWasSaidAndNothingElse`、`undoIsNotOfferedWhereItsSwitchIsOff`；鸿蒙 harness `VoiceBoardHarness/undoTakesBackWhatWasSaidAlone`、`VoiceBoardHarness/undoIsNotOfferedWithItsSwitchOff`。

### VO-130 [P1] 悬浮语音键盘：四个小格能换
- **前提**：同 VO-122。
- **操作**：在 **语音输入 → 悬浮语音键盘** 把第一格写成「收到」、第二格选命令 **全选**，回到框里各点一下；备份、恢复后再看；点 **恢复默认**。
- **预期**：打出「收到」；全选；恢复后还在；恢复默认后是 ，。？ 和剪贴板。
- **JVM**：`VoiceBoardUatTest.aSlotTypesItsTextAsItIsAndRunsItsCommand`；鸿蒙 harness `VoiceBoardHarness/aSlotTypesItsTextAndRunsItsCommand`；`cargo test`：`board/tests/voice_board.rs`。

### VO-131 [P1] 悬浮语音键盘：剪贴板粘贴完就回来
- **前提**：同 VO-122，剪贴板里有内容；**粘贴后回到键盘** 开、关各一次。
- **操作**：点第四格，点一条粘贴；再点第四格，点返回。
- **预期**：换成平常的键盘打开剪贴板；粘贴后、返回后都回到悬浮语音键盘。
- **JVM**：`VoiceBoardUatTest.aPanelOpensInTheOrdinaryKeyboardAndTheBoardComesBackAsItCloses`；鸿蒙 harness `VoiceBoardHarness/aPanelIsTheOrdinaryKeyboardsAndTheBoardComesBack`。

### VO-132 [P1] 悬浮语音键盘：拖动
- **前提**：同 VO-122。
- **操作**：拖中间的短横条到上面；转屏，拖到别处，转回来；一直拖到最下面松手；分屏时再拖到最上、最下；点 **键盘放回默认位置**。
- **预期**：放哪停哪，横竖各记各的，不出屏幕；拖到底不停靠；放回后在底部中间。
- **JVM**：`VoiceBoardUatTest.draggedItStaysWhereItIsLeftAndNeverDocks`；鸿蒙 harness `VoiceBoardHarness/itsPlaceIsKeptApartFromTheFloatingKeyboards`。

### VO-133 [P1] 悬浮语音键盘：几个入口，换回原来的样式
- **前提**：B0-语音；键盘样式依次是普通、悬浮、单手、分体（横屏）。
- **操作**：从工具栏按钮、一个键的滑动、两指手势、宠物动作各打开一次，每次点键盘图标换回。
- **预期**：都能打开；换回后是原来的样式，换了输入框也还是平常的键盘。
- **JVM**：`VoiceBoardUatTest.theToolbarButtonOpensItAndItsKeyboardKeyGoesBackToTheStyleThere`；鸿蒙 harness `VoiceBoardHarness/itsKeyboardKeyGoesBackForGood`、`VoiceBoardHarness/itDoesNotSplitWithTheKeyboardUnderIt`。

### VO-134 [P1] 悬浮语音键盘：收起后再点输入框还是它
- **前提**：同 VO-122。
- **操作**：点 **⌄** 收起，再点输入框；换一个应用的输入框；接上实体键盘打几个字，拔掉，再点输入框。
- **预期**：出来的都是悬浮语音键盘；实体键盘打的字照常进去。
- **JVM**：`VoiceBoardUatTest.putAwayItComesBackInTheNextField`、`hiddenItForgetsWhatWasSaid`；鸿蒙 harness `VoiceBoardHarness/putAwayItComesBackInTheNextField`。

### VO-135 [P1] 悬浮语音键盘：说着时离开
- **前提**：同 VO-122。
- **操作**：说着时分别：点另一个输入框、收起键盘、转屏、来电话；再各来一次，手指停在取消的位置。
- **预期**：听到的上屏到原来的框，麦克风关掉（系统的麦克风图标没了）；停在取消位置的什么都不上屏。说完马上点了标点、删除就换框的，这个键不做：不会在新框里打字、删字。
- **JVM**：`VoiceBoardUatTest.leftWhileTalkingWhatWasHeardIsTypedAndTheMicrophoneClosed`、`hiddenWhileTalkingWhatWasHeardIsTyped`、`leftWhereALiftWouldCancelNothingIsTyped`、`aCallEndsItAndWhatWasSaidIsTyped`、`turnedWhileTalkingWhatWasHeardIsTypedOnceAndTheMicrophoneClosed`、`aKeyThatWaitedForATalkIsNotDoneInAnotherField`；鸿蒙 harness `VoiceBoardHarness/leftWhereALiftCancelsItIsDroppedElseNot`、`VoiceHarness/aTalkEndedByTheKeyboardHiddenOrTheMicrophoneLostIsTyped`。

### VO-136 [P1] 悬浮语音键盘：第一次要麦克风权限
- **前提**：B0（导入了语音包），没给过麦克风权限。
- **操作**：打开悬浮语音键盘，允许麦克风，再按住说话。
- **预期**：请求页关掉后回到输入框，能说。
- **JVM**：`VoiceBoardUatTest.withoutTheMicrophonesPermissionItAsksAndOpensNone`。

### VO-137 [P2] 悬浮语音键盘：回车跟着输入框，终端里也能说
- **前提**：同 VO-122；搜索框，终端应用。
- **操作**：在搜索框里说一个词，点回车；在终端里说一句，点回车。
- **预期**：搜索框里回车画着放大镜，点了就搜索；终端里照样上屏，回车执行。
- **JVM**：`VoiceBoardUatTest.theEnterKeyIsTheFields`、`VoiceBoardUatTest.aTerminalIsTalkedInto`；鸿蒙 harness `VoiceBoardHarness/returnGoesInAfterTheTalkInASearchBoxAndATerminal`。

### VO-138 [P2] 悬浮语音键盘：选中着字说
- **前提**：框里「明天开会」，选中「明天」。
- **操作**：说「后天」，松开；点 **撤销**。
- **预期**：说着时听到的显示在键上，选中的字不动；上屏后是「后天开会」；撤销后是「明天开会」。
- **JVM**：`VoiceBoardUatTest.overASelectionItsWordsShowOnTheKeyAndUndoPutsTheSelectedTextBack`；鸿蒙 harness `VoiceBoardHarness/overASelectionUndoPutsTheSelectedTextBack`、`VoiceBoardHarness/aSelectionGoneBeforeItsWordsLandIsNotPutBack`。

### VO-139 [P2] 悬浮语音键盘：读屏
- **前提**：读屏开着。
- **操作**：双击「说话」键，说一句，再双击；在短横条的操作菜单里选往上挪、放回默认位置。
- **预期**：念「说话，双击开始」，说着时念「正在听，双击结束」，双击结束后上屏；键盘挪动、放回。
- **JVM**：`VoiceBoardUatTest.aScreenReaderStartsAndEndsItWithADoubleTapAndMovesIt`；鸿蒙 harness `VoiceBoardHarness/aScreenReaderStartsEndsAndMovesIt`。
