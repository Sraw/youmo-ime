# 13 词库与短语

区域代号 `WD`。要导入的文件先放到手机的"下载"目录：

```sh
adb push uat/fixtures/userwords.txt uat/fixtures/shijian-words.txt uat/fixtures/dict-words.txt uat/fixtures/words.csv uat/fixtures/extra.dict uat/fixtures/scel/extra.scel uat/fixtures/big-words.txt uat/fixtures/rime-words.dict.yaml uat/fixtures/mixed-words.txt uat/fixtures/initials-words.txt uat/fixtures/gbk-words.txt uat/fixtures/log-words.txt uat/fixtures/binary-words.bin uat/fixtures/pinyin-first.txt uat/fixtures/rime-percent.dict.yaml uat/fixtures/trad-words.txt uat/fixtures/trad-big5.txt uat/fixtures/no-pinyin-some.txt uat/fixtures/no-pinyin-most.txt /sdcard/Download/
```

## 用户词库

### WD-02 [P1] 拼音留空自动填
- **前提**：B0-设置，打开 **用户词库** 的"手动添加的词"。
- **操作**：点 **+**，词填「幽默」，拼音留空，保存。
- **预期**：列表里「幽默」旁显示拼音 you mo。
- **JVM**：`SettingsUatTest.aBlankPinyinIsFilledIn`（拼音留空 → 问引擎 → 填进框 → 保存 → 列表里 you mo）；设备上不跑。

### WD-03 [P0] 手动添加的词：立刻能打、整句照用、编辑、删除
<!-- learning: U-65 U-08 -->
- **前提**：B0-设置。
- **操作**：**词库与短语 → 用户词库**，在"手动添加的词"里点 **+**，词填「澜境花园」，拼音填 `lan jing hua yuan`，保存；再点 **+** 加「鲸喵屿」，拼音 `jing miao yu`；回测试页打 l a n j i n g h u a y u a n；点 ⌫ 删光，打 j i n g m i a o y u；删光，打 w o z h u z a i j i n g m i a o y u。回去点「澜境花园」，选 **编辑**，改成「澜境公园」（拼音 lan jing gong yuan）保存；回测试页打 lanjinggongyuan；再回去点它选 **删除**，回测试页再打 lanjinggongyuan。
- **预期**：加第一个词后列表里出现「澜境花园」，词数从 0 变 1；打字时「澜境花园」排第一（「蓝鲸花园」不是词库里的词，只是能按整句打出来，没有同拼音的词时加的词排第一）；jingmiaoyu 第一个是「鲸喵屿」，整句第一个是「我住在鲸喵屿」；编辑后列表显示「澜境公园」，打字时它排第一（没有同拼音的词库词）；删除后它不在列表里，也不在候选里（输入法自己的设置页里打的字不学，删掉就只是不再当词给出）。
- **JVM**：`WordsUatTest.aWordAddedByHandTypedAtOnceInSentencesEditedDeleted`（:lib:ime-eval:uatTest，真数据：打字和词库这一半）、`WordsPagesUatTest.aWordAddedByHandListedCountedEditedDeleted`（列表里出现、词数 0→1、编辑框填着原词和拼音、改后和删除后的列表）；设备上留作冒烟（真设备上从词库页加词到键盘打出来的整条）。

### WD-06 [P1] [共用] 屏蔽词
- **前提**：B0-设置。
- **操作**：**用户词库 → 屏蔽的词**，加「时间」；回测试页打 s h i j i a n。
- **预期**：候选里没有「时间」。
- **JVM**：`LexiconUatTest.aWordBlockedInTheSettingsIsNoCandidate`（:lib:ime-eval:uatTest，真数据）（屏蔽「时间」后它在屏蔽列表里，shijian 没有它）；设备上不跑。

### WD-07 [P1] [共用] 恢复屏蔽的词
<!-- learning: U-80 U-82 -->
- **前提**：B0，在键盘上长按 `shijian` 的「时间」选 **屏蔽**，确认。
- **操作**：打开 **用户词库** 的"屏蔽的词"，点「时间」恢复；回测试页打 s h i j i a n。
- **预期**：「时间」在屏蔽列表里出现过，恢复后从列表消失；候选里又有「时间」。
- **JVM**：`LexiconUatTest.aBlockedWordRestoredIsBack`（:lib:ime-eval:uatTest，真数据）（长按屏蔽后列在屏蔽的词，恢复后列表空、候选里又有）；设备上不跑。

### WD-08 [P1] [共用] 删掉你的词
<!-- learning: U-82 U-84 -->
- **前提**：B0，按 PY-34 让「汪小明」成为你的词。
- **操作**：**用户词库 → 自动学到的词** 里点「汪小明」，选 **删除**；回测试页打 w a n g x i a o m i n g，再打 w x m。
- **预期**：列表里没了；wangxiaoming 第一个是「王小明」，候选里没有「汪小明」（它不在词库里，删了就没了）；wxm 里也没有它。
- **JVM**：`LexiconUatTest.aLearnedWordDeletedIsGone`（:lib:ime-eval:uatTest，真数据）（删掉学到的「汪小明」后 wangxiaoming 第一是「王小明」、没有它，wxm 也没有）；设备上不跑。

### WD-08b [P1] [共用] 删掉的词不再学回来，选它的习惯一起清
- **前提**：B0。
- **操作**：打 m o h o u，记下第一个候选；点「莫」再点「猴」；再打 m o h o u，点「莫猴」（学成你的词）；**用户词库 → 自动学到的词** 里删掉「莫猴」。回测试页打 m o h o u 看候选，点「莫」再点「猴」；这一步做 5 轮。
- **预期**：删掉以后每一轮，mohou 的第一个都和最开始一样（「末后」），候选里没有「莫猴」，它也不回到 **自动学到的词** 里。
- **JVM**：`LexiconUatTest.aLearnedWordDeletedIsNotLearnedAgainTypedRoundAfterRound`（:lib:ime-eval:uatTest，真数据）；iOS 的 `test4Learning` 看学成、列出、删掉后没有这一轮（真机上删过「莫猴」的要先 **全部清空**）；设备上不跑。

### WD-09 [P1] 导入到用户词库，成为导入的词
<!-- learning: U-101 -->
- **前提**：B0-设置，`userwords.txt` 已放到"下载"目录（内容：「幽默测试 you'mo'ce'shi」「蓝鲸花园」「!马上就好」）。
- **操作**：**词库与短语 → 导入词库**，选 `userwords.txt`，**并入哪个词库？** 选"用户词库"。
- **预期**：显示"导入完成：导入 2 个词，添加 0 个，屏蔽 1 个…"；「幽默测试」「蓝鲸花园」都是导入的词（「蓝鲸花园」不是词库里的词，只是能按整句打出来），**导入的词** 里有 `userwords.txt` 这一批；「马上就好」进了 **屏蔽的词**。
- **JVM**：`LexiconUatTest.aWordListImportedIntoTheUserDictionary`（:lib:ime-eval:uatTest，真数据）（导入 2、添加 0、屏蔽 1，马上就好在屏蔽的词，导入的词有 userwords.txt 这一批（提示和页面的文字是界面））；设备上不跑。

### WD-09b [P1] 上千个词并入用户词库，直接导入
<!-- learning: U-101 -->
- **前提**：B0-设置，`big-words.txt`（1001 个带拼音的词，如「鲸喵屿 jing miao yu」，最后一行是屏蔽的「!马上就好」）已放到"下载"目录。
- **操作**：**词库与短语 → 导入词库**，选 `big-words.txt`，并入"用户词库"，点 **导入词库**；关掉结果后点 **导入的词**。
- **预期**：不再提示改放基础词库，直接显示"导入完成：导入 1001 个词…"（导入的词不进整句和语音，多了也不碍事）；词库页"基础词库"一节没有 `big-words`；**导入的词** 里有一行 `big-words.txt`，带导入的日子和"1001 个词还不是你的"。
- **JVM**：`LexiconUatTest.aThousandWordsImportedIntoTheUserDictionary`（:lib:ime-eval:uatTest，真数据）（导入 1001 个，导入的词里 big-words.txt 这一批 1001 个还不是你的）；设备上不跑。

### WD-10 [P1] 导出后在别处导入，词、屏蔽、学到的都在
<!-- learning: U-100 -->
- **前提**：B0-设置，手动加了「蓝鲸花园」、屏蔽了「时间」，按 PY-34 让「汪小明」成为你的词。
- **操作**：**用户词库** 里导出，存到"下载"；重置应用（README「重置」）；再 **词库与短语 → 导入词库** 选刚导出的文件。
- **预期**：导出存成 `youmo-words-日期.fxlb`（用户词库页"文件"一节的 **导出**）；选了这个文件后不问并入哪个词库，出的是恢复备份的确认框（写着来源和日期），点 **确定** 按自己的备份合并；导入后「蓝鲸花园」在"手动添加的词"里、「汪小明」在"自动学到的词"里、「时间」在屏蔽的词里；不离开 **词库与短语** 页，用户词库那一行显示的个数已是恢复后的；回测试页点 w a n g x i a o m i n g，第一个是「汪小明」。
- **JVM**：`LexiconUatTest.anExportImportedElsewhereHasTheAddedBlockedAndLearned`（:lib:ime-eval:uatTest，真数据）（导出的备份字节恢复到新装：头部可读（确认框）、添加的、屏蔽的、学到的各在原处，汪小明第一（文件名和保存界面是系统的））；设备上不跑。

### WD-10b [P1] [共用] 导入以前版本导出的文本文件，里面学到的词很多（500 个），每个都学到
- **前提**：B0-设置；一个以前版本的用户词库导出的文本文件（现在的导出是 `.fxlb`，走 WD-10），里面 500 个学到的词：第一行 `# youmo-words 1`，之后每行 `~ 词 拼音 次数`，拼音的音节用 `'` 连起来（`~ 鲸喵屿 jing'miao'yu 3`），用 `big-words.txt` 前 500 行做（把拼音里的空格换成 `'`）。
- **操作**：**词库与短语 → 导入词库** 选它；看 **用户词库 → 自动学到的词**；回测试页打第 1、第 201、第 500 个词的拼音。
- **预期**：导入完成；三个词都在「自动学到的词」里，打它们的拼音时各排第一（一次导入分几块写进学习记录，后面几块的词不丢）。
- **JVM**：`LexiconUatTest.anExportOfManyLearnedWordsIsLearnedWhole`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### WD-10a [P1] 备份带着导入的词，恢复后仍是那次导入
<!-- learning: U-101 U-106 -->
- **前提**：B0-设置，`big-words.txt`（1001 个带拼音的词）已放到"下载"目录；**词库与短语 → 导入词库** 选它，并入"用户词库"（1001 个导入的词）。
- **操作**：**用户词库 → 学习备份 → 另存一份到看得见的文件夹**，读提示，确定，存到"下载"；重置应用；**用户词库 → 学习备份 → 从备份恢复** 选刚存的文件，确定；再点 **词库与短语 → 导入的词**。
- **预期**：另存前提示用这台手机的人都能拷走这份文件；"下载"里多了 `youmo-learning-<年月日>.fxlb`；恢复后 **导入的词** 里仍是 `big-words.txt` 那一批，1001 个词，能整批撤掉。（用户词库的 **导出** 也是这样的 `.fxlb`，同样带着这一批，见 WD-10。）
- **JVM**：`LexiconUatTest.aBackupKeepsTheImportedBatch`（:lib:ime-eval:uatTest，真数据）（另存的备份恢复后仍是 big-words.txt 那一批 1001 个，能整批撤掉（另存前的提示是界面））；设备上不跑。

### WD-69 [P1] [共用] 导入的词：往后翻、展开以后点它，上屏的就是它；简拼下也在前几页
- **前提**：B0；导入一批词库里没有的 shi jian 词（`uat/fixtures/shijian-words.txt`，40 个，如「时剑」「石舰」，并入"用户词库"）。
- **操作**：分别打 shijian、sj、shij、sjgl、shijianguanli，看候选在哪里出现导入的词；把候选往后滑、点展开，再点栏上或展开页里的一个导入的词。
- **预期**：shijian、sj、shij 的前 40 个候选里就有导入的词（sjgl、shijianguanli 在整句后面，前 100 个里有）；往后滑、展开以后，已经看到的候选位置都不变；点的导入的词就是上屏（或编码行开头）的那个。
- **JVM**：`CandidatesReadOnUatTest.importedWordsStayWhereTheBarShowedThemAndATapTakesThem`（:lib:ime-eval:uatTest，真数据）、`CandidatesReadOnUatTest.noHabitMovesWhatTheBarFetched`（全拼和小鹤，学过、加过、导入过词）；设备上不跑。

## 导入词库

### WD-11 [P1] 导入 txt 词库并入"基础词库"
- **前提**：B0-设置，`dict-words.txt` 已放到"下载"目录。
- **操作**：**词库与短语 → 导入词库**，选 `dict-words.txt`，**并入哪个词库？** 选"基础词库（推荐）"；回测试页打 k e m i a o t a n g p u。
- **预期**：词库页"基础词库"一节里（内置词库下面）列出这个导入的词库；候选里有「氪喵糖铺」。
- **JVM**：`DictionaryUatTest.aTextDictionaryIntoTheBase`（一开始选基础词库；导入后列出 dict-words，合并文件里有氪喵糖铺）；设备上不跑。

### WD-13 [P1] 关闭、删除导入的词库
- **前提**：B0-设置，`dict-words.txt` 已放到"下载"目录；**词库与短语 → 导入词库** 选它，并入"基础词库（推荐）"。
- **操作**：看词库目录（以 root `ls /data/data/<包名>/files/host-data/pinyin/dictionaries`（模拟器上 `adb root` 后直接 `adb shell ls …`））；在词库页点它，看菜单，选 **关闭**；回测试页打 kemiaotangpu；再看词库目录；再回词库页点它，选 **删除**；回测试页打 kemiaotangpu；再看词库目录。
- **预期**：导入后目录里是 `dict-words.txt.gz`（压缩存放，没有 `dict-words.txt`），关闭后是 `dict-words.txt.gz.disable`，删除后两样都没有；菜单只有"关闭"和"删除"；关闭后候选第一页不再有「氪喵糖铺」；删除后词库页没有它，候选第一页也没有「氪喵糖铺」。
- **JVM**：`DictionaryUatTest.turnedOffThenDeleted`（目录依次是 dict-words.txt.gz、.gz.disable、没有；关闭和删除后合并文件里没有氪喵糖铺（菜单是界面））；设备上不跑。

### WD-14b [P1] .dict 词库并入用户词库：排位、成你的词、撤掉这批、撤销
<!-- learning: U-101 U-102 U-62 -->
- **前提**：B0-设置，`extra.dict`（Fcitx 5 词库，两个词：「骁骎 xiao'qin」「琮璟 cong'jing」）已放到"下载"目录。
- **操作**：**词库与短语 → 导入词库**，选 `extra.dict`，**并入哪个词库？** 选"用户词库"，导入；打开 **导入的词**；回测试页打 c o n g j i n g 看候选，点「琮璟」；再打 c o n g j i n g 看候选，点「琮璟」；再打一次 c o n g j i n g；打开 **用户词库 → 自动学到的词**。然后 **词库与短语 → 导入的词**，点 `extra.dict` 那一行，看提示，点 **撤掉这批**；回测试页打 x i a o q i n、c o n g j i n g。再把 `extra.dict` 导入用户词库一次，再撤掉这一批，这回在页底的提示条上点 **撤销**，看 **导入的词**，回测试页打 x i a o q i n。
- **预期**：对话框一开始选的是"基础词库（推荐）"；导入完成提示导入 2 个词；**导入的词** 里有 `extra.dict` 这一批，2 个词还不是你的；第一次打时「从警」第一、「琮璟」紧跟在它后面，在词库自带的其余同拼音词前面；点过一次后它仍排第二；点过两次后它排第一，成了你的词：在"自动学到的词"里（没有"我的词"这一页）。撤掉时那一行写着"1 个词还不是你的"，确认框问"撤掉 extra.dict 里还不是你的 1 个词？"；撤掉后提示"撤掉了 1 个导入的词"，**导入的词** 里没有这一批，xiaoqin 里没有「骁骎」，congjing 里「琮璟」照旧（它已经是你的词）；再导入时提示导入 1 个词（撤掉的「骁骎」照样导得进来，「琮璟」已是你的词）；点撤销后这一批回到 **导入的词**，「骁骎」又打得出来。
- **JVM**：`LexiconUatTest.aDictFileIntoTheUserDictionaryRanksBecomesYoursDroppedAndUndone`（:lib:ime-eval:uatTest，真数据）（extra.dict 经 LibimeFiles 读成两行导入；琮璟先在从警后、点一次第二、两次第一成学到的词；撤掉 1 个、xiaoqin 没有骁骎；再导入 1 个，撤销后回来（确认框文字是界面））；设备上不跑。
- 两次导入都有的词，撤掉一次还在，两次都撤掉才没有：Rust `a_word_two_imports_have_stays_till_both_are_dropped`、typist `a_batch_all_of_another_goes_and_comes_back_and_leaves_its_words`；设备上不跑。
- **iOS**：撤掉一批、撤销、再撤掉：`ios/tools/sim-test.sh` 的 testWordFiles；隔了重开的引擎、又导入过别的：Rust `a_batch_taken_back_is_put_back_by_an_engine_opened_since_but_for_words_there_again`。

### WD-14z [P1] 搜狗细胞词库（.scel）并入用户词库，成为导入的词
<!-- learning: U-101 -->
- **前提**：B0-设置，`extra.scel`（搜狗细胞词库格式，两个词：「骁骎 xiao'qin」「琮璟 cong'jing」，各带词频）已放到"下载"目录。
- **操作**：**词库与短语 → 导入词库**，选 `extra.scel`，**并入哪个词库？** 选"用户词库"，导入；打开 **导入的词**；回测试页打 c o n g j i n g 看候选。
- **预期**：导入完成提示导入 2 个词；**导入的词** 里有 `extra.scel` 这一批；「从警」第一，「琮璟」第二，在词库自带的其余同拼音词前面。（这条走用户词库的读法；并入基础词库时 .scel 先转换成文本，那条路见 WD-14z2。）
- **JVM**：`LexiconUatTest.aScelFileIntoTheUserDictionaryIsImportedWords`（.scel 导入用户词库、批次、congjing 有琮璟）；设备上不跑。

### WD-14z2 [P1] 搜狗细胞词库（.scel）并入基础词库
- **前提**：B0-设置，`extra.scel`（同 WD-14z）已放到"下载"目录。
- **操作**：**词库与短语 → 导入词库**，选 `extra.scel`，**并入哪个词库？** 选"基础词库"，导入；回测试页打 c o n g j i n g 看候选。
- **预期**：词库页"基础词库"一节里列出 `extra` 这个导入的词库；「琮璟」在候选里。（并入基础词库时 .scel 先转换成文本词库再编译，转换坏了只有这条能在设备上看出来。）
- **JVM**：`BaseDictionaryUpgradeUatTest.aScelFileIntoTheBaseIsConvertedAndMerged`（.scel 转成文本词库并入基础词库、列出 extra、有琮璟）；设备上不跑。

### WD-14z3 [P1] 太大的词库文件拷贝到一半就拒绝，不留东西
- **前提**：B0-设置；"下载"里有一个超过 32 MB 的 `big.scel`（`head -c 34000000 /dev/zero > big.scel` 后推过去）。
- **操作**：**词库与短语 → 导入词库**，选 `big.scel`；看提示；回词库页看列表。
- **预期**：提示「文件太大，导入不了这么大的这类文件」，不问并入哪个词库；词库页的列表和导入前一样；缓存里不留拷贝了一半的文件。（`.dict` 超过 64 MB、文本超过 512 MB 也是这一句，见 docs/words.md 的拒绝原因表。）
- **JVM**：`PinyinDictManagerTest.aBinaryDictionaryPastItsCapIsRefusedAsItIsCopied`（读到 32 MB 就停、拒绝原因是太大、提示是这一句、缓存里什么都不留）；文件不大、读出来的词和拼音却太多的 `.scel` 见 Rust `words_past_the_most_text_a_dictionary_makes_are_refused_as_too_large`，提示是同一句（`DictionaryDoorsTest`；并入用户词库时 `PinyinDictionaryFragmentTest.aCellDictionaryOfTooMuchTextForTheUserDictionaryIsRefusedInTheUsersWords`）；设备上不跑。

### WD-14d [P0] 上百万词的大词库并入基础词库，键盘不崩
- **前提**：B0-设置，雾凇拼音（rime-frost）发布的 `frost_dict_for_fcitx5.txt`（约 89 MB、191 万行，词、`'` 分开的拼音、概率三列；是哪一份、哈希多少见 [README](README.md) 的 fixtures 一行）已放到"下载"目录。
- **操作**：**词库与短语 → 导入词库**，选它，看 **并入哪个词库？** 的标题；选"基础词库（推荐）"导入，等导入完；回测试页点输入框弹出键盘，按 [README](README.md#量-java-堆) 的做法量 Java 堆 5 次（导入前也这样弹出键盘、打几个字量 5 次作对照）；打 a b a z h o u（阿坝州）、g e n n i s h u o（跟你说）；看词库目录的文件大小（以 root `ls -l /data/data/<包名>/files/host-data/pinyin/dictionaries`，模拟器上 `adb root` 后直接 `adb shell`）。
- **预期**：读文件和导入时对话框有进度条和百分比（正在分析格式、正在整理词条……），一路往前走，各一分钟以内；标题下面写着"词库文本 · 拼音用 ' 分开 · 第三列是概率 · 1914461 个词 · 176 行读不懂"（词数只算带拼音的词，只写了词的行另写"N 个词没有拼音"）；导入完词库页"基础词库"一节列出 frost_dict_for_fcitx5，写着约 191 万个词；键盘照常弹出、打字不卡、不崩，Java 堆和导入前差不多（后 4 次读数的中位数比导入前多不到 64 MB；不该是上百 MB）；候选里有「阿坝州」，gennishuo 前三个候选里有「跟你说」；词库目录里是 `frost_dict_for_fcitx5.txt.gz`（约 24 MB）和 `merged.ymd`（约 50 MB），没有 `.txt`、`.tmp` 文件。
- **注**：发版时用发布包脚本跑（`UAT_BUILD=release`），平时不跑（用户 2026-10-30 定：要雾凇拼音，一条三四分钟）。
- **iOS**：现做一份 1,000,000 词的词库导入，键盘照常打字，内存不过 60 MB：testAMillionWordsInTheBase（不用 adb，没有 Java 堆）。

### WD-14e [P1] Rime 词库（.dict.yaml）认出格式，并入基础词库
- **前提**：B0-设置，`rime-words.dict.yaml`（Rime 的表头，三个词，拼音用空格分开，带词频）已放到"下载"目录。
- **操作**：**导入词库**，选 `rime-words.dict.yaml`，看标题和一开始选的；选"基础词库（推荐）"导入；回测试页打 k e m i a o x i n g g a n g。
- **预期**：一开始选的是"基础词库（推荐）"；标题下面写着"Rime 词库 · 拼音用空格分开 · 第三列是词频 · 3 个词"；词库页列出 rime-words（没有 `.dict.yaml`，也不剩 `.dict`）；候选里有「氪喵星港」。
- **JVM**：`DictionaryUatTest.aRimeDictionaryKnownAndImported`（认出 Rime、空格分开、词频、3 个词（标题的各项）；列出 rime-words，有氪喵星港）；鸿蒙、iPhone 的名字：Rust `names_are_the_files_without_their_extension`；设备上不跑。

### WD-14f [P1] 格式拿不准的文件不导入，说明原因
- **前提**：B0-设置，`mixed-words.txt`（一半行词在前、一半拼音在前）、`initials-words.txt`（拼音只写声母）、`gbk-words.txt`（GBK 编码的两个词）已放到"下载"目录。
- **操作**：依次 **导入词库** 选 `mixed-words.txt`、`initials-words.txt`，各选"基础词库"点 **导入词库**；再导入 `gbk-words.txt`，看标题，取消。
- **预期**：前两个照样弹出并入哪个词库的选择（标题下面没有认出的格式），选"基础词库"导入后分别提示"格式不支持：文件里混有不同格式的行"和"格式不支持：只有声母，无法确定读音"，词库页没有新增条目（选"用户词库"的话照旧逐行导入，读不懂的行跳过）；`gbk-words.txt` 的标题下面写着"GBK 编码"和"2 个词"。
- **JVM**：`DictionaryUatTest.aFileNotSurelyReadIsRefusedWithWhy`（混有不同格式、只有声母各自的拒绝原因，词库没有新增；gbk 是 GBK 编码、2 个词）；设备上不跑。

### WD-14g [P1] 超过 10 万词的词库不能并入用户词库
- **前提**：B0-设置，"下载"里有 `user-100k.txt`，100,001 个六字词带拼音，这样生成再推过去：`python3 -c "import itertools as i;c=list(zip('啊吧擦大饿发嘎哈鸡卡','a ba ca da e fa ga ha ji ka'.split()));open('user-100k.txt','w').write(''.join(''.join(x[0] for x in w)+' '+\"'\".join(x[1] for x in w)+'\\n' for w in i.islice(i.product(c,repeat=6),100001)))"`、`adb push user-100k.txt /sdcard/Download/`。
- **操作**：**导入词库**，选 `user-100k.txt`，选"用户词库"，导入。
- **预期**：提示"这个词库太大，请并入基础词库"；**导入的词** 里没有这一批，用户词库不变。
- **JVM**：`DictionaryUatTest.pastAHundredThousandWordsIsNoImportForTheUser`（100,001 个词的文件算出 100,001 个，用户词库放不下，提示这个词库太大）；设备上不跑。

### WD-14h [P0] 从 0.3.1 升级：已导入的大词库在后台转换、合成，键盘不崩
- **前提**：B0-设置，先回测试页弹出键盘、打几个字，按 [README](README.md#量-java-堆) 的做法量 Java 堆 5 次作对照；强行停止应用；把 `frost_dict_for_fcitx5.txt` 按 0.3.1 存词库的样子放进词库目录：先 `adb push frost_dict_for_fcitx5.txt /data/local/tmp/`，再以 root 拷成 `/data/data/<包名>/files/host-data/pinyin/dictionaries/frost.txt` 并 `chown` 成应用的用户（目录没有就建，同样 `chown`），删掉那里的 `merged.ymd`（如果有）；再放一个 0.3.1 停用的词库 `old.txt.disable`（一行「氪喵星港 ke'miao'xing'gang 0.0」）。
- **操作**：回测试页点输入框弹出键盘，马上打几个字；等到词库目录里有了 `merged.ymd`、没有 `frost.txt`（最多五分钟），看词库目录；按 [README](README.md#量-java-堆) 的做法量 Java 堆 5 次；打 a b a z h o u。
- **预期**：键盘马上弹出、照常打字，不崩、不卡（0.3.1 在这里每次弹键盘都内存不够、最后崩掉）；转换、合成时空闲栏写着「正在升级词库格式 N%」，下面一条细进度线往前走；合好后提示「词库格式已升级」；五分钟内词库目录里是 `frost.txt.gz`、`old.txt.gz.disable` 和 `merged.ymd`，`frost.txt`、`old.txt.disable` 没有了；Java 堆和对照差不多（后 4 次读数的中位数多不到 64 MB）；候选里有「阿坝州」，打 g e n n i s h u o 前三个候选里有「跟你说」；词库页列出 frost，写着约 191 万个词；old 列成「已关闭」，打 kemiaoxinggang 没有「氪喵星港」。合成快（正式版约半分钟）时空闲栏和提示可能来不及看到，以目录、合成日志和候选为准。
- **JVM**：`BaseDictionaryUpgradeUatTest.v031sTextDictionariesAreUpgradedAtTheStart`（0.3.1 的目录：frost.txt、old.txt.disable 转成 .gz、合成 merged.ymd、开关照旧、阿坝州有、氪喵星港无）；设备上只看真升级不崩。
- **注**：发版时用发布包脚本跑（`UAT_BUILD=release`），平时不跑（用户 2026-10-30 定：要雾凇拼音，一条三四分钟）。

### WD-14i [P1] 导入大词库时取消：什么都不变
- **前提**：B0-设置，已按 WD-14e 把 `rime-words.dict.yaml` 并入基础词库；`frost_dict_for_fcitx5.txt` 放在下载目录。
- **操作**：**词库与短语 → 导入词库** 选 frost，看读文件时的对话框；选「基础词库」点 **导入词库**，对话框显示「正在整理词条… N%」时点 **取消**；再导入一次，点 **导入词库** 后等「正在导入」对话框出现马上点它的 **取消**（还在保存词库时，记下这时对话框写的什么）；看词库页、词库目录和应用的缓存目录（先 `adb root` 再 `adb shell ls -a /data/data/<包名>/cache`；列不出来就记为阻塞）；打 k e m i a o x i n g g a n g。
- **预期**：读文件和导入时都有进度条和百分比（正在分析格式，再到正在整理词条），一路往前走；取消后对话框关掉，不报错；词库页和词库目录跟导入前一样（没有 frost，没有 `.tmp` 或 `.build` 文件），缓存目录里没有 `import*` 文件；候选里仍有「氪喵星港」。
- **JVM**：`DictionaryUatTest.aCancelledImportChangesNothing`（导入时取消：目录、词库页、缓存都和之前一样，仍有氪喵星港。用 big-words.txt 代替 frost）；设备上不跑。
- **iOS**：进度和 **取消** 在页顶一行；取消后列表和词库目录里都没有它：`ios/tools/sim-test.sh` 的 testABaseImportCancelled；点了导入以后离开这一页，照样导入完：OpenedFilesTests 的 testAConfirmedImportIntoTheBaseGoesOnOncePagesClose；每一步取消、合并失败都不留文件：Rust `an_import_cancelled_at_any_step_or_not_compiled_in_leaves_nothing_behind`。

### WD-14j [P1] 停用、启用、删除词库：合好之前页面说正在更新
- **前提**：B0-设置，已按 WD-14e 把 `rime-words.dict.yaml` 并入基础词库。
- **操作**：在词库页点 rime-words → **关闭**，打 k e m i a o x i n g g a n g；再 **开启**，再打；再 **删除**，再打。每次操作后看词库目录。（换成 frost 这样的大词库更容易看到进度，见 WD-14j2。）
- **预期**：每次操作后行的状态马上变，词库目录（以 root `ls /data/data/<包名>/files/host-data/pinyin/dictionaries`（模拟器上 `adb root` 后直接 `adb shell ls …`））里依次是 `rime-words.txt.gz.disable`、`rime-words.txt.gz`，删除后都没有；合成时间长时（大词库）「基础词库」一节显示「正在更新词库」和「正在更新 N%，完成前打字仍用原来的词库」，合好以后词数更新（3 个词的小词库来不及看到）；关闭后没有「氪喵星港」，开启后又有，删除后行没了、也没有这个词。
- **JVM**：`DictionaryUatTest.turnedOffOnAndDeleted`（关闭、开启、删除后目录依次是 .gz.disable、.gz、没有，氪喵星港随之没有、有、没有）；设备上不跑。

### WD-14j2 [P1] 大词库合成中关闭另一个词库
- **前提**：B0-设置，已按 WD-14e 把 `rime-words.dict.yaml` 并入基础词库；frost（`UAT_FROST`，见 WD-14d）在手边，没有就记 Blocked。
- **操作**：把 frost 也并入基础词库；在 frost 上点 **关闭**（剩下的小，马上合好），再点 **开启**；「基础词库」一节显示「正在更新 N%」时马上把 rime-words **关闭**。
- **预期**：不弹"词库没能更新"；合好以后 frost「已开启 · 1914461 个词」，rime-words「已关闭 · 3 个词」。
- **JVM**：`DictionaryUatTest.anotherTurnedOffWhileABigOneCompiles`（合成停在读词时关掉 rime-words：不报没能更新，big-words 开着 1001 个词、rime-words 关着。用 big-words 代替 frost，合成由钩子停住）；设备上不跑。

### WD-14k [P1] 第三列按认出的含义排先后
- **前提**：B0-设置，`log-words.txt`（四个词，第三列是对数概率，三行负数、一行「量子喵星」是 `1`；「氪喵糖果」「氪喵堂果」拼音都是 ke'miao'tang'guo，文件里「氪喵糖果」在前、数小：-9.5 对 -3.2）已放到"下载"目录。
- **操作**：**导入词库**，选 `log-words.txt`，看标题；选"基础词库（推荐）"导入；回测试页打 k e m i a o t a n g g u o。
- **预期**：标题下面写着"第三列是对数概率"和"4 个词"；候选里「氪喵堂果」排在「氪喵糖果」前面（数大的在前，不按文件里的先后；一行 `1` 不让整个文件改按文件里的先后出词）。
- **JVM**：`DictionaryUatTest.theThirdColumnRanksAsItIsRead`（认出对数概率、4 个词；合并文件里氪喵堂果的分数高于氪喵糖果）；设备上不跑。

### WD-14l [P1] 二进制文件直接拒绝；拼音在前、连写的词库认得出
- **前提**：B0-设置，`binary-words.bin`（含 NUL 字节的二进制文件，代替搜狗 `.bin` 备份）、`pinyin-first.txt`（三行，拼音在前且连写，如 `kemiaoyu 氪喵屿`）已放到"下载"目录。
- **操作**：**导入词库** 选 `binary-words.bin`；再 **导入词库** 选 `pinyin-first.txt`，看标题，选"基础词库（推荐）"导入；回测试页打 k e m i a o y u。
- **预期**：`binary-words.bin` 读完不出并入哪个词库的选择，直接提示"格式不支持：这不是文本文件"，词库页没有新增；`pinyin-first.txt` 的标题下面写着"拼音在前"和"拼音连写"、"3 个词"，词库页列出 pinyin-first，候选里有「氪喵屿」。
- **JVM**：`DictionaryUatTest.aBinaryFileRefusedPinyinFirstRunTogetherRead`（二进制文件拒绝（不是文本文件）；pinyin-first 认出拼音在前、连写、3 个词，有氪喵屿）；设备上不跑。

### WD-14m [P1] 同名的词库已在基础词库：先问要不要改并入用户词库
- **前提**：B0-设置，按 WD-11 把 `dict-words.txt` 并入基础词库；然后用同名、五个新词的 `uat/fixtures/same-name/dict-words.txt` 换掉"下载"里那份：`adb push uat/fixtures/same-name/dict-words.txt /sdcard/Download/`（原来那五个词已在基础词库里，再导入一个也不会进用户词库）。用完把原来的推回去。
- **操作**：再 **导入词库** 选 `dict-words.txt`，看出来的对话框；点 **并入用户词库**；打开 **导入的词**。
- **预期**：选完文件马上（还没出"正在分析格式"的进度）弹出"基础词库里已有名为「dict-words」的词库。改为并入用户词库吗？"，不出并入哪个词库的选择；点 **并入用户词库** 后读文件、导入完成，提示导入 5 个词；**导入的词** 里有 `dict-words.txt` 这一批；基础词库一节仍只有一个 dict-words。
- **JVM**：`DictionaryUatTest.aNameInTheBaseAlreadyAsksForTheUser`（同名已在基础词库（先问的条件），并入用户词库是 5 个词，不会再进基础词库（对话框是界面））；设备上不跑。

### WD-14n [P2] Rime 词库里写成百分数的权重照常导入
- **前提**：B0-设置，`rime-percent.dict.yaml`（Rime 表头，三个词，两行第三列是 `5%`、`80%` 这样的百分数，一行没有）已放到"下载"目录。
- **操作**：**导入词库** 选它，看标题；选"基础词库（推荐）"导入；回测试页打 k e m i a o d e n g g a n g。删掉它，再导入一次，这次选"用户词库"，打开 **导入的词**，再打一遍。
- **预期**：不提示格式不支持；标题下面写着"Rime 词库"和"3 个词"、没有"读不懂"；词库页列出 rime-percent；候选里有「氪喵灯港」。导入用户词库时提示导入 3 个词，**导入的词** 里三个都在，「氪喵灯港」也打得出。
- **JVM**：`DictionaryUatTest.rimesPercentWeightsImported`（Rime、3 个词、没有读不懂；有氪喵灯港）、Rust `a_share_in_percent_or_a_number_with_an_exponent_is_no_part_of_the_word`（用户词库那一遍）；设备上不跑。

### WD-14o [P1] 用户词库 10 万词的上限按导入的词总数算
- **前提**：B0-设置，"下载"里有 `big-words.txt` 和 `user-99k.txt`（99,500 个六字词带拼音，生成法同 WD-14g，把 `100001` 换成 `99500`、文件名换成 `user-99k.txt`）。
- **操作**：**导入词库** 选 `big-words.txt`，选"用户词库"导入；再导入 `user-99k.txt`，选"用户词库"；打开 **导入的词**，把 `big-words.txt` 那一批撤掉；再把 `user-99k.txt` 导入用户词库。
- **预期**：`big-words.txt` 导入 1001 个词；第一次导入 `user-99k.txt` 提示"用户词库里导入的词已近上限，放不下这些词；请并入基础词库，或先删掉以前导入的词"（单看它不到 10 万，加上已导入的 1001 个就超了），**导入的词** 里没有这一批；撤掉 `big-words.txt` 后再导入成功，提示导入 99500 个词。
- **JVM**：`DictionaryUatTest.theUsersCapCountsWhatWasImportedBefore`（已导入 1001 个时 99,500 个放不下、提示已近上限；撤掉后放得下）；设备上不跑。
- **鸿蒙**：恢复带来的导入的词也算在内，备份带来的里放不下的整批不并进来，说有几个，手机上原来的不动：youmo-typist 的 Rust 测试和 entry/src/test `WordFiles.test.ets`。

### WD-14p [P1] UTF-8 的繁体词库能并入基础词库；Big5 的不行
- **前提**：B0-设置，`trad-words.txt`（UTF-8，12 个繁体词，如「氪喵燈塔」ke miao deng ta）和同样内容存成 Big5 的 `trad-big5.txt` 已放到"下载"目录。
- **操作**：**导入词库** 选 `trad-words.txt`，选"基础词库（推荐）"导入；回测试页打 k e m i a o d e n g t a；再 **导入词库** 选 `trad-big5.txt`，选"基础词库"点 **导入词库**。
- **预期**：`trad-words.txt` 照常导入（字和读音对不上只查按 GBK 读的文件），词库页列出 trad-words，候选里有「氪喵燈塔」；`trad-big5.txt` 提示"格式不支持：字和读音大多对不上…"，词库页没有 trad-big5。
- **JVM**：`DictionaryUatTest.utf8TraditionalInBig5Not`（UTF-8 繁体照常并入、有氪喵燈塔；Big5 的拒绝为字和读音对不上（基础词库的读音用 UTF-8 那份的字代替））；设备上不跑。

### WD-14q [P1] 只写了词的行：并入基础词库时按词库推拼音，推不出的单列
- **前提**：B0-设置，`no-pinyin-some.txt`（60 行带拼音，1 行只有词「氪喵无音」）、`no-pinyin-most.txt`（3 行带拼音，7 行只有词，字都是常用字）已放到"下载"目录。
- **操作**：**导入词库** 选 `no-pinyin-some.txt`，看标题，取消；再 **导入词库** 选 `no-pinyin-most.txt`，看标题，选"基础词库"点 **导入词库**。
- **预期**：并入基础词库时只写词的行按词库推拼音（0.6.0 起）：`no-pinyin-some.txt` 的标题下面写着"61 个词"和"其中 1 个词的拼音按词库推出"；`no-pinyin-most.txt` 写着"10 个词"和"其中 7 个词的拼音按词库推出"，导入后词库页"基础词库"里多了它。有带拼音的行时，推不出拼音的只写词不算进 2% 的上限：照样能并入基础词库，标题下写「N 个词推不出拼音（并入基础词库时跳过）」，这些词跳过。只有没有一行带拼音或推出拼音（比如全是只写词的行、字都不在词库里），或者屏蔽行（`!` 开头）超过 2% 时，才提示"格式不支持：有些行没有拼音；没有拼音的词只能并入用户词库"。
- **JVM**：`DictionaryUatTest.wordsWithoutPinyinApartTooManyNotForTheBase`（不推拼音时的读法：60 个词、1 个没有拼音；太多的拒绝为有些行没有拼音）；`DictionaryUatTest.wordsAloneGuessedAreCountedAndTheBaseTakesThem`（带推拼音：两个文件标题的计数，no-pinyin-most 并入基础词库，推不出的跳过并计数）；推拼音的那半：`PinyinDictManagerTest.aListOfWordsAloneIsPreparedWithTheReadingsGuessed`、Rust `a_guess_fills_in_among_words_with_pinyin_and_leaves_the_blocked_alone`；设备上不跑。

### WD-14s [P1] 升级转换词库时强行停止，再打开接着做完
- **前提**：B0-设置，按 WD-14h 的前提放好 0.3.1 样子的 `frost.txt`（不放 `old.txt.disable`）。
- **操作**：回测试页点输入框弹出键盘；空闲栏出现「正在升级词库格式 N%」、N 还不到 30 时马上强行停止应用（`adb shell am force-stop <包名>`；前 30% 是转换，过了就已经转换完了）；看词库目录：没有 `frost.txt` 了就是停晚了，重新放好前提再来；再回测试页弹出键盘，等到提示「词库格式已升级」（最多三分钟）；看词库目录；打 a b a z h o u。
- **预期**：强行停止后目录里有 `frost.txt`（可能还有一个 `.tmp` 文件或已经有 `frost.txt.gz`）；再打开后又显示「正在升级词库格式 N%」，合好以后目录里只有 `frost.txt.gz` 和 `merged.ymd`，没有 `frost.txt`、`.tmp` 文件；候选里有「阿坝州」；词库页里 frost 只有一行，约 191 万个词。
- **JVM**：`DictionaryUatTest.anUpgradeKilledAsItConvertsIsFinishedAtTheNextStart`（强停留下的 frost.txt 和写了一半的转换文件，下次启动仍是升级，做完只剩 frost.txt.gz、有阿坝州、一行。frost 用小文本代替）；设备上不跑。

### WD-14s2 [P1] 升级转换完、合成没完时强行停止，再打开仍是升级
- **前提**：B0-设置，按 WD-14h 的前提放好 0.3.1 样子的 `frost.txt`（不放 `old.txt.disable`）。
- **操作**：回测试页点输入框弹出键盘；空闲栏的「正在升级词库格式 N%」出现后，看词库目录（`ls -a`）：一有 `frost.txt.gz`、没有 `frost.txt` 和 `merged.ymd`（转换已提交、正在合成；空闲栏到 30% 时 gzip 可能还没改名，别按它）就马上强行停止应用（`adb shell am force-stop <包名>`）；看词库目录（`ls -a`）：要有 `frost.txt.gz`、没有 `frost.txt` 和 `merged.ymd`，不是这样就重新放好前提再来；再回测试页弹出键盘，等 `merged.ymd` 出现（最多五分钟）；看词库目录；打 a b a z h o u。
- **预期**：强行停止后目录里有 `.merged.upgrading`；再打开后空闲栏又写着「正在升级词库格式 N%」（不是「正在更新 N%」），合好以后提示「词库格式已升级」；目录里有 `frost.txt.gz` 和 `merged.ymd`，没有 `.merged.upgrading`；候选里有「阿坝州」。
- **JVM**：`DictionaryUatTest.anUpgradeKilledAfterItsConversionIsStillAnUpgrade`（转换完、合成没完时停下：有 .merged.upgrading；再启动仍是升级，做完没有它、有阿坝州）；设备上不跑。

### WD-14t [P1] 升级转换中停用、删除词库
- **前提**：B0-设置，按 WD-14h 的前提放好 0.3.1 样子的 `frost.txt`；再放一个 0.3.1 的词库 `small.txt`（一行「氪喵星港 ke'miao'xing'gang 0.0」）（正式版 89 MB 的 frost 一秒内就转换完，来不及操作：在 `frost.txt` 末尾接上几百 MB 以 `#` 开头的随机字母注释行，合成时跳过、不算词，转换要几十秒，例如 `head -c 300000000 /dev/urandom | base64 -w 100 | sed 's/^/#/' >> frost.txt`）。
- **操作**：打开词库页（两个都列着）；回测试页点输入框弹出键盘，空闲栏出现「正在升级词库格式 N%」、N 还不到 30 时马上回词库页，看一眼词库目录（还有 `frost.txt` 才算；没有就是转换已经做完，重新放好前提再来），在 small 上点 **删除** 并确认，在 frost 上点 **关闭**；等「基础词库」一节不再显示「正在升级词库格式」「正在更新」，词库目录里也没有 `.txt`、`.txt.disable`、`.tmp` 文件（最多三分钟）；看词库目录；打 k e m i a o x i n g g a n g；回词库页在 frost 上点 **开启**，看「基础词库」一节和空闲栏，等它合好（最多三分钟）。
- **预期**：两次操作都不报错，行的状态马上变；不弹"词库没能更新"；做完后词库页只有 frost，写着「已关闭」；词库目录里是 `frost.txt.gz.disable`，没有 `small` 开头的文件，也没有 `frost.txt`、`frost.txt.gz`；候选里没有「氪喵星港」；再开启 frost 时写着「正在更新 N%」，从头到尾不出现「正在升级词库格式」，也不提示「词库格式已升级」（转换后的 `.gz` 带着旧文本的时间，不能因此当成升级；「正在更新」消失后再看两秒，这个提示在合好时才出）。
- **JVM**：`DictionaryUatTest.turnedOffAndDeletedAsTheyConvert`（转换中删 small、关 frost：只剩 frost.txt.gz.disable，没有氪喵星港；再开启只是更新、不说升级）；设备上不跑。

### WD-14t2 [P1] 升级时没删掉的旧文本：下一次合成只删掉它，关了再开也不重新转换、不提示升级
- **前提**：B0-设置，按 WD-14h 的前提放好 0.3.1 样子的 `frost.txt`，回测试页弹出键盘，等它升级合好（目录里是 `frost.txt.gz` 和 `merged.ymd`，最多五分钟）。
- **操作**：强行停止应用；在 `frost.txt.gz` 旁放一个文本 `frost.txt`（一行「氪喵星港 ke'miao'xing'gang 0.0」），时间改到整秒（`adb shell touch -d @<秒数> <目录>/frost.txt`），再写 `<目录>/.merged.left`，内容一行 `frost.txt<TAB><字节数><TAB><秒数>000`（像上次升级转换后删除被拒留下的记录）；回测试页弹出键盘，看空闲栏两秒，`ls -a` 目录（没改动的启动不合成，`.merged.left` 和 `frost.txt` 都还在）；打开词库页，等它的重试删掉 `.merged.left`（最多两分钟）；页面开着，用 adb 照上面再放一次 `frost.txt` 和 `.merged.left`；在 frost 上点 **关闭**，再点 **开启**（留下的文本旁边开关词库），等「正在更新」离开（整个 frost 重新合成，最多三分钟），再看两秒；看词库页和词库目录；打 a b a z h o u、k e m i a o x i n g g a n g。
- **预期**：空闲栏和词库页都不出现「正在升级词库格式」，也不提示「词库格式已升级」；词库页 frost 已开启、写着词数；目录里没有 `frost.txt`、`.merged.left`，`frost.txt.gz` 还在；abazhou 的候选里有「阿坝州」，kemiaoxinggang 第一页没有「氪喵星港」（留下的文本没被当成新的再转换）。
- **JVM**：`DictionaryUatTest.aTextLeftAfterAnUpgradeIsDeletedNotConvertedAgain`（留下的旧文本和 .merged.left：页面重试删掉它们；关了再开也不升级、不转换，有阿坝州、没有氪喵星港）；设备上不跑。

升级时删不掉已转换文本的那一下（F3660：`.txt` 已转成 `.gz` 但删除被拒）没有用例：当初在 redroid 上 adb 改不了应用目录的权限让删除被拒而旁边的改名照常，用 root 去改又不像真手机，单元测试也造不出。它留下的状态（`.merged.left` 记着的文本）之后的合成怎么处理，由 WD-14t2 用 adb 直接造出来测。

### WD-14w [P1] 升级转换词库时导入新词库
- **前提**：B0-设置，按 WD-14h 的前提放好 0.3.1 样子的 `frost.txt`（不放 `old.txt.disable`）；`dict-words.txt` 已放到"下载"目录；`frost.txt` 照 WD-14t 接上注释行。
- **操作**：回测试页点输入框弹出键盘；空闲栏出现「正在升级词库格式 N%」、N 还不到 30 时，回 **词库与短语 → 导入词库** 选 `dict-words.txt`，选"基础词库（推荐）"点 **导入词库**，点之前看一眼词库目录（还有 `frost.txt` 才算；没有就是转换已经做完，重新放好前提再来），看对话框里的进度，等它关上（最多五分钟）；对话框里没出现「正在转换」时，看点下去之后目录里还有没有 `frost.txt`：没有就是转换在点之前刚做完，重新放好前提再来；回测试页打 k e m i a o t a n g p u、a b a z h o u；打开词库页。
- **预期**：对话框先写着「正在转换… N%」（等那边的转换），再往后是「正在整理词条」等，最后关上，提示导入成功；不挂住、不弹"词库没能更新"；kemiaotangpu 的候选里有「氪喵糖铺」，abazhou 的候选里有「阿坝州」；词库页"基础词库"一节 frost 和 dict-words 都已开启；词库目录里是 `frost.txt.gz`、`dict-words.txt.gz` 和 `merged.ymd`，没有 `.txt`、`.tmp` 文件。
- **JVM**：`DictionaryUatTest.anImportWhileAnUpgradeConverts`（转换中导入 dict-words：等转换完再导入，两个都开着，目录只有两个 .gz，两边的词都有）；设备上不跑。

### WD-14x [P1] 基础词库的文件坏了：跳过它、行上写明，其余照常
- **前提**：B0-设置，按 WD-11 把 `dict-words.txt` 并入基础词库，再把 `rime-words.dict.yaml` 也并入基础词库。
- **操作**：强行停止应用；把词库目录里的 `dict-words.txt.gz` 截成只剩前 30 字节（`adb shell 'head -c 30 <目录>/dict-words.txt.gz > <目录>/x && mv <目录>/x <目录>/dict-words.txt.gz'`，像复制时被截断）；回测试页弹出键盘，等词库目录里出现 `.merged.unreadable`（`ls -a`，最多两分钟；「氪喵星港」在强行停止前的 merged.ymd 里就有，看到它不说明已经重新合过），再打 k e m i a o x i n g g a n g、k e m i a o t a n g p u；打开词库页；在 dict-words 上点 **删除** 并确认，按 WD-11 重新导入 `dict-words.txt`；打 k e m i a o t a n g p u；打开词库页。
- **预期**：不弹"词库没能更新"；kemiaoxinggang 的候选里有「氪喵星港」（别的词库照常并入），kemiaotangpu 第一页没有「氪喵糖铺」；词库页 dict-words 的行上写着「读不了，没有并入：删掉后重新导入」，不是词数。重新导入后「氪喵糖铺」回来了，dict-words 只有一行、写着词数。
- **JVM**：`DictionaryUatTest.aDamagedFileIsSkippedTheRestMerged`（截短的 dict-words 列为读不了、0 个词，其余照常；删掉重导后回来）、`MergedDictionaryTest`（备份带回来的词库里有一行长得没有尽头的，跳过那一行，不占满内存）；设备上不跑。

### WD-14x2 [P1] 基础词库的文件中间坏了：前面读到的词照常并入，行上写明可能不全
- **前提**：B0-设置，`big-words.txt` 已放到"下载"目录；**导入词库** 选它并入"基础词库"。
- **操作**：强行停止应用；把词库目录里的 `big-words.txt.gz` 截成原来的三分之二（`adb shell 'head -c <三分之二字节数> <目录>/big-words.txt.gz > <目录>/x && mv <目录>/x <目录>/big-words.txt.gz'`）；回测试页弹出键盘，等词库目录里出现 `.merged.unreadable`（`ls -a`，最多两分钟）；打 j i n g m i a o y u、j u x i n g y u；打开词库页。
- **预期**：候选里有「鲸喵屿」（文件第一行，截断前的词照常并入），juxingyu 第一页没有「橘星屿」（文件最后一个词，在截断之后；还在就是没重新合）；词库页 big-words 的行上写着「文件损坏，并入了 N 个词，可能不全：删掉后重新导入」，N 大于 0、小于 1001，不是「读不了」。
- **JVM**：`DictionaryUatTest.aFileDamagedHalfwayGivesWhatWasReadBefore`（截到三分之二：列为文件损坏、并入的词数在 1 到 1000 之间，有鲸喵屿、没有橘星屿）；设备上不跑。

### WD-14x3 [P1] 并入基础词库时应用被强行停止：自己再并一次，连着两次就停下，等打开基础词库页
- **前提**：B0-设置，`big-words.txt` 已放到"下载"目录。
- **操作**：**导入词库** 选它并入"基础词库"，还在并入时强行停止应用；回测试页弹出键盘，等并完，打 j i n g m i a o y u。再导入一遍，连着两次：并入时强行停止、弹出键盘等它开始并、再强行停止；弹出键盘打 j i n g m i a o y u；打开 **词库与短语 → 基础词库** 页，等并完，再打一遍。
- **预期**：停一次：下次弹出键盘时自己再并，候选里有「鲸喵屿」。停两次：键盘照常打字，不再自己并，没有「鲸喵屿」；打开基础词库页（或再导入、删掉、停用一个词库）后重新并，候选里又有「鲸喵屿」。
- **JVM**：`MergedDictionaryKilledTest.aCompileAKillEndedIsMadeOnceMoreByItself`（停一次，自己再并）、`MergedDictionaryKilledTest.aCompileTwoKillsEndedHasFailedTillRetried`（停两次不再并；来源变了、打开页面后再并）；设备上不跑。

### WD-14y [P1] 升级时词库没能转换（手机空间不够）：原文本留着、行上写明，腾出空间再开词库页就转换
- **前提**：B0-设置；强行停止应用，在词库目录放一个 0.3.1 的词库 `small.txt`（一行「氪喵星港 ke'miao'xing'gang 0.0」）。模拟器上没法安全地把空间占满（当初 redroid 上也一样）：在压缩文件要写的位置放一个非空目录顶替（`adb shell 'mkdir -p <目录>/small.txt.gz.convert.tmp/full && touch <目录>/small.txt.gz.convert.tmp/full/x'`），写入同样失败。真手机上可以改成真的占满空间（拷大文件把剩余空间占到几 MB 以内），腾出空间就是删掉这些大文件。
- **操作**：回测试页弹出键盘，等词库目录里出现 `.merged.unwritten`（`ls -a`，最多两分钟）；打 k e m i a o x i n g g a n g；打开词库页（最多等一分钟，行上的字在这次打开的重试做完后更新）；看词库目录；删掉那个目录（`adb shell rm -r <目录>/small.txt.gz.convert.tmp`，即腾出空间）；离开词库页再打开，等目录里出现 `small.txt.gz`（最多两分钟）；看词库页；打 k e m i a o x i n g g a n g。
- **预期**：腾出空间前：候选里没有「氪喵星港」，词库页 small 的行上写着「没转换成（手机空间不够？）：腾出空间后重新打开这一页」，不是「读不了」，目录里 `small.txt` 还在。腾出空间再开词库页后：目录里是 `small.txt.gz`，没有 `small.txt`；small 的行写着词数；候选里有「氪喵星港」。
- **JVM**：`DictionaryUatTest.aTextNotConvertedForSpaceIsKeptTillThereIsRoom`（写不出时列为没转换成（不是读不了），small.txt 留着、没有氪喵星港；腾出后重开页面转换成 small.txt.gz、有氪喵星港）；设备上不跑。

### WD-14u [P1] 新装后恢复 0.3.2 的备份：不开词库页，导入的词也回来
- **前提**：B0-设置，按 WD-11 把 `dict-words.txt` 并入基础词库；做一份带这个词库的 0.3.2 备份（这一版的备份是 `.youmobackup`，带校验，改不了）：复制真的 0.3.2 备份 `uat/fixtures/upgrade/v0.3.2/backup.zip`，往里加 `external/data/pinyin/dictionaries/dict-words.txt`（就是 `uat/fixtures/dict-words.txt`，0.3.2 的备份里导入的词库是这样存的），debug 包再用 `uat/gates/gates.py` 的 `retarget` 改成它的包名，存成 `youmo_032.zip` 放到"下载"；重置应用（README「重置」）。
- **操作**：**备份与恢复 → 从备份恢复** 选 `youmo_032.zip` 并确认；等应用重启；不打开设置里的词库页，直接回测试页弹出键盘，打 k e m i a o t a n g p u（没有就过几秒再打，最多一分钟）；然后看词库目录和词库页。
- **预期**：一分钟内 kemiaotangpu 的候选里有「氪喵糖铺」；词库目录里是 `dict-words.txt.gz` 和 `merged.ymd`，没有 `dict-words.txt`；词库页"基础词库"一节列出 dict-words，已开启，写着词数。
- **JVM**：`BackupUatTest.a032BackupOnAFreshInstallBringsItsDictionaryWithoutThePage`（0.3.2 样子的备份恢复到新装，不开词库页，启动后转换成 dict-words.txt.gz、有氪喵糖铺）；设备上不跑。

## 自定义短语

### WD-16 [P1] [共用] 多行短语
- **前提**：B0-设置，添加短语：输入码 `qm`，位置 1，短语两行「张三」「138 0000 0000」（数字和空格切到数字键盘 **123** 打）。
- **操作**：回测试页点「句子」框，打 q m，点空格。
- **预期**：框里是两行：「张三」换行「138 0000 0000」。
- **JVM**：`LexiconUatTest.aPhraseOfTwoLines`（:lib:ime-eval:uatTest，真数据）（qm 空格上屏两行）；设备上不跑。

### WD-18 [P0] 自定义短语：添加、不被学习挪动、编辑、删除
<!-- learning: U-66 -->
- **前提**：B0-设置。
- **操作**：**词库与短语 → 自定义短语**，点 **+**：输入码 `dz`，候选位置 1，短语「北京市海淀区」，保存；回测试页打 d z 看候选；选第二个候选 W，点 **。**；再点 d z 选 W，点 **。**；再点 d z。回去点这一行的文字（不是笔图标），在打开的编辑对话框里把短语改成「上海市」保存；回测试页打 dz 看候选；再回去点这一行，在对话框里点 **删除**；回测试页打 dz。
- **预期**：加好后打 dz 候选第一个是「北京市海淀区」；选过两次 W 后第一个仍是「北京市海淀区」，W 排在它后面的第一个（学到的只在短语以外排）；改后候选第一个是「上海市」；删除后打 dz 没有这条短语。
- **JVM**：`WordsUatTest.aCustomPhraseAddedNotMovedByLearningEditedDeleted`（:lib:ime-eval:uatTest，真数据：打字和词库这一半）、`WordsPagesUatTest.aCustomPhraseAddedEditedOnItsRowAndDeleted`（自定义短语页 + 加 DZ（存成 dz）、点行文字打开填好的编辑框改成上海市、框里的删除；每次离开页面存进短语文件并让引擎重读）；设备上不跑。导入、导出见 WD-37。

### WD-19 [P1] [共用] 自定义短语在每种键盘上都能打
- **前提**：B0-设置，在 **词库与短语 → 自定义短语** 里加输入码 `dz`、位置 1、短语「北京市海淀区」；拼音的键盘依次试九键、14 键、18 键，双拼（26 键、18 键、14 键、九键）、五笔和英文；英文的键盘也选成九键试一次。
- **操作**：回测试页，每个键盘上按 d z 所在的键：九键点 3 9，14 键点 DF ZX，拼音 18 键点 SD XC，双拼 26 键点 d z，18 键、九键双拼点 d、z 所在的键，五笔、英文点 d z；最后选「北京市海淀区」。
- **预期**：拼音的几种键盘上「北京市海淀区」都是第一个候选；五笔里它在 dz 自己的第一个字之后（第二个），英文里在打的 dz 之后（第二个），空格照旧上屏第一个；选它框里是「北京市海淀区」。关掉 dz 的短语后点地球键切到九键英文，点 3 9：候选栏只有 3 9 打得出的英文词（真词表里 3 9 开头的词很多，栏不会空），没有「北京市海淀区」，也不在词前多出一个单独的猜测词。
- **JVM**：`LexiconUatTest.aPhraseOnEveryKeyboard`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### WD-72 [P1] [共用] 乱序17 上按键上写的声母打自定义短语
- **前提**：B0-设置，**输入法 → 双拼** 方案选「乱序17」；在 **词库与短语 → 自定义短语** 里加 `dz`「地址」位置 1、`rq`「我的日期」位置 1、`zd`「字典」位置 1、`wd`「文档」位置 2。
- **操作**：回测试页，依次点 D Zh；⌫ 清掉后点 NR Q；清掉后点 WZ D；清掉后点 Sh J（打 sj）。
- **预期**：D Zh 第一个是「地址」；NR Q 第一个是「我的日期」；WZ D 前两个是「字典」「文档」；Sh J 不出自带的时间（双拼里没有自带的日期时间）。
- **JVM**：`EngineCasesUatTest.luan17TypesAPhrasesKeyByTheInitialsOnItsKeys`；设备上不跑。

### WD-35 [P1] 自定义短语的输入码存成小写，哪种键盘都打得出
- **前提**：B0-设置。
- **操作**：**词库与短语 → 自定义短语**，点 **+**：输入码打 `DZ`，候选位置 1，短语「北京市海淀区」，保存；离开再打开这一页看这一行；回测试页全键盘打 d z；再在 **输入法 → 拼音** 里把 **键盘** 选成「九键」，回测试页点 3 9。
- **预期**：列表里输入码显示 `dz`，不是 `DZ`；全键盘和九键上「北京市海淀区」都是第一个候选（docs/words.md「大写会存成小写」）。
- **JVM**：`WordsPagesUatTest.aCustomPhraseAddedEditedOnItsRowAndDeleted`（键入 `DZ` 存成 `dz`，组字中键入的大写字母变成小写、输入法的组字区间保住；列表的显示和重新打开这一页不在内）、`LexiconUatTest.aPhraseOnEveryKeyboard`（同 WD-19，结果记在 WD-19 下；:lib:ime-eval:uatTest，dz 在每种键盘上第一）；设备上不跑。

### WD-36 [P1] [共用] 码表里只有短语能打出的编码：点一下才上屏
- **前提**：B0-设置，添加五笔，在 **词库与短语 → 自定义短语** 里加输入码 `abb`、位置 1、短语「张三」（`abb` 换成五笔里没有任何字词以它开头的编码也行：`qm` 这类两码下面都有更长的码，短语排不到第一）。
- **操作**：回测试页切到五笔，打 a b b，点空格；再打 a b b，点 `,`；再打 a b b，点「张三」。
- **预期**：打 abb 时「张三」是第一个（也是唯一的）候选；空格、`,` 都不上屏它，编码清掉；点它才上屏「张三」（docs/words.md「码表里只有短语能打出的编码」）。
- **JVM**：`EngineCasesUatTest.aTablesCodeOnlyAPhraseHasTakesATap`；设备上不跑。

## 学到的东西：看、删、清

### WD-66 [P1] 码表里逐字学到的词列在「自动学到的词」里，能删能撤销
<!-- learning: U-28 U-80 -->
- **前提**：B0-五笔，照 TBL-11 第 1 步学到「李明」。
- **操作**：**设置 → 词库与短语 → 用户词库 → 自动学到的词**，点「李明」，看菜单；选删除，点提示条的 **撤销**。然后点右下角 **+**，看拼音框下面的说明。
- **预期**：「李明」和拼音学到的词列在一起（同一份词，拼音、码表都能打）；删除后能撤销，撤销后又在。加词框的拼音框下面写着「码表里也能打这个词，编码按组词规则自动算，不用填」。没有读音、只在一个码表里的旧词照旧写着「五笔 · 编码 · 最近用于 <日期>」，没有「编辑」。
- **JVM**：app `TableWordRowTest`（旧词的「五笔 · 编码」、日期、没有编辑）；设备上跑。

### WD-21 [P1] 用户词库的分页、次数和日子
<!-- learning: U-80 F2992 -->
- **前提**：B0，按 PY-34 让「汪小明」成为你的词，点 s h i，长按第五个候选选 **固定首位**，按 PY-29 屏蔽「是」；然后照 PY-34 的做法，把「鲸喵屿」（j i n g m i a o y u，一个字一个字选）选两次，让它在「汪小明」之后成为你的词。
- **操作**：打开 **词库与短语 → 用户词库**，看页顶和各页；在"自动学到的词"里点右上角菜单，勾 **最近学到的在前**。
- **预期**：页顶有 **用我的输入习惯** 和 **自动备份** 两个开关；有手动添加的词、自动学到的词、屏蔽的词、不再联想的搭配、固定的词这几页（导入的词在 **词库与短语 → 导入的词**）；「汪小明」显示次数 2 和今天的日子（只到天，没有几点几分）；固定的字在"固定的词"里，「是」在"屏蔽的词"里；勾上 **最近学到的在前** 后，最近成为你的词的排在上面：「鲸喵屿」在最上，「汪小明」紧跟其下。
- **JVM**：`WordsPagesUatTest.theUsersWordsListsCountsAndDays`（页顶两个开关、各页入口；次数 2 和只到天的日子；最近学到的在前；屏蔽的词）；设备上不跑。
- **iOS、鸿蒙**：列表、排序和每行写的都由共用的 `word_rows.rs` 定（Rust `the_latest_learned_first_where_asked_a_word_of_unknown_order_last`、`a_row_says_its_uses_the_day_and_a_tables_code`）；菜单在右上角；鸿蒙页上看 WD-128，iPhone 照操作手工看。

### WD-22 [P1] [共用] 固定的词一步取消
<!-- learning: U-80 U-83 -->
- **前提**：B0，点 s h i，长按第五个候选 C 选 **固定首位**。
- **操作**：打开"固定的词"，点 C，在确认框里点 **取消固定**；回测试页点 s h i。
- **预期**：C 不在列表里了；shi 的第一个是原来的第一个。
- **JVM**：`LexiconUatTest.aPinUndoneInOneStep`（:lib:ime-eval:uatTest，真数据）（固定的词列出 C，取消后 shi 第一是原来的）；设备上不跑。

### WD-70 [P1] 往后排的词：列出、取消；清掉最近、清空学到的留着，全部清空没了
- **前提**：B0，点 s h i，长按第一个候选 A 选 **往后排**。
- **操作**：打开 **用户词库**，看「往后排的词」一行；点进去看 A 这条，点 A，在确认框里点 **取消往后排**；回测试页点 s h i。再把 A 往后排一次，**清掉最近 → 最近 10 分钟**，读确认框，确认，点 s h i；**清空学到的**（不勾全部清空），点 s h i；**清空学到的** 勾上全部清空，点 s h i。
- **预期**：「固定的词」下面一行是「往后排的词」，写着 1 个；A 这条写着「在 shi 下排到第一页后面 · 全拼」；取消后列表空了，shi 第一个是 A。清掉最近的确认框「你自己做的不撤：」里「固定」后面紧跟着「往后排」。清掉最近、清空学到的以后 A 仍在第一页后面（往后排是你主动做的）；全部清空后 A 回到第一个。
- **JVM**：app `WordsPagesUatTest.aDemotedWordIsCountedListedAndTakenBack`（行的位置、条目写法、取消）；设备上不跑。

### WD-25 [P1] 清空学到的：不勾全部清空留下你的词，勾上回到刚装好
<!-- learning: U-86 D17 F3108 -->
- **前提**：B0，按 PY-54 在「他」后面连着选两次「点了」，按 PY-34 让「汪小明」成为你的词，点 s h i，长按第五个候选 C 选 **固定首位**，按 PY-29 屏蔽「是」；另外按 TBL-36 在五笔的 fghy 下屏蔽「寸」。
- **操作**：打开 **用户词库**，点 **清空学到的**，读确认框，不勾 **全部清空**，确认；回测试页打「他」，点 d l；点 ⌫ 删掉，点 **。**，点 w x m；点 ⌫，点 s h i。再打开 **用户词库**，点 **清空学到的**，勾 **全部清空**，读确认框，确认；回测试页点 w a n g x i a o m i n g；点 ⌫，点 s h i；切到五笔，点 f g h y。
- **预期**：不勾时确认框逐项写着清什么、留什么，写明表情和符号的「最近」一起清，自定义短语、常用词、快速输入不在这里清，这次安装存的自动备份一起删、清空以后不能"退回恢复前"；清空后「他 dl」第一个是没学过时的那个；wxm 里仍有「汪小明」（还是你的词，次数 0）；shi 的第一个仍是 C；候选里仍没有「是」。勾上后确认框写明"屏蔽的 2 个词会重新出现"（「是」和码表里的「寸」），并改为"回到刚装好，清掉：…"，固定、屏蔽、你的词都列在清掉里，"留下"只有自定义短语、常用词和快速输入；清空后「王小明」第一、候选里没有「汪小明」；shi 里有「是」，C 不再固定；fghy 下「寸」又出现了。
- **JVM**：`LexiconUatTest.clearingTheLearnedKeepsYourWordsUnlessAll`（:lib:ime-eval:uatTest，真数据）（不勾：他 dl 第一和没学过时一样、wxm 有汪小明、shi 第一仍 C、没有是；勾上：王小明第一、没有汪小明、是回来、fghy 有寸（确认框文字是界面））；勾上时词表里这一版读不懂的行（以后的版本写的）也删掉、不在下一版里回来见 Rust `a_clear_of_everything_empties_the_lists_of_the_lines_this_build_does_not_read`（只有后来的版本写的文件才看得到，设备上造不出），这次没读出来的词表文件也删掉、下次启动不回来见 Rust `a_clear_deletes_a_list_that_did_not_read_or_says_it_could_not`；设备上不跑。
- **Rust**：`a_clear_deletes_the_voice_list_that_did_not_read_or_says_it_could_not`（语音总是这样写的词表读不出来时，**全部清空** 也删掉它；删不掉就说）。
- **鸿蒙**：设备上手工照做「不勾全部清空」那一半（设置 → 用户词库 → **清空学到的**），确认框写的见 Settings.test.ets：清空后学到的（他 dl 的「点了」）没了，汪小明还在；之前恢复过备份的，**学习备份** 里「退回恢复前」变灰。**学习备份** 里点了恢复、还没打开键盘就清空的，确认框说明「清空后不再做」，清空以后不再恢复。

### WD-30 [P1] 搜索、多选删除、点"撤销"就回来
<!-- learning: U-80 -->
- **前提**：B0-设置，在用户词库里手动加「澜境花园」（lan jing hua yuan）和「幽默」（拼音留空）。
- **操作**：打开 **用户词库 → 手动添加的词**，记下词数；搜 `lan`；再搜「幽」；清空搜索框，长按「澜境花园」再点「幽默」选中两个，点删除，读确认框，确认；马上点底部提示里的 **撤销**；回测试页点 l a n j i n g h u a y u a n。
- **预期**：搜 lan 只剩「澜境花园」；搜「幽」只剩「幽默」；确认框写着要删 2 个；删后列表空了（词数 0），底部提示"已删掉 2 个 · 撤销"；撤销后两个词都回来，词数和删之前一样；lanjinghuayuan 第一个是「澜境花园」。
- **JVM**：`WordsPagesUatTest.searchDeleteSeveralAndTakeThemBack`（搜 lan、搜幽、长按多选、确认框写 2 个、删后列表空、提示带撤销、撤销后回来。lanjinghuayuan 打出它是引擎的事）；设备上不跑。
- **iOS**：右上角 **选择** 再点几个，**删除** 在底部：`ios/tools/sim-test.sh` 的 testWordsPickedDeletedTakenBackAndEdited。
- **鸿蒙**：长按多选，删除和 **全选** 在右上角，底下一条「已删掉 2 个 · 撤销」；页上看 WD-128。删除和撤销在键盘下次打开时才写进学习记录，两样都还没做就互相抵消（Words.test.ets `aRemovalNotYetDoneIsTakenBackWithNothingAskedOfTheEngine`）。

### WD-33 [P2] [共用] 前面的词组文字已在前面时，后面的词组位置不前移
- **前提**：B0-设置，在 **自定义短语** 里加 `nihao` → 你好（位置 2）和 `nihao` → 您好呀（位置 3）。
- **操作**：回测试页点 n i h a o。
- **预期**：「你好」只出现一次；「您好呀」是第三个候选。
- **JVM**：`LexiconUatTest.aPhraseAlreadyBeforeDoesNotMoveTheNextUp`（:lib:ime-eval:uatTest，真数据）（你好只出现一次，您好呀第三）；设备上不跑。

### WD-37 [P1] 自定义短语的导入和导出
- **前提**：B0-设置；已有自定义短语 `dz` →「北京市海淀区」（同 WD-18）；把 `uat/fixtures/phrases.txt`（`dz,1=北京市海淀区`、`sh,1=上海`）推到 `/sdcard/Download/`。
- **操作**：**词库与短语 → 自定义短语**，等 **+** 出现，右上角 ⋮ → **导入**，在下载里选 phrases.txt；返回，再进这一页看列表；回测试页打 s h；再回这一页 ⋮ → **导出**，在下载里保存；取回导出的文件看内容。
- **预期**：导入后列表里「北京市海淀区」只有一条（已有的不重复加），多了 sh →「上海」，页底只有一个提示条「导入了 1 条短语」带 **撤销**（不另弹「已添加 1 个项目」，也没有另一条 toast；脚本截图留给人看）；点 **撤销** 只少了 sh，「北京市海淀区」还在，再导入一次照常加上 sh；离开再回来两条都在；sh 第一候选是「上海」；下载里多出一个导出的文件（同名的已有时存成「… (1).txt」），里面有 `dz,1=北京市海淀区` 和 `sh,1=上海` 两行。（导入最多加到 5000 条，见 WD-37a。）
- **JVM**：`WordsPagesUatTest.nothingIsAddedToTheCustomPhrasesBeforeTheirFileIsRead`（短语文件读完前没有 +、导入导出不可用；读完前送达的导入、导出等读完再做：导入不重复、离开页面时存下，导出不是空文件；这一状态手上看不到，只在 JVM 上断言）、`ListPagesReadUatTest.anImportSaysItsCountOnTheUndoBarThatTakesBackOnlyIt`（提示条是「导入了 1 条短语」带撤销，没有「已添加」、没有 toast；撤销只删 sh；什么都没导入时照旧弹 toast）；设备上照跑：文件选择器、导入导出的真实文件只在设备上有。

### WD-37a [P2] 自定义短语导入最多加到 5000 条，手动加不受限
- **前提**：B0-设置；自定义短语已有 4999 条（JVM 上直接写进短语文件；设备上造不出这么多，不跑）。
- **操作**：**词库与短语 → 自定义短语** ⋮ → **导入** 一个有 3 条新短语的文件；再点 **+** 手动加一条。
- **预期**：导入只加 1 条，列表到 5000 条，页底提示条「导入了 1 条短语；另有 2 条没导入：导入最多加到 5000 条」带 **撤销**（整句显示得下，停留比普通提示条长）；手动加的照常加上（这个上限只管导入）。以前就超过 5000 条的列表不删，再导入什么都不加：这时没有提示条，「导入了 0 条短语；另有 N 条没导入：…」弹成 toast。
- **JVM**：`WordsPagesUatTest.anImportFillsTheCustomPhrasesToTheirLimitAndSaysTheRest`（已有 4999 条再导入 3 条：加 1 条，提示条写另 2 条没导入；满 5000 条后用 **+** 对话框再加一条，列表是 5001 条）；设备上不跑。

### WD-65 [P0] 打开自定义短语、常用词页不提示「已添加」，已有的不会被撤销删掉
- **前提**：B0-设置；已有自定义短语 `bj` →「北京」，常用词「米字旁 → 米、糸」「木字旁 → 木」。
- **操作**：进 **词库与短语 → 自定义短语**，等列表出来；点 **+** 加 `sh` →「上海」；返回。进 **常用词**，等列表出来；⋮ → **导入** 一个只有「你好 → 您好」的文件，确认框点确定；返回再进这两页。
- **预期**：打开两页时底部都不弹「已添加 N 个项目 / 撤销」（0.6.0 和 0.6.1 测试版会弹，点撤销就把已有的短语、常用词全删了，离开页面时存成空的）；手动加短语照常提示「已添加 sh,1=上海」；导入常用词后列表是三条，底部写「新增 1 个，更新 0 个」，那里的 **撤销** 只退掉这次导入（0.6.x 的「已添加 3 个项目」连导入前就有的两条也删）；回来两页的条目都在。
- **JVM**：`ListPagesReadUatTest.openingTheCustomPhrasesOffersNoUndoOfThePhrasesRead`（打开不弹，手动加照常提示，存下两条）、`ListPagesReadUatTest.anImportOfCommonWordsIsUndoneAloneAndOpeningOffersNoUndo`（打开不弹，导入的撤销只退掉导入，存下三条）；设备上不跑。

### WD-38 [P1] 带拼音的 GBK 词库里夹着几行只写词的，照样能导入
- **前提**：无（JVM）。
- **操作**：导入 GB18030 编码、约 100 行带拼音外加 1 行推不出拼音的只写词的文件。
- **预期**：不因字和读音对不上被拒绝；标题下写"GBK 编码"和"1 个词推不出拼音（并入基础词库时跳过）"。只写词的行多于带拼音的行时才按读音核对（Big5 当 GBK 读的那种仍拒绝，见 WD-14p）。
- **JVM**：Rust `a_few_words_alone_in_a_gbk_file_with_pinyin_refuse_nothing`；设备上不跑。

### WD-39 [P0] 常用词：全拼、首字母、前 3 个字都排第一
- **前提**：B0-设置；**词库与短语 → 常用词**，右上角 ⋮ → **导入**，选 `uat/fixtures/common-words.txt`（推到 `/sdcard/Download/`；「米字旁 → 米、糸」「中华人民共和国 → 中国」），确认框点确定。
- **操作**：在「普通文本」框依次打 mizipang、mzp、zhonghuaren，每次看候选栏，再清掉打 mzp 点空格。
- **预期**：mizipang、mzp 时候选前两个是「米」「糸」，mizipang 时后面照常有「米字旁」（词库里没有这个词，mzp 本来就打不出它）；zhonghuaren 时第一个是「中国」；最后框里是「米」。
- **JVM**：`LexiconUatTest.aCommonWordsReplacementsFirstByItsPinyinInitialsAndFirstThree`（:lib:ime-eval:uatTest，真数据）、`CommonWordsPageUatTest.aCommonWordAddedImportedAndExported`（+ 添加时拼音留空自动填、替换项一行一个、列表里写着打法）、`CommonWordsPageUatTest.aCommonWordEditedSwipedOffAndBackAndAllDeleted`（改、重名和带空格被拒、左滑删再撤销、全部删除；两个字的首字母写着只在全拼 26 键）、`CommonWordsPageUatTest.whatTheKeyboardDeletedStaysDeletedThroughThePagesEdits`（键盘删的替换项，页面再改也不会加回来）；设备上照跑：导入走真的文件选择器，候选看真引擎。

### WD-40 [P1] [共用] 常用词：九键、14 键、双拼
- **前提**：同 WD-39；双拼方案自然码。
- **操作**：九键打 6 9 7；14 键按 m、z、p 所在的键；双拼 26 键打 m i z i p h。
- **预期**：三种键盘上候选第一个都是「米」。
- **JVM**：`LexiconUatTest.aCommonWordOnTheNineAnd14KeysAndInShuangpin`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### WD-41 [P1] [共用] 常用词：几条键相同、部分输入不出、固定压不过
- **前提**：常用词只有「米字旁 → 米」「木字旁 → 木」；打 mzp，长按第三个候选选 **固定首位**。
- **操作**：打 mzp；再打 mizipan。
- **预期**：mzp 时前面是「米」「木」，固定的词排第三；mizipan 时前面没有「米」「木」。
- **JVM**：`LexiconUatTest.commonWordsOfOneKeyBeforeAPinNoneForAPart`（:lib:ime-eval:uatTest，真数据）；设备上不跑。

### WD-42 [P2] 常用词：导入导出 txt、借手机时不出
- **前提**：B0-设置；把 `uat/fixtures/common-words-mixed.txt`（一行空格分隔的「木字旁 木」、一行带 [拼音] 的「中华人民共和国」、一行没有替换项的「米字旁」）推到 `/sdcard/Download/`。
- **操作**：**词库与短语 → 常用词** ⋮ → **导入**，选它，读确认框，确定；⋮ → **导出**，在下载里保存，取回看内容；工具栏 ⋯ → **不用我的输入习惯**，打 mzp。
- **预期**：确认框写着"新增 2 个，更新 0 个，跳过 1 行"，下面写着第 4 行「米字旁[mi'zi'pang]」没有替换项；列表里有「木字旁 → 木」「中华人民共和国 → 中国」；导出的文件第一行是 `# youmo-common-words 1`，每行用 Tab 分隔；借手机时打 mzp 前面没有「木」。
- **JVM**：`CommonWordsPageUatTest.aCommonWordAddedImportedAndExported`（确认框的数字和原因、导出的内容）、`CommonWordsPageUatTest.anExportKeepsTheLinesNotRead`（手机上的文件里页面读不出的行（没写 `[拼音]` 的「米字旁<Tab>米」）导出时原样带上；页面上造不出这种行，设备上不跑这一项）、`CommonWordsPageUatTest.anImportConfirmedAfterTheKeyboardDeletedKeepsTheDeletion`（键盘上删了一个替换项后，再确认导入，删除仍在）；借手机时不出由 Rust `common_words_lead_their_word_in_pinyin_and_are_off_with_the_habits` 查；设备上跑导入导出（真的文件选择器），借手机那半不跑。

### WD-43 [P1] 常用词：在候选上长按「从常用词中删除」
- **前提**：同 WD-39（导入了「米字旁 → 米、糸」）。
- **操作**：打 mzp，长按候选「糸」，选 **从常用词中删除**；清掉再打 mzp；到 **词库与短语 → 常用词** 看「米字旁」那行，点开它把替换项「米」改成「米 粒」再存（只是随便改一下），回测试页打 mzp。
- **预期**：「糸」的长按菜单里有 **从常用词中删除**，选后提示「已从常用词中删除「糸」」；再打 mzp 时前面只有「米」，没有「糸」；常用词页那行是「米字旁 → 米」；页上改过、存过以后「糸」也没有回来。
- **JVM**：`CommonWordsPageUatTest.whatTheKeyboardDeletedStaysDeletedThroughThePagesEdits`（键盘删掉的替换项页上照删、页上再改不放回）、ime-core `LearningMenuTest.theDeleteIsNamedByWhatTheWordIs`（菜单项「从常用词中删除」）；长按菜单和提示在设备上手工看。
- **iOS、鸿蒙**：一样，自定义短语上是 **从自定义短语中删除**；密码框里不出菜单。App 的页面开着时键盘删了一个，在页面上再改别的，提示「刚在别处改过，再改一次」，不放回去。iPhone 没开「允许完全访问」时，点了只说「没开「允许完全访问」，键盘改不了自定义短语和常用词：在 App 里删」，词还在。
- **共用**：Rust `a_phrase_and_a_common_word_are_deleted_from_the_held_candidate`、`no_line_takes_a_phrase_out_in_a_field_that_keeps_nothing`、`what_the_keyboard_deletes_goes_from_the_file_as_the_page_left_it_since`、`a_page_does_not_write_over_what_the_keyboard_deleted_since`、`with_no_file_yet_what_was_read_elsewhere_is_kept_whole`、`a_built_in_date_is_turned_off_in_a_file_that_was_not_there`（从没在 App 里存过短语时，先删自带的日期时间）。
- **鸿蒙**：harness `CommonHarness/aHeldPhraseOrCommonWordIsDeletedFromItsList`、`CommonHarness/aBuiltInDateDeletedFirstStaysDeletedAndTheAppSavesOverIt`；单测 `a_built_in_phrase_deleted_before_the_app_saved_any_is_read_and_saved_over`、`phrases_of_the_old_key_the_keyboard_deleted_from_are_not_moved_back`、`a_list_the_keyboard_deleted_from_is_read_again_in_the_app_and_the_keyboard`、`a_list_written_over_as_its_page_read_it_or_not_at_all`。
- **iOS**：PanelsHarnessTests.testAHeldPhraseOrCommonWordIsDeletedFromItsList、FullAccessHarnessTests.testAListIsNotChangedWithoutFullAccess。

### WD-44 [P1] 常用词：几个词在同一个打法下给同一个替换项，删一次都去掉
- **前提**：B0-设置；在 **词库与短语 → 常用词** 页加两行「木字旁 → 木、米」「米字旁 → 米、糸」（都打 mzp），常用词只有这两行。
- **操作**：打 mzp，长按候选「米」，选 **从常用词中删除**；清掉再打 mzp；到 **词库与短语 → 常用词** 看这两行。
- **预期**：再打 mzp 时前面是「木」「糸」，没有「米」；页上是「木字旁 → 木」「米字旁 → 糸」。
- **JVM**：Rust `a_replacement_two_words_give_is_taken_off_both`（数据层：删一次两个词上都去掉）；设备上不跑。

### WD-45 [P1] 常用词：替换项可以是词本身
- **前提**：B0-设置。
- **操作**：**词库与短语 → 常用词**，点 **+**，词写「你好」，拼音留空，替换项写两行「你好」「您好」，保存。回「普通文本」框打 nihao，看候选栏，点空格。
- **预期**：保存不报错，列表里有「你好 → 你好、您好」。打 nihao 时候选前两个是「你好」「您好」，「你好」只出现一次；点空格框里是「你好」。
- **JVM**：Rust `the_word_itself_as_a_replacement_goes_first_and_only_there`（排在第一，只出现一次，上屏不另学）、Rust `replacements_are_kept_once_nine_at_most_the_word_itself_too`（词本身算替换项，重复的只留一个，最多九个）；设备上不跑。

### WD-46 [P1] 学到的词存不下时，用户词库页和 ⋯ 面板顶上都说一声，存得下了就不说
- **前提**：B0-设置；学习记录写不进存储（模拟器上 `adb root` 后用大文件把 `/data` 填满，见 PR-50 的做法：之后的写都失败，截回和重新打开文件仍成功），打几个字让它写一次。
- **操作**：打开 **词库与短语 → 用户词库** 看页顶；回测试页点工具栏 **⋯** 看面板最上面。删掉大文件，打几个字（让它再写一次），再看这两处，不重启键盘。
- **预期**：存不下时，用户词库页顶第一行和 ⋯ 面板最上面一行都是「学到的词现在没在保存：只记在内存里……」；面板下面的按钮照旧。删掉大文件后下一次写成功，两处都没有这一行，不用重启；存得下以后在用户词库里 **清空学到的** 成功（把学习记录整个重写），这一行同样消失；存不下那会儿打的字和做的事，删掉大文件后再打字时一起补写进去（重启键盘后还在）；没腾出空间时清掉最近一段时间，忘掉的只有这段时间学到的，那会儿做的固定还在。学习记录文件这次没打开时，**清掉最近** 和 **清空学到的** 都提示「没清掉：学习记录现在改不了，重启键盘后再清」，什么都没清（自动备份和「退回恢复前」那份也都还在）；出路是重启键盘（在系统设置的应用信息里强行停止，或重启手机）后再清。这时（或这次学习记录根本没打开）从备份恢复、退回恢复前没做成，同样提示「没做成：学习记录现在改不了，重启键盘后再试」。长按 **删除** 删的词（连同一起删掉的、显示一样的词）没写进学习记录时（存储满），点候选栏上方小条里的 **撤销** 照常撤回，和平常撤销一样，别的没写下的（那会儿学到的词、删词以后又打的字）也不丢。长按 **删除** 时按的那个没删成，提示「候选已经变了，没做」（不带撤销），一起删掉的显示一样的词当场放回。固定首位、不再联想、屏蔽的撤销存不下时也照常撤回；这次学习记录根本没打开（只在内存里学）时，撤销删词也说「已经撤销不了了」，词仍删着；删除已经写进学习记录、撤销时重写学习记录没成（重写时存储满）时，小条换成「没撤销成：学到的词现在存不下」，不再带 **撤销** 按钮，不提再试或重启；用户词库页里删词后点底部提示的 **撤销** 没写成时，也提示这一句，撤销不了时同样提示「已经撤销不了了」。只是存储满（像这里填满 `/data`：学习记录还开着，只是写不下）时没清掉、没做成，提示的是「没清掉，再试一次」「没做成，再试一次」（清除、恢复、退回），不说重启：重启没用，清出空间后不重启再试就行；学到的词照常在保存、别的原因没清掉、没做成时也是这两句。存一份备份不重写学习记录，但要读得出学习记录和词表：没做成时，这次学习记录没打开或词表没读出来（只有重启后才重读）提示先重启，其余是「没做成，再试一次」；词表没读出来时恢复、退回没做成也提示先重启。（这几句提示和撤销只由下面 JVM 行的 `LearningClearedTest`、`CandidateMenuUatTest`、`WordsPagesUatTest` 和 Rust 的 `an_act_with_an_opposite_is_taken_back_whatever_is_unwritten`、`a_record_whose_file_did_not_open_takes_no_rewrite_and_no_act_back`、`a_rewrite_of_a_log_not_opened_again_behind_its_compaction_throws_and_writes_nothing` 查，步骤里不做：满盘时撤销的重写成不成要看还剩多少空间，设备上定不准。学习记录连打开都打不开时，这一行留到键盘重启：之后的重试在以后的版本里做。）
- 在词库页里删词、撤掉导入的一批、取消固定，这一次没写进存储时不做，词（那一批）仍在列表里，提示「没改成：现在存不下，清出一些存储空间后再试」，每次一条；这样重启后也不会又冒出来。导入的词没写下时这次不导入：「导入完成：导入 0 个词……」下面写着「没改成：现在存不下……」，腾出空间后再导入一次就行；自己导出的词表里学过的词写下多少算多少，下面也是这一句；手动加的词、屏蔽的词没写下时下面写「学到的词暂时无法保存……」。撤掉一批后点 **撤销** 没写下时也说「没改成：现在存不下……」，那一批仍不在。从备份恢复、退回恢复前没全写下时提示「没全存下：清出一些存储空间后再试一次」，再试还是退回到第一次恢复之前；要不要说这句只看引擎答的 `pending`（引擎下一次再试也按它）。之后打了字并且都写下了，那次恢复就算做完：再恢复同一份时另存一份现在的，退回只退这一次；打过字但还没写下时也另存（同一分钟内打的字分不出来）。前一次恢复没全写下、也没打字时恢复另一份备份：另存一份现在的，**退回恢复前** 只退这一次恢复（不退到前一次之前）。**退回恢复前** 的确认框写出那份是什么时候存的。这一次都写下了就不提示，以前有没写下的也一样。词库页 **编辑** 一个词没写下时不改：列表里还是原来那个词，提示「没改成：现在存不下……」。删词后点 **撤销** 没写下时说「没撤销成」，词仍不在，底下再给一次 **撤销**，腾出空间再点就回来。这次学习记录没打开、或停写了（清空间没用，只有重启才好）时，删词、撤掉一批、取消固定没做成提示「没改成：学习记录现在改不了，重启键盘后再试」。
- **JVM**：`KeptWordsTest.aPagesRefusedChangeIsToldOnceEachTimeAndNoOtherIs`（这次没写下的每次说一条，引擎自己的那条不另说；这次都写下了不说；记录既不收写也不能重写时说先重启，只在内存里的照旧）、`KeptWordsTest.anEditSaysWhatTheEngineAnswers`（编辑没写下：说没改成，旧词还在，Rust `an_edit_the_disk_refuses_leaves_the_word_as_it_was`）、`LearningBackupsFragmentTest.goingBackSaysWhenTheCopyIsFrom`（退回的确认框写那份的时间，读不出时用原来那句）、Rust `learn_backup_parity.rs` 的 `a_restore_not_all_saved_keeps_its_first_copy_only_till_typed_or_saved`（打过字或之后写下了，再试另存一份；`pending` 和退回那份的时间）、typist `a_restore_finished_by_a_later_write_is_not_the_next_ones_first_try`（之后写下了，再恢复同一份后退回，手加的词和学到的都在）、`learn_backup_parity.rs` 的 `another_restore_after_one_not_all_saved_copies_anew`（前一次没全写下、没打字时恢复另一份：另存一份，退回只退这一次）、Rust `whatever_the_disk_does_the_file_and_what_it_lacks_are_the_history`（存储随便拒收、卡住、写一半、进程被杀，文件加上没写下的始终是全部学过的）、`an_act_with_an_opposite_is_taken_back_whatever_is_unwritten`（固定、不再联想照常撤回）、`a_record_whose_file_did_not_open_takes_no_rewrite_and_no_act_back`（记录停写时清不掉、撤不回）、Rust `learning_ops.rs` 的 `kept::a_removal_the_record_refuses_is_taken_back_whole`（列表收下、学习记录拒收的删除整个撤回，答没改成）、`kept::a_list_refused_keeps_the_word_counted_once_and_written_once_it_can_be`（列表拒收时词仍按一次计，存得下以后写一次）、`StatusAreaNotSavingTest.thePanelSaysLearningIsNotSavedOnlyWhileItIsNot`（saving 为 false 时面板有这一行，为 true 时没有）、`StatusAreaNotSavingTest.thePanelAsksOnlyWhetherLearningSavesNotTheOverview`（面板只问 `LearningOp.Saving`，不等整份 `Overview`）、`UserWordsNotSavingTest.thePageSaysLearningIsNotSavedOnlyWhileItIsNot`（用户词库页顶第一行同样）、Rust `a_store_whose_writes_keep_failing_is_not_writing_until_one_is_written`（同上，存储这一层）、Rust `a_store_a_write_was_refused_is_writing_again_once_the_log_is_written_whole`（拒过写以后整个文件重写或压缩成功一次就回到在保存）、Rust `a_compaction_put_in_place_after_a_write_refused_is_writing_only_if_written_since`（拒过写以后压缩换上，只有之后真写下过才回到在保存）、app `LearningClearedTest.aFailedClearSaysToRestartOnlyWhenTheRecordTakesNoRewrite`（清除失败时记录停写，提示「没清掉：学习记录现在改不了，重启键盘后再清」；存储满、在保存或问不到时提示「没清掉，再试一次」）、`LearningClearedTest.aBackupActThatFailedSaysToRestartOnlyIfItRewritesTheRecord`（恢复、退回没做成时只在记录停写时提示先重启，存储满、在保存、问不到时「没做成，再试一次」；存一份备份等不重写记录的没做成一律「没做成，再试一次」）、`CandidateMenuUatTest.anUndoThatFailedSaysWhatToDo`（撤销小条：引擎答没撤销成时说「没撤销成：学到的词现在存不下」、不带 **撤销**、不去问记录在不在保存，撤销不了时说「已经撤销不了了」）、`WordsPagesUatTest.anUndoOfARemovalNotTakenBackSaysWhy`（用户词库页删词后撤销，引擎答没撤销成时提示「没撤销成：学到的词现在存不下」，答撤销不了时提示「已经撤销不了了」）、Rust `a_rewrite_of_a_log_not_opened_again_behind_its_compaction_throws_and_writes_nothing`（换上压缩后记录没能重开时，清除报失败，什么都不写）；设备上不跑。

### WD-47 [P1] 学习记录有一部分读不出来：提示一次，读得出的照常；另存的副本清空时删掉
- **前提**：B0-设置；在「普通文本」框打 n i h a o 空格（「你好」），再按 PY-34 让「汪小明」成为你的词。强行停止应用，弄坏 `files/engine/learn.log` 里「你好」那条记录的正文（`adb root` 后先 `adb shell grep -abo 你好 /data/data/<包名>/files/engine/learn.log` 找到第一处的偏移 N，再 `adb shell "printf '\\377' | dd of=/data/data/<包名>/files/engine/learn.log bs=1 seek=N conv=notrunc"` 改掉那一个字节）：改的是记录里的字，坏的是记录的长度时也一样，只是手工不好找；再在同一目录放一个 `learn.log.unreadable.x`（名字像但不是副本）。
- **操作**：回测试页点「普通文本」框弹出键盘，看提示；点 w x m；强行停止再弹出一次键盘；看 `files/engine/` 里的文件。再打开 **用户词库**，点 **清空学到的**（不勾 **全部清空**），确认；再看 `files/engine/`。
- **预期**：第一次弹出键盘时提示「学习记录有读不出来的内容……」一次（停 2 秒，不因打字收起）；坏的那条前后读得出的照常（坏的是「你好」那条，后面「汪小明」的记录照读：wxm 里仍有「汪小明」）；`files/engine/` 里有 `learn.log.unreadable`（原文件整份另存）；第二次弹出不再提示，也没有多出 `learn.log.unreadable.1`。清空以后 `learn.log.unreadable` 不在了，`learn.log.unreadable.x` 还在。勾 **全部清空**、清掉最近也一样删副本（这一句由 Rust `a_clear_takes_the_copies_of_the_record_kept_aside` 查，步骤里不做）。
- **JVM**：Rust `records_garbled_mid_log_are_dropped_and_the_rest_read_on`（中间坏的记录跳过、其余照读、原文件另存，坏的是长度也一样）、Rust `a_clear_takes_the_copies_of_the_record_kept_aside`（清空时删掉另存的副本）、Rust `a_log_that_is_not_one_this_reads_is_kept_aside_and_said_so`（整份读不出时另存并报 KeptAside）、`EngineBridgeTest$Made.aLearningRecordThatDoesNotReadIsSaidKeptAside`（读不出的学习记录另存、在键盘上说一次）、`EngineBridgeTest$Made.whatTheEngineCouldNotReadOrWriteIsSaidInItsOwnWords`（KeptAside 说 `learning_kept_aside`，每个进程一次）；设备上不跑。
- **iOS**：键盘上说的是「学到的词有一部分读不出来了，可在 App 的「学习备份」里恢复」；坏了以后先打开的是 App 的词库页、学习备份或备份与恢复，就在那一页顶上说；在那一页恢复学习备份（或 **清空学到的**）后这句马上不见，再进来也没有。键盘上还没说出来键盘就没了的，下次弹出键盘再说。`ios/tools/sim-test.sh unit` 的 harness 测试 testLearningSetAsideIsSaidOnce、testLearningSetAsideIsSaidByTheNextProcess（提示说出来之前键盘进程没了，下一个进程说）、testLearningSetAsideWaitsForABrokenPacksNotice（StoreNoticeHarnessTests；后一条是导入的文字包也打不开时，先说文字包，这一句下一个输入框说）、单测 PackImportTests `testLearningSetAsideIsToldOnThePages`。
- **自动**：鸿蒙 `harness/Typing.test.ets` 的 `learningSetAsideIsSaidThoughItsEngineIsClosedFirst`。

### WD-48 [P1] 手动加的词、屏蔽的词、常用词、自定义短语存不下：各自提示一次，这次只在内存里
- **前提**：B0-设置；先按 WD-39 导入常用词（「米字旁 → 米、糸」：导入要写常用词文件，放在下面改权限之前），回测试页打几个字（让学习记录 `files/engine/learn.log` 先建好）。学习记录要是 B0 刚重置后新建的、只有这几个字，整条在同一天里做完（不跨午夜）：目录写不进新文件时，学习记录要新建文件的事（重新打开时把前一天的记录压缩成 `learn.log.….compacting`、读坏了另存 `.unreadable`）都会失败并提示学到的词没存下，用掉下面要看的那一次提示。强行停止应用，以 root 让放词表和常用词的两个目录写不进新文件（模拟器上 `adb root` 后 `adb shell stat -c %a <目录>` 记下原来的权限，再 `adb shell chmod 500 /data/data/<包名>/files/engine /data/data/<包名>/files/host-data/pinyin`）：手动加的词、屏蔽的词、常用词都是整份写成新文件再改名，写不进；学习记录只往已有的 `learn.log` 后面追加，照常写下。不要填满 `/data`（WD-46 那样）：那样学习记录也写不进，它没存下的提示和加词、屏蔽没存下的是同一句、每个进程只说一次，在加词对话框里打字时就用掉了，这一条就看不出加词、屏蔽有没有报。中途停下不做了也要先把两个目录的权限改回原来的（或卸载重装）：不改回，之后的用例都存不下词，B0 的重置也删不掉这两个目录里的文件。
- **操作**：在 **用户词库 → 手动添加的词** 里加「鲸喵屿」（j i n g m i a o y u）；回测试页切到英文打 hello，长按候选「hello」选 **不再提示**；看提示；回拼音打 j i n g m i a o y u，看第一个候选，点 ⌫ 清掉。再按 WD-43 打 mzp，长按候选「糸」选 **从常用词中删除**，看提示。把两个目录的权限改回原来的，不重启，再打 zhonghuaren，长按候选「中国」选 **从常用词中删除**，看提示。最后强行停止，打开 **用户词库 → 手动添加的词**，再看 **词库与短语 → 常用词**。
- **预期**：加词、屏蔽没存下时键盘上提示「学到的词暂时无法保存：只记在内存里……」一次（再失败不再提示）；这次打 jingmiaoyu 第一个是「鲸喵屿」；删常用词没存下时另提示「自定义短语或常用词的改动没能保存：只记在内存里……」一次（在键盘上固定、删自定义短语也是这一句），不占用上面那一条；改回权限后删「中国」只提示「已从常用词中删除「中国」」（同删「糸」时一样），没有别的提示（「没能保存」那一句每个进程只说一次，这里没提示证明不了存下了：存没存下看强行停止以后的常用词页）；强行停止以后 **手动添加的词** 里没有「鲸喵屿」（没存下），常用词里只剩「米字旁 → 米」、没有「中华人民共和国」：先删的「糸」没存下，后一次删「中国」时连它一起存下了（只存后一次的话「米字旁」那行还是「米、糸」）。
- **JVM**：`EngineBridgeTest$Made.whatTheEngineCouldNotReadOrWriteIsSaidInItsOwnWords`（Unsaved 在键盘上说 `learning_unkept`，每个进程一次）、`EngineBridgeTest$Made.aPhraseOrCommonWordNotSavedIsSaidOnceInItsOwnWordsNotAsLearning`（常用词、自定义短语没存下说 `user_lists_unkept`，不说学到的词）、`EngineBridgeTest.aKeyboardChangeNotSavedIsSavedWithTheNext`（键盘上改自定义短语没存下，下一次改存下时连它一起存）、`EngineBridgeTest.aCommonWordsChangeNotSavedIsSavedWithTheNext`（常用词同样）；设备上不跑。

### WD-49 [P2] 在别的应用里「用幽默输入法打开」词库文件
- **前提**：B0-设置；`dict-words.txt`（fixtures 里的）已放到"下载"目录。
- **操作**：在系统「文件」应用里从设备存储进 `Download`（侧栏里以手机型号或「内部存储」命名的那一项，没有时在 ⋮ 里点 **显示内部存储**；不要从侧栏的「下载」进：那里给应用的地址是 `…/document/msf:NN`，不带文件名，打开方式里没有本应用），长按 `dict-words.txt` → 打开方式 → 幽默输入法；看对话框，点确定，按 WD-11 选"基础词库"导入。
- **预期**：弹出「您想导入这个词库吗？」，确定后进词库页导入，和在词库页里选文件一样；列表里多出 `dict-words`。
- **JVM**：`MainActivityTest.aFileIntoTheAppsOwnDirectoriesIsNotOpenedFromOutside`（`content://`、下载里的文件能打开，应用自己目录里的不打开）；打开方式只认地址以 `.dict`、`.scel`、`.txt`、`.fxlb` 结尾的文件（`AndroidManifest.xml` 的 VIEW 过滤器），Rime 的 `.dict.yaml` 不在其中，在词库页里导入（WD-14e）；「打开方式」是系统界面，在真机或模拟器上手工跑。

### WD-58 [P1] 语音输入页的「改错后问要不要记住」
- **前提**：B0-语音。
- **操作**：打开 **语音输入**，看「写出来的字」组的最后一行；关掉，回测试页照 VO-41 改一次；再打开。
- **预期**：开关默认开，说明写着只有点「记住」才加词；关掉后不问、不加词、开发者页的计数不变；再打开照常问。**用户词库** 页顶只剩两个开关，没有这一行。
- **JVM**：`VoiceAskUatTest.theSwitchOffAsksNothing`（关掉时不把语音的字交给引擎跟着看、不提示、不计数）、`VoiceSettingsFragmentTest.inChineseTheRowsAndGroupsInOrder`（写出来的字组的最后一行）、`SettingsUatTest.pagesFromTopToBottom`、`WordsPagesUatTest.theUsersWordsListsCountsAndDays`（页顶两个开关）；设备上不跑。

### WD-59 [P1] 点「记住」加的词在手动添加的词里，撤销后不在
- **前提**：B0-语音。
- **操作**：照 VO-41 改出「徐婧」点 **记住**，打开 **用户词库 → 手动添加的词**；回去照样改一次，点 **记住** 后点 **撤销**，再看。
- **预期**：点了以后手动添加的词里有「徐婧」（拼音 xu jing），和自己在这页加的一样，可以在这里删；撤销后不在，学到的词不动，学习记录里也不多一条「忘记」。
- **JVM**：`VoiceAskUatTest.aWordTypedAgainIsAskedAboutAndRememberedOnATap`；设备上手动添加的词那一半在 VO-41 的脚本里看。

### WD-50 [P0] 生僻字屏蔽：打开后扩展区的字不再出现，别的表外字照常，关掉就回来
<!-- 061-rare-char-block.md -->
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 关着（这一行写「关」）。
- **操作**：在「普通文本」框打 din，看候选栏；清空。到 **词库与短语 → 生僻字屏蔽** 打开开关（别的不动），返回，看 **词库与短语** 上这一行；回输入框再打 din、da。再到这一页把开关关掉，返回，打 din。
- **预期**：第一次 din 的候选栏里有扩展区的字（码位 U+20000 以上：读 din 的字全在扩展区，模拟器上可能显示成方框，按码位核对）；打开后这一行写「已屏蔽 N 个字」，din 的候选栏里一个扩展区的字都没有（「顶」「的」之类照常），da 里「大」「打」照常；关掉后这一行写「关」，din 里扩展区的字又出来。翻完 da 的候选（「𤝰」U+24770 在很后面）由下面的 JVM 行查：打开后没有「𤝰」，「龘」「大」「打」照常，关掉后「𤝰」回来；借手机（**不用我的输入习惯**）时照样没有。
- **JVM**：ime-eval `RareCharsUatTest.turnedOnExtensionBIsGoneTheRestStaysTurnedOffItIsBack`（:lib:ime-eval:uatTest，真数据：da 的全部候选）、`RareCharsPageUatTest.thePageHoldsBackAndLetsThrough`（开关存下文件、让引擎重读、词库与短语那一行的副标题）；设备上跑 din。

### WD-51 [P0] [共用] 生僻字屏蔽：默认只挡扩展区——诶、囧、龘、闫、裡 都还打得出
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 打开开关（别的不动）。
- **操作**：分别打 ei、jiong、da、yan、li，在候选里找「诶」「囧」「龘」「闫」「裡」。
- **预期**：五个字都在（诶、囧、龘 是其它表外字，闫 是三级字，裡 是繁体字：默认都放行）。
- **JVM**：ime-eval `RareCharsUatTest.byDefaultOnlyExtensionBIsHeld`（真数据，翻完候选）；设备上不跑。

### WD-52 [P1] 生僻字屏蔽：勾上「其它表外字」后「龘」不出，单独放行「龘」又出；按住拖动连选、撤销
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 打开开关。
- **操作**：点「其它表外字」卡片下面的勾选条，看底部提示；返回，打 da 翻候选。再进这一页，搜 da，点「龘」那一格；返回，打 da。再进这一页，点「三级字」卡片进去，长按一格，不抬手往后拖过几格、再往回拖一格，抬手；看这几格和底部提示，点 **撤销**。
- **预期**：勾上后勾选条是勾上的，写「已屏蔽 N/N」（两个数一样），底部提示「已屏蔽 N 个字」带 **撤销**；da 里没有「龘」，「大」照常。点「龘」后它不再变淡、没有斜线，其它表外字的勾选条变成半选；da 里「龘」回来。拖动时从按住的那格到手指下那格都变成屏蔽（变淡加斜线），往回拖退出的那格恢复；抬手后底部提示「已屏蔽 N 个字」带 **撤销**，点了这几格都回到放行。
- **JVM**：ime-eval `RareCharsUatTest.theOtherOutOfTableHeldThenOneLetThrough`（真数据）、`RareCharsPageUatTest.thePageHoldsBackAndLetsThrough`（勾选条三态、点格、存下的文件）、`RareCharsPageUatTest.aDragHoldsBackARunAndOneUndoTakesItBack`（按住拖动、往回拖、撤销）、ime-core `RarePageTest.aDragSetsTheRangeToTheStartsOppositeAndLeavesTheRestAsTheyWere`；设备上不跑（拖动手势由 JVM 行查）。

### WD-53 [P1] [共用] 生僻字屏蔽：含屏蔽字的词和联想也不出；五笔勾上「其它表外字」后打 adwe 直接上屏「期」（原来和「朞」重码），放行「朞」后又要选
- **前提**：B0-设置；五笔的 **自动上屏** 开着（默认）。
- **操作**：切到五笔打 adwe，看候选；**词库与短语 → 生僻字屏蔽** 打开开关、勾上「其它表外字」，返回，打 adwe；再进这一页搜 qi（或粘贴「朞」），点「朞」放行，返回，打 adwe。切到拼音打 dada，看候选；打 da 选「打」，看联想。
- **预期**：开之前 adwe 有「期」「朞」两个，要选；勾上后打满四码直接上屏「期」；放行「朞」后又是两个、要选。dada 的候选里有含「哒」的词，没有含其它表外字、扩展区字的词；「打」后的联想里也没有。
- **JVM**：ime-eval `RareCharsUatTest.wubiAutoCommitsTheOneLeftAndAgainChoosesOnceLetThrough`、`RareCharsUatTest.aWordWithAHeldCharacterIsNotOfferedNorPredicted`（真数据）；设备上不跑。

### WD-54 [P1] [共用] 生僻字屏蔽：手写、笔画查字、拆字、滑行里都不出（先勾「其它表外字」；笔画表里没有扩展区的字，笔画查字用其它表外字）
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 打开开关、勾上「其它表外字」。
- **操作**：打开手写，在字母区写一个「龘」；拼音里 `u` 笔画查字、`u` 拆字查一个其它表外字；在键上划 选 **滑行输入** 划 da。
- **预期**：几处的候选里都没有其它表外字和扩展区的字，常用字照常。笔画表里没有扩展区的字（实测 0 个），所以笔画查字这一项用其它表外字查，不用扩展区的。
- **JVM**：ime-eval `RareCharsUatTest.handwritingStrokesPartsAndGlideOfferNoneHeld`、`RareCharsUatTest.withEveryGroupHeldNoListedChineseInputMethodOffersOne`（每个列出的中文输入法，按键和滑行）；设备上不跑。

### WD-55 [P1] 生僻字屏蔽：备份全部带着它，恢复后以备份为准；恢复一份没有它的备份后回到关；借手机时照样生效
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 打开开关。
- **操作**：**备份与恢复 → 备份全部**；把开关关掉；**从备份恢复** 选刚才那份；看这一行。再恢复一份做于打开以前的备份（或 0.6.0 的备份）；看这一行。打开开关，工具栏 ⋯ → **不用我的输入习惯**，打 din。
- **预期**：恢复后这一行是「已屏蔽 N 个字」（以备份为准）；恢复没有它的备份后是「关」（手机上的文件被删）；恢复前的确认框写着没有生僻字屏蔽的备份恢复后它是关的。借手机时 din 里照样没有扩展区的字。
- **JVM**：`UserDataManagerTest.theConfigDataAndThemesAreBackedUpWhereBackupsHaveThemAndRestoredIntoTheirOwnDirectories`（`pinyin/rarechars.txt` 进备份、恢复回原处）、`UserDataManagerTest.theUsersTextFilesFollowTheBackupItsCollectionsAndDotEntriesStay`（备份里没有它，手机上的被删）、ime-eval `RareCharsUatTest.turnedOnExtensionBIsGoneTheRestStaysTurnedOffItIsBack`（借手机时照样挡）；设备上不跑。

### WD-56 [P1] 生僻字屏蔽：加一个含被屏蔽字的词，对话框当场提示；点「放行这个字」后打得出；用户词库里含屏蔽字的词标着「含屏蔽的字」
- **前提**：B0-设置；在 **用户词库 → 手动添加的词** 里先加「龘龘」（拼音 da da）；**词库与短语 → 生僻字屏蔽** 打开开关、勾上「其它表外字」。
- **操作**：打开 **用户词库 → 手动添加的词**，看「龘龘」那一行，点它；点 **放行 龘**；再看这一行，回测试页打 dada。点 **+**，词写「𤝰」……（或别的被挡的字），看输入框下面。
- **预期**：「龘龘」那一行下面写「含屏蔽的字：龘」；点开的对话框里有 **放行 龘**；放行后这一句没了，dada 里有「龘龘」。加词对话框里写了被挡的字时，输入框下马上提示「"X" 是屏蔽的生僻字，加了也打不出」，旁边有 **放行这个字**；不放行也能保存。
- **JVM**：`RareCharsPageUatTest.aUserWordWithACharacterHeldIsMarkedAndLetThrough`（列表的标记、放行后文件里多了这个字且标记消失、加词对话框的提示和按钮）、Rust `the_characters_held_in_a_word`、Rust `the_user_model_asks_its_words_as_the_dictionarys_and_the_users_by_text`（用户的词含被挡的字不给出）；设备上不跑。

### WD-57 [P2] 生僻字屏蔽：搜拼音、粘贴一个字定位、粘贴一级字显示「不能屏蔽」、恢复默认、设置搜索能搜到这一页
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 打开开关。
- **操作**：在页上的搜索框打 da（拼音键盘打了按回车上屏字母）；清空，粘贴「大」；清空，粘贴「龘」；清空。点「三级字」卡片下面的勾选条，右上角菜单 → **恢复默认**，确定。点一下搜索框（键盘弹出来），不打字，直接点一张分组卡片进去，再打几个键，返回。设置首页搜「生僻」。转一下屏。
- **预期**：搜 da 列出读 da 的字（跨组，格子上的读音是 dá、dà……）；粘贴「大」写「大：常用字，不能屏蔽」，没有格子；粘贴「龘」只有「龘」一格；恢复默认先问「回到只屏蔽扩展区，并清空单独屏蔽和放行的字？」，确定后三级字的勾选条回到不勾、扩展区的回到勾上，底部有 **撤销**；搜索框弹着键盘时点开分组：键盘收下，搜索框不再有焦点，再按的键不会在看不见的搜索框里搜，返回时是分组卡片、不是搜索结果（这一步脚本不跑，JVM 上断言，设备上手工看）；设置搜索里有「生僻字屏蔽」，点了进这一页；转屏后改动和搜的字都还在。
- **JVM**：`RareCharsPageUatTest.thePageHoldsBackAndLetsThrough`（搜拼音、粘贴一级字、粘贴一个字定位）、`RareCharsTouchTest.aGroupOpenedPutsTheSearchsKeyboardAway`（搜索框弹着键盘时点开分组：键盘收下、搜索框不再有焦点）、`RareCharsPageUatTest.resetATurnAndALaterVersionsFile`（恢复默认、转屏）、`SettingsIndexTest.theRareCharactersPageIsFound`、engine-binding `RareEditsTest.aSearchFindsASpellingOrThePastedCharacter`；设备上跑搜 da 和恢复默认。

### WD-60 [P1] 生僻字屏蔽：默认屏蔽的扩展区排第一，一打开开关第一栏就有屏蔽的字
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 关着，没改过。
- **操作**：进 **词库与短语 → 生僻字屏蔽**，看四张卡片的顺序；打开开关，看第一张卡片的勾选条和页顶的说明。
- **预期**：卡片两列两行，顺序是 **扩展区**、**三级字**、**繁体字**、**其它表外字**：默认屏蔽的扩展区在最前，其余三组照原来的先后。打开后扩展区卡片的勾选条勾着，写「已屏蔽 N/N」，N 大于 0，和页顶「已屏蔽 N 个字」的 N 一样；三级字写「已屏蔽 0/…」。
- **JVM**：ime-core `RarePageTest.thePageListsTheGroupsHeldByDefaultFirstTheRestInTheirOrder`（页上的组序：默认屏蔽的在前，其余按原序；存的文件和组的编号不变）、`RareCharsPageUatTest.thePageHoldsBackAndLetsThrough`（卡片的先后：扩展区、三级字、繁体字、其它表外字）；设备上照跑。

### WD-61 [P1] 生僻字屏蔽：九键、全键盘来回切，照样挡；开关还开着，卡片上看得出默认挡什么
<!-- 061-rare-switch-research.md：测试版 1 反馈「切到九键再切回全键盘不好使」 -->
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 关着。
- **操作**：到 **生僻字屏蔽** 看开关下的说明和四张卡片，打开开关（别的不动），返回。**输入法 → 拼音 → 键盘** 选 **九键**，回「普通文本」框点 3 4 6（din），看候选栏，清空。回 **词库与短语**，看这一行，进 **生僻字屏蔽** 看开关，返回。键盘选回 **全键盘**，打 din，看候选栏，清空。强制停止应用（`am force-stop`）后再打 din。
- **预期**：说明里写着改动在离开本页后生效；关着时扩展区卡片的勾选条也是勾着的（默认只挡扩展区），三级字卡片的样字里有犇（这类字要勾三级字才挡）。九键 346 和全键盘 din 的候选栏里都没有扩展区的字（码位 U+20000 以上，关着时 din 里有 𨈖）；中途这一行仍写「已屏蔽 N 个字」，开关仍开着；强制停止后再打 din 也没有。
- **JVM**：Rust `the_choice_stays_as_the_settings_change`（换键盘照样挡）、`what_is_held_is_as_chosen_on_every_keyboard`、`the_likeliest_held_one_by_one_are_nowhere_and_what_reads_alike_is_there_instead`；设备上照跑。

### WD-62 [P1] 生僻字屏蔽：进页是四张卡片，一屏看全
<!-- 061-settings-cards.md §3 -->
- **前提**：B0-设置。
- **操作**：词库与短语 → 生僻字屏蔽，等页面读好；不滚动，看页面。
- **预期**：开关、搜索框下面是四张卡片，两列两行：扩展区、三级字、繁体字、其它表外字；每张有一句说明、一行样字，下面一条是勾选框和「已屏蔽 N/总数」；
  四张都在屏幕里（1080×2340），页面上没有格子，右边没有字母条。（窗口高不到 600 dp 的设备上没有样字那一行，四张的卡身和勾选条仍都在屏幕里。）
- **JVM**：`RareCharsPageUatTest.fourCardsAndOffOnlyToLookAt`、`SettingsCardsLayoutTest.smallPhonesWindow`（360×568 和 393×851 字号 1.3、中英文，四张的卡身和勾选条都在可见区里）；设备上照跑，看一次样字画得出。

### WD-63 [P1] 生僻字屏蔽：点卡片进去看字，返回回到卡片；勾选条是整组，标题栏能撤回
- **前提**：B0-设置；生僻字屏蔽开着，默认。
- **操作**：点「三级字」卡片的名字；看页面；点一个字；按返回键；看「三级字」卡片；点它下面的勾选条；等底部的提示自己消失；点标题栏的 ↶。
- **预期**：进去后标题是「三级字」，只有三级字的格子，顶上一条写「已屏蔽 0/1,605」和勾选框，往下滚它不走；点的字变淡加斜线，顶上变「已屏蔽 1/1,605」；
  返回后是四张卡片（没有退出本页），三级字写「已屏蔽 1/1,605」，勾选框是半选；点勾选条后是「已屏蔽 1,605/1,605」、全选，底部提示「已屏蔽 1,604 个字」；
  提示消失后点 ↶，回到「已屏蔽 1/1,605」、半选，↶ 变灰。转屏会存一次，存过之后 ↶ 也变灰。
- **JVM**：`RareCharsCardsUatTest.theTitleBarsUndoTakesBackTheLastStepTillASave`（整组勾、提示过后 ↶ 撤回、点一格也算一步、存过之后变灰）、`RareCharsPageUatTest.thePageHoldsBackAndLetsThrough`（点格、组页的固定条）。

### WD-64 [P2] 生僻字屏蔽：开关关着，只有勾选条变淡、勾不了，卡片还能进去看
- **前提**：B0-设置；生僻字屏蔽关着。
- **操作**：看四张卡片；点「繁体字」的勾选条；点「繁体字」卡片的名字；点一个字。
- **预期**：组名、说明、样字不淡，四条勾选条是淡的；点勾选条不变；进去能看到格子，顶上写着开关关着只能看；点字不变。
- **JVM**：`RareCharsPageUatTest.fourCardsAndOffOnlyToLookAt`、`GroupCardTest.unusable, only the strip fades and stops, the body still opens`、`SettingsCardsTest.an unusable strip is dimmed and inert`。

### WD-67 [P2] 生僻字页右边的字母条：点一下跳过去，上下拖着跳，按一下不跳
- **前提**：B0-设置；生僻字屏蔽开着，点「扩展区」卡片进去（字多，右边有字母条）。
- **操作**：在字母条上点一下中间的某个字母；在字母条上按住不动一会儿，松手；在字母条上按住往下拖一段；贴着右边沿从格子往字母条横着划一下。
- **预期**：点一下列表跳到那个字母开头；按住不动时列表不跳，松手才跳到按的那个字母（就是点一下）；上下拖出防抖距离后列表跟着手指下的字母一路跳；横着划过字母条不跳。
- **JVM**：`RareCharsTouchTest.theLettersJumpOnATapOrAnUpDownDragNotOnATouch`（按住、挪一丁点不跳，松手跳到那个字母；上下拖过防抖距离一个个跳；横着划不跳）；设备上不跑。

### WD-68 [P1] [共用] 生僻字屏蔽：繁体输出时屏蔽了「臺」，打 tai 出「台」，不出「臺」
- **前提**：B0-设置；**词库与短语 → 生僻字屏蔽** 打开开关，搜 tai（或粘贴「臺」），点「臺」那一格屏蔽它。
- **操作**：回「普通文本」框，工具栏 ⋯ 里点 **简繁** 切到繁体；打 taiwan，看候选栏，点空格；再打 tai，看候选栏，点「台」。最后回这一页放行「臺」，再打 taiwan、空格。
- **预期**：候选栏里没有「臺」，taiwan 第一个是「台灣」（只「臺」留成简体，「灣」照样转），空格上屏「台灣」；tai 的候选里是「台」、没有「臺」，点「台」上屏的也是「台」（候选栏上看到的和上屏的一样）。放行后 taiwan 上屏「臺灣」。在「屏蔽的词」里加「臺」（拼音 tai）也一样。
- **JVM**：ime-eval `RareCharsUatTest.underTraditionalAHeldFormLeavesItsSourceShownAndTyped`（真数据）；设备上不跑。

### WD-71 [P1] iOS：词库并入基础词库，开启、关闭、删除
- **前提**：B0，iOS；一个三行的 txt 词表 `专业词.txt`（词、拼音、词频）。
- **操作**：设置 → **词库与短语** → **基础词库** → **导入词库**，选它；读确认框，点 **导入词库**；点这一行，选 **关闭**；再点它，选 **删除**，确认。
- **预期**：确认框标题「并入基础词库」，写着「词库文本 · 拼音用空格分开 · 第三列是词频 · 3 个词」；导入后列出「专业词」，写着「已开启 · 3 个词」；关闭后写「已关闭」；删除后这一行没了。每次改完都重新整理容器 `host/pinyin/dictionaries` 里的 merged.ymd，键盘看到这个目录变了就换用新的词库。
- **iOS**：`ios/tools/sim-test.sh` 的 testBaseDictionaries。

### WD-75 [P1] iOS：导入和导出词库问并入哪个词库，重名时改为并入用户词库
- **前提**：B0，iOS；一个三行的 txt 词表 `并入测试.txt`（词、拼音、词频）。
- **操作**：设置 → **词库与短语** → **导入和导出词库** → **导入词库**，选它；选 **并入基础词库（推荐）**；进 **基础词库** 看；回去再导入同一个文件，点 **取消**；再导入一次，点 **并入用户词库**。
- **预期**：导入时问「并入哪个词库？」，写读出的格式和词数（「…· 3 个词」），两项的说明照安卓（基础词库（推荐）：适合大而杂的词库…；用户词库：别的输入法的词表作为导入的词…）；并入后状态写「已并入基础词库：并入测试，3 个词」，基础词库页列出「并入测试」「已开启 · 3 个词」；同名再导入时先问「基础词库里已有名为「并入测试」的词库。改为并入用户词库吗？」，取消什么都不做，**并入用户词库** 直接导入（不再问第二次），「导入的词」里多一批 `并入测试.txt`。.fxlb 和基础词库不收的文件照旧只问「并入用户词库」。
- **iOS**：`ios/tools/sim-test.sh` 的 testImportTargets。

### WD-76 [P2] iOS、鸿蒙：只记住了邮箱地址、没学词时导出，给出文件
- **前提**：B0，iOS 或鸿蒙，用户词库里没有词（没加、没学、没屏蔽）；在邮箱框打过 li@qq.com，**通用输入 → 网址和邮箱** 的记住的地址里有它（iOS 也可用 App 的启动参数 `-testAddresses` 放进去）。
- **操作**：设置 → **词库与短语** → **导入和导出词库** → **导出**。
- **预期**：给出导出的文件（存到「文件」/「下载」），不说「用户词库是空的，没有要导出的」。鸿蒙上这份导出算有内容，是要存走的那份。
- **设备**：手工照做；地址簿算不算有内容（有地址算，空的地址簿不算）由 Rust `learn_backup.rs` 的 `an_address_book_is_the_users_but_not_an_empty_one` 断言，导出的 `empty` 由 `youmo-typist` 的 `word_files` 读它。

### WD-77 [P1] iOS：清空学到的也清掉符号「最近」
- **前提**：B0，iOS。
- **操作**：在符号面板点 @，键盘不收起；到 App 的 **词库与短语 → 清空学到的 → 全部清空**；回到框里打开符号面板，点 #。
- **预期**：清空后面板里没有「最近」；点 # 后「最近」只有 #，@ 没有被写回来。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testClearingLearnedClearsTheRecentSymbols（ManualCasesHarnessTests：键盘开着时照 App 那样清掉）；单测 SymbolPanelTests `testAListWrittenFromBeforeTheAppClearedItIsNone`。

### WD-78 [P1] [共用] 手动加的词正好是整串拼音时，同音的整句还在
- **前提**：B0-设置。
- **操作**：**词库与短语 → 用户词库** → **手动添加的词** → +，加「油墨后」，拼音空着；回测试页「普通文本」框打 `youmohou`。
- **预期**：第一个是「油墨后」，「幽默后」还在候选里（0.7.2 及以前只剩「油墨后」，同音的整句都没了）。
- **iOS、鸿蒙**：手工照做（12-08 的报告来自鸿蒙）；排序在共用的 Rust 引擎里，`kept.rs` 的 `a_word_added_over_the_whole_input_leaves_its_homophones_shown`、`learning_ops.rs` 的 `a_word_added_over_the_whole_input_stays_first_over_the_models_pick` 断言。

### WD-79 [P1] [共用] 手动加的词只盖住一段拼音时，同音的整句也还在
- **前提**：B0-设置。
- **操作**：**词库与短语 → 用户词库** → **手动添加的词** → +，加「油墨后」，拼音空着；回测试页「普通文本」框打 `youmohoule`。
- **预期**：第一个是「油墨后了」，不带「油墨后」的整句（「幽默吼了」「幽默后了」等）还在候选里（以前只剩带「油墨后」的整句）。
- **iOS、鸿蒙**：手工照做；排序在共用的 Rust 引擎里，和 WD-78 同一条规则（`learning_ops.rs` 的 `two_with_the_word_go_first_the_rest_with_the_decoders_own` 断言）。

### WD-80 [P1] 导入短语、常用词、语音写法时文件叫什么都能选，不是文本的被拒
- **前提**：B0-设置；`uat/fixtures/phrases.txt` 推到「下载」，改名成不带 `.txt` 的 `phrases-wd80`；再放一张图片 `shot.png`（`adb shell screencap -p /sdcard/Download/shot.png`）。
- **操作**：**词库与短语 → 自定义短语** ⋮ → **导入**，在下载里选 `phrases-wd80`；再 ⋮ → **导入** 选 `shot.png`。
- **预期**：选择器里 `phrases-wd80` 和 `shot.png` 都能选（不灰）；`phrases-wd80` 照常导入，页底提示条「导入了 N 条短语」，列表里有 sh →「上海」；`shot.png` 提示「没有导入：这不是文本文件」，列表不变。**常用词**、**语音输入 → 语音写法** 的 ⋮ → **导入** 和 **通用输入 → 导入辅助码码表** 的选择器也一样什么文件都能选（三星的「我的文件」以前把不是 `.txt` 的文件灰掉）。
- **JVM**：`OpenedFilesUatTest.theTextImportsPickAnyFile`（三页的选择器要的是 `*/*`）、`OpenedFilesUatTest.aPhraseFileOfAnyNameImportsAndOneThatIsNoTextIsRefused`。
- **设备**：脚本（只跑 `phrases-wd80` 的导入）。
- **鸿蒙**：WD-129、WD-130、WD-131（提示是「没能导入：这不是文本文件」）。

### WD-81 [P2] [共用] 屏蔽过的多音词又手动加回，五笔、笔画里也有
- **前提**：B0-五笔，启用笔画；**用户词库 → 屏蔽的词** 里有「大夫」（在拼音里打 dafu，长按「大夫」屏蔽）。
- **操作**：在 **手动添加的词** 里加「大夫」，读音 dai fu；切到五笔打 d d f w；切到笔画，打 一 丿 丶 分词 一 一 丿 丶。
- **预期**：加之前五笔 ddfw 里没有「大夫」；加了以后五笔、笔画里「大夫」都是第一个，不因为以前屏蔽过而没有。
- **JVM**：Rust `a_word_blocked_however_read_and_added_by_hand_as_one_reading_is_typed_in_the_tables_and_strokes_again`；设备上手工跑。

### WD-82 [P2] [共用] 删掉学到的词后撤销，手动加的同一个词也回来
- **前提**：B0。先打 x u j i n g，点「徐」再点「婧」，清空，再这样打一遍，「徐婧」进了 **自动学到的词**；然后在 **手动添加的词** 里加「徐婧」（xu jing）。顺序不能反：先手动加，再打就是整个词上屏，进不了自动学到的词。
- **操作**：看两个列表里都有「徐婧」；在自动学到的词里删掉它，看两个列表；点提示条的 **撤销**，再看两个列表；打 x u j i n g。
- **预期**：删掉后两个列表里都没有；撤销后两处都回来，打得出「徐婧」。
- **JVM**：Rust `always_goes_with_a_deleted_word_and_comes_back_with_its_undo`；设备上手工跑。

### WD-83 [P1] [共用] 自定义短语排在设定的位置：前面有只用到一部分拼音的候选时也一样
- **前提**：B0-设置，在 **自定义短语** 里加 `tianqibucuo` → 测试短语（位置 7）。
- **操作**：回测试页打 tianqibucuo，看前八个候选；点第一个「天气不错」，清空，再打一遍。
- **预期**：两遍「测试短语」都正好是第七个，前面六个里有「天气」（只用到 tianqi 的，不是整串拼音的），不会因为它少算一位排到第六。
- **JVM**：Rust `a_phrase_and_the_emoji_keep_their_places_among_words_over_a_part_of_the_keys`、`LexiconUatTest.aPhraseKeepsItsPlaceAfterAWordOverPartOfTheKeys`（:lib:ime-eval:uatTest，真数据，第一遍）；设备上手工跑。

### WD-84 [P1] 鸿蒙、iPhone：存不下时，在键盘上屏蔽、固定的词，在 App 里加、删、屏蔽的词不说成做好了
- **前提**：鸿蒙版或 iPhone 版，B0-设置；手机存储填到写不进（真机上用大文件填满）。
- **操作**：打 n，长按第一个候选选 **屏蔽**、**确定屏蔽**，看提示和候选；打一个词上屏，看候选栏；iPhone 上再打一个词上屏，不再打字，马上收起键盘再点开；再打一个词上屏，接着打 ni，马上点地球键换到英文。鸿蒙再在 App 的 **设置 → 用户词库** 里加一个词，回去打几个字，再回那一页看。最后清出空间，再打几个字，看那个词还在不在。iPhone 再做一遍存得下的：清出空间后在 App 里往用户词库导入 `user-99k.txt`（99500 个词，见 WD-14o；超过 10 万的导不进），不等它导完就到别的应用里打一个词上屏，收起键盘；回到 App 等它说导入完成，再到那个应用点开键盘。回 App 时已经导完了，说明没赶上：在 **导入的词** 里撤掉这一批重做。
- **预期**：屏蔽后提示「没存下：腾出空间，再试一次」，不是「已屏蔽…」，也没有 **撤销**：那个词还在候选里，清出空间后再屏蔽一次就成。固定、往后排、忘掉学到的、从自定义短语或常用词中删除一样。一次要记好几条（几个形近的词一起）、存到一半才满、又收不回来的，提示「没全存下：键盘重启后可能只做成一半，请腾出空间」（少见，不专门试）。打字学到的存不下时，键盘空闲的时候说「学到的词……存不下」（鸿蒙每个进程一次，iPhone 每个输入框最多一次；上屏后没再打字就收起的，再点开时说；点地球键换输入法时说的，换到英文后还留着，过几秒才收）。鸿蒙 App 里那一条写着「没全存下：腾出空间，再试一次」，列表里没有这个词，不是「已生效」。存得下的照常说做好了。iPhone 上导入时打的那个词，再点开键盘时不说「学到的词……存不下」：空间够，只是 App 正用着词库。
- **JVM**：Rust `an_act_the_disk_refused_is_taken_back_and_can_be_tried_again`（撤销没存下时也说）、`what_a_menu_does_that_the_record_refuses_is_taken_back`、`unkept_learning_is_told_once`、`a_phrase_not_written_out_stays_and_is_said`、`a_file_that_does_not_read_or_is_a_later_versions_is_left_as_it_is`；填满存储那一步在设备上手工跑。
- **鸿蒙**：单测 `a_word_the_disk_refused_is_said_so_and_an_engine_opened_anew_once`（说没存下，引擎重新打开一次，不反复）、`the_engine_is_opened_anew_only_once_nothing_is_being_typed`、`aRemovalTheDiskRefusedIsSaidAndTheNextOneIsNot`；键盘上那一句手工看。
- **iOS**：`ios/tools/sim-test.sh unit` 的 harness 测试 testWordsNotSavedAreSaid（StoreNoticeHarnessTests：屏蔽没存下时的提示，和键盘空闲时那一句）、testWordsNotSavedAreSaidAtTheNextField（没再打字就收起的，下一个框说）、testWhatMemoryAloneLearnedIsNotSaidToWantRoom（App 用着词库时打的词，不说存不下）。
- **iOS**：BarUatHarnessTests.testWhatIsSaidOfTheWordsStaysThroughTheKey。

### WD-88 [P1] [共用] 屏蔽只在导入的词库里的词，重启后还屏蔽着
- **前提**：B0；把只有 `痴饭 chi'fan 5` 一行的 `.txt` 导入用户词库。
- **操作**：点 c h i f a n，长按「痴饭」选 **屏蔽**；杀掉进程再弹出键盘，再点 c h i f a n，展开看；在 **屏蔽的词** 里恢复它，再打；再屏蔽一次，再打。
- **预期**：屏蔽后和重启后都没有「痴饭」，**屏蔽的词** 里列着它；恢复后又出现；再屏蔽又没有了。
- **JVM**：Rust `an_imported_word_blocked_stays_so_over_a_restart_till_unblocked`；设备上手工跑。

### WD-95 [P1] 鸿蒙、iPhone：基础词库里坏掉的、没转换成的词库写明，不显示词数
- **前提**：鸿蒙版或 iPhone 版；备份里带一个 `pinyin/dictionaries/` 下截断了的 `.txt.gz`，和一个完好的。
- **操作**：恢复这份备份，打开 **基础词库**；关掉坏的那个再看；删掉重新导入。
- **预期**：坏的那一行写「文件损坏，并入了 N 个词，可能不全：删掉后重新导入」，一个词都读不出的写「读不了，没有并入：删掉后重新导入」，关掉后也一样；完好的写词数；重新导入后写词数。`.txt` 没转换成的写「没转换成（手机空间不够？）：腾出空间后重新打开这一页」（要在转换时正好没空间，手工不做，由下面的自动测试断言）。
- **自动**：Rust `a_damaged_dictionary_is_listed_so_on_or_off_and_one_not_converted`、`a_text_that_was_not_converted_is_listed_so_once_it_failed`；文字见 `entry/src/test/BaseDictionaries.test.ets`。
- **iOS**：Rust `a_damaged_dictionary_is_listed_so_on_or_off`（ffi-ios）、单测 `WordPagesTests.testADamagedDictionarySaysSoOnOrOff`；完好但关着的只写「已关闭」。

### WD-120 [P0] 鸿蒙：手动添加的词立刻能打、整句照用，删掉就没了
- **前提**：鸿蒙，B0。
- **操作**：**设置 → 词库与短语 → 手动添加的词**，点 **＋** 加「澜境花园」（lan jing hua yuan）、「鲸喵屿」（jing miao yu）；回试用框打 lanjinghuayuan、jingmiaoyu、wozhuzaijingmiaoyu，每次看首选；回那一页删掉「澜境花园」，再打 lanjinghuayuan。
- **预期**：两个词和整句「我住在鲸喵屿」都是首选，页上列着两个词、写着数；删掉后列表和候选里都没有「澜境花园」。

### WD-121 [P0] 鸿蒙：自定义短语添加、不被学习挪动、编辑、删除
- **前提**：鸿蒙，B0。
- **操作**：**自定义短语** 点 **＋** 加 `dz` → 北京市海淀区；打 dz，选两次第二个候选 W，再打 dz；点那一行改成「上海市」；再打；点那一行选 **删除**；再打。
- **预期**：加后首选是「北京市海淀区」；选过两次 W 后它还是第一、W 第二；点行打开的框里填着 dz 和原来的短语；改后首选「上海市」；删后都没有。

### WD-122 [P0] 鸿蒙：导入常用词，全拼、首字母、前 3 个字都排第一
- **前提**：鸿蒙，B0；`uat/fixtures/common-words.txt` 在「下载」里。
- **操作**：**常用词 → 导入** 选这个文件，确定；打 mizipang、mzp、zhonghuaren，看候选；打 mzp 空格。
- **预期**：前两个都是「米」「糸」，mizipang 时后面还有「米字旁」；zhonghuaren 首选「中国」；框里是「米」。

### WD-123 [P0] 鸿蒙：生僻字屏蔽打开后扩展区的字不再出现，关掉就回来
- **前提**：鸿蒙，B0，**生僻字屏蔽** 关着。
- **操作**：打 din 看候选；打开 **屏蔽生僻字**，返回看 **词库与短语** 上那一行；打 din、da；关掉，返回再看，打 din。
- **预期**：关着时 din 里有 U+20000 以上的字；打开后一个都没有，da 里「大」「打」照常，那一行写「已屏蔽 N 个字」；关掉后那些字回来，那一行写「关」。

### WD-124 [P2] 用户词库：只看很久没用的
- **前提**：「汪小明」是你的词，61 个打字的日子没用过；「鲸喵屿」今天用过；另有一个恢复来的、不知道哪天用过的词。
- **操作**：**自动学到的词** 右上角菜单里勾 **只看很久没用的**；多选里点 **全选**；去掉「汪小明」后再看。
- **预期**：只剩「汪小明」，全选也只选中它，不知道哪天用过的不列；一个也没有时写「没有很久没用的 · 共 N 个」。
- **JVM**：Rust `long_unused_is_sixty_typing_days_and_never_a_word_of_unknown_use`（鸿蒙、iPhone 的列表由它定）；安卓 `WordsPagesUatTest.theLongUnusedAloneAreListedAndPicked`。
- **鸿蒙**：脚本 WD-124，三个词由脚本写进键盘列的词。
- **iOS**：`ios/tools/sim-test.sh` 的 testTheLongUnusedAloneAreShown。

### WD-125 [P1] 用户词库：打不出的词写着为什么，被屏蔽的字能就地放行
- **前提**：开着五笔；**生僻字屏蔽** 屏蔽着「龘」；手动添加的词里有「龘龘」，和一个编码前几码就自动上屏了别的字的词。
- **操作**：打开 **手动添加的词** 看这两行；点「龘龘」，点 **放行 龘**；再看这一行。
- **预期**：「龘龘」写着「含屏蔽的字：龘」，放行后没了，打 dada 有它；另一个写着「哪个编码：打不出，前面几码就上屏了 哪个字」。
- **JVM**：Rust `a_row_says_why_its_word_cannot_be_typed`；安卓 `RareCharsPageUatTest.aUserWordWithACharacterHeldIsMarkedAndLetThrough`、`TablesSettingsUatTest.aWordATableCannotTypeSaysWhichWordCommitsFirst`。
- **鸿蒙**：脚本 WD-125（二笔）。
- **iOS**：`ios/tools/sim-test.sh` 的 testAWordHeldBackIsLetThroughOnItsRow。

### WD-126 [P0] 删掉的词撤销后和删之前一样，中间键盘学的也留着
- **前提**：「汪小明」是你的词，打过几次；手动加过「澜境花园」。
- **操作**：在 **用户词库** 里删掉「汪小明」；到别的 App 里打几个别的词，让其中一个成为你的词；马上回来点 **撤销**。另一次：删掉后不撤销，把「汪小明」再打两遍。
- **预期**：撤销后「汪小明」的次数、日子、排在第几个都和删之前一样，中间学到的词还在；不撤销的，再打也学不回来。**清空学到的** 之后才撤销的，说「已经撤销不了了」。存不下（空间满）时说「没撤销成」，**撤销** 还在，腾出空间再点就回来。
- **JVM**：Rust `a_removal_is_undone_whole_by_a_later_engine_and_what_was_learned_since_stays`、`a_word_typed_again_since_its_removal_comes_back_as_it_was`、`words_removed_go_back_to_their_places_and_blocks`、`a_removal_the_record_has_folded_in_is_undone_all_the_same`、`what_was_learned_since_a_fold_stays_as_a_removal_is_undone`、`an_undo_the_disk_refuses_the_lists_of_is_done_when_asked_again`、`a_word_with_a_tab_or_a_lines_end_in_it_is_put_back_with_the_rest`、`a_removal_cleared_since_or_unread_is_not_undone`（iPhone 和鸿蒙的撤销）；安卓 `EngineBackedHostApiTest`、Rust `a_removal_is_undone_though_something_was_learned_since`（安卓的撤销）、`a_record_refused_once_does_not_keep_a_later_removal_from_being_taken_back`（空间满过一阵，之后删的词照样撤得回，满的时候打的也写进文件）、`an_unblock_whose_undo_the_disk_refuses_leaves_a_pin_put_on_since`、`a_removal_is_not_held_once_its_undo_is_gone_or_the_callers`、`WordsPagesUatTest.anUndoOfARemovalNotTakenBackSaysWhy`（没撤销成时再给一次）。
- **鸿蒙**：信箱那一段，Words.test.ets `aRemovalDoneIsUndoneByWhatWasKeptOfItOnceAndForAnHour`（一小时算到点撤销那一刻，键盘晚几个小时才打开也撤得回）、`anUndoTheDiskRefusedIsOfferedAgainTillSomethingElseIsAsked`；键盘刚删完就被停掉：`whatUndoesARemovalIsNotedBeforeItIsMarkedDone`、Settle.test.ets `a_removal_is_undone_though_the_keyboard_was_killed_before_its_lists_were_written`；清空以后、过了一小时，删掉的词不留在键盘的文件里：`the_words_removed_leave_the_notes_with_a_clear_or_once_too_old_to_undo`。
- **鸿蒙脚本**：WD-126，点搜索框让键盘先做完删除再撤销。
- **iOS**：`ios/tools/sim-test.sh` 的 testWordsPickedDeletedTakenBackAndEdited（存不下时的撤销）。

### WD-127 [P1] 用户词库：改一个词
- **前提**：手动加过「幽默」（you mo）；「汪晓明」是自动学到的词（wang xiao ming），又手动加过一个读 `wang xiao meng` 的「汪晓明」。
- **操作**：点「幽默」，选 **编辑**，词改成「幽默的」、拼音改成 `you mo de`，确定；再编辑，拼音只留 `you`，确定。在 **自动学到的词** 里编辑「汪晓明」，只把拼音改成 `huang xiao ming`，确定。
- **预期**：第一次改后列表里只有「幽默的」，youmode 打得出；第二次说「拼音和词对不上：每个字一个音节」，原来的词还在。改了读音的「汪晓明」到了 **手动添加的词** 里，原来手动加的那个也还在。
- **JVM**：`WordsPagesUatTest.aWordAddedByHandListedCountedEditedDeleted`、`EngineBackedHostApiTest`（安卓）、Rust `a_word_is_edited_to_another_reading_or_text_and_left_where_it_does_not_read`、`an_edit_into_a_word_there_already_leaves_one_and_into_a_blocked_one_lets_it_through`；存不下、改到一半被停掉，词都不丢：`an_edit_the_disk_refuses_leaves_the_word_as_it_was`、`a_word_edited_is_never_off_both_lists_whenever_it_is_killed`；什么都没改就点确定，词原样：`a_word_edited_to_itself_is_left_as_it_was`。
- **iOS**：`ios/tools/sim-test.sh` 的 testWordsPickedDeletedTakenBackAndEdited。

### WD-128 [P1] 鸿蒙：用户词库排序、多选删除、撤销、编辑
- **前提**：鸿蒙，B0。
- **操作**：在 **手动添加的词** 里先后加「澜境花园」（lan jing hua yuan）、「鲸喵屿」（jing miao yu），回试用框打开一次键盘再回来；右上角菜单勾 **最近学到的在前**；长按一个词，点 **全选**、**删除**，确认；点底下的 **撤销**；回试用框打 lanjinghuayuan；点「鲸喵屿」选 **编辑**，改成「鲸喵湾」（jing miao wan），打 jingmiaowan、jingmiaoyu。
- **预期**：勾上后「鲸喵屿」在前；多选时标题写「已选 2 个」，确认框问「删除这 2 个词？」；删后列表空了，底下写「已删掉 2 个」；撤销后两个都回来，「澜境花园」照样是首选；改后 jingmiaowan 首选「鲸喵湾」，jingmiaoyu 没有「鲸喵屿」。

### WD-129 [P1] 鸿蒙：自定义短语多选删除、导入 GBK 文件，都能撤销
- **前提**：鸿蒙，B0；「下载」里有 GBK 编码的 `gbk-phrases.txt`（`dz,1=北京市海淀区`、`sh,1=上海`）和一张照片 `photo.jpg`。
- **操作**：**自定义短语 → 导入** 选 `gbk-phrases.txt`，点底下的 **撤销**；再导入一次；导入选那张照片；长按一条，点 **全选**、**删除**，点 **撤销**；回试用框打 dz。
- **预期**：导入后底下写「导入了 2 条短语」，中文没有乱码；撤销后一条都没有；选照片时说「没能导入：这不是文本文件」，列表不变；多选时标题写「已选 2 个」，删后写「已删掉 2 个」；撤销后两条照原来的次序回来，dz 出「北京市海淀区」。撤销只退掉这一次删的、导入的，中间改过的不动。
- **自动**：撤销退掉哪些见 ListUndo.test.ets `onlyTheChangeItselfIsTurnedBack`、`aDeletionIsTakenBackOnTheFileAsItIsNow`、`whatWasNotKeptIsNotOfferedAndAnUndoNotKeptIsOfferedAgain`；读哪些编码见 Rust `a_picked_file_reads_in_each_charset_and_a_picture_is_refused`。

### WD-130 [P1] 鸿蒙：常用词多选删除、导入，都能撤销
- **前提**：鸿蒙，B0；「下载」里有 `common-words.txt`（两个词）和一张照片。
- **操作**：**常用词 → 导入** 选它，看完结果点 **确定**，点底下的 **撤销**；导入选那张照片；再导入 `common-words.txt`；长按一个，点 **全选**、**删除**，点 **撤销**。
- **预期**：导入后底下写「新增 2 个，更新 0 个」；撤销后一个都没有；选照片时说「这不是文本文件」；删后写「已删掉 2 个」，撤销后两个都回来。**全部删除** 之后也能撤销。

### WD-131 [P1] 鸿蒙：语音写法多选删除、导入 UTF-16 文件，都能撤销
- **前提**：鸿蒙，B0，有语音包（脚本自己导入 `HARMONY_VOICE_PACK` 或 `app/build/packs/` 里最新的，都没有时记「在别处跑」）；「下载」里有 UTF-16 编码的 `utf16-writing.txt`（微信 → WeChat；公里 → km，只在数字后面）和一张照片。
- **操作**：**语音输入 → 语音写法 → 导入** 选它，点 **确定**，点底下的 **撤销**；导入选那张照片；再导入 `utf16-writing.txt`；长按一条，点 **全选**、**删除**，点 **撤销**。
- **预期**：导入后两条都在，没有乱码；撤销后一条都没有；选照片时说「这不是文本文件」；删后写「已删掉 2 个」，撤销后两条都回来。**全部删除** 撤销后，文件里读不懂的行也回来。
- **自动**：Voice.test.ets `rulesAllDeletedComeBackWithTheLinesNotRead`。

### WD-132 [P1] 鸿蒙：英文词库多选忘掉，能撤销
- **前提**：鸿蒙，B0。
- **操作**：**英文词库** 里加 Youmoo、Jingmiao，回试用框打开一次键盘再回来；长按一个，点 **全选**、**忘掉**，确认，马上点 **撤销**；再全部忘掉一次，点搜索框让键盘先做完，再点 **撤销**，回试用框打开一次键盘，回来看。
- **预期**：确认框问「忘掉这 2 个词？」；忘掉后底下写「已删掉 2 个」；两次撤销后两个词都在，次数和「不再自动改」跟原来一样，中间学到的词也在。
- **自动**：Words.test.ets `englishForgottenIsOffTheListAtOnceAndUndoneByWhatWasKeptOfIt`、Rust `english_words_forgotten_are_put_back_by_an_engine_opened_since_with_what_was_added_meanwhile`、`english_words_forgotten_are_put_back_whole_once_the_record_is_folded`（中间过了一夜，学习记录整理过）。

### WD-133 [P1] 安卓：英文词库忘掉的词、导入的常用词和语音写法，都能撤销
- **前提**：英文词库里有 teh（「不再自动改」，打过几次）；常用词有「米字旁 → 米、糸」「木字旁 → 木」；语音写法有「微信 → WeChat」。
- **操作**：**英文词库** 里点 teh 选 **忘掉**，点底部提示里的 **撤销**；**常用词** 导入只有「你好 → 您好」的文件，点 **撤销**，再导入一次后离开；**语音写法** 导入「微信 → Weixin」「克 → g」，点 **撤销**。
- **预期**：忘掉后提示「已删掉 1 个」，撤销后 teh 回来，次数和「不再自动改」跟原来一样；常用词导入后提示「新增 1 个，更新 0 个」，撤销后只少这次导入的，原来两条都在；语音写法提示「新增 1 条，更新 1 条」，撤销后「微信」又写成 WeChat。
- **JVM**：`WordsPagesUatTest.englishWordsForgottenAreTakenBack`、`EngineBackedHostApiTest`、`ListPagesReadUatTest.anImportOfCommonWordsIsUndoneAloneAndOpeningOffersNoUndo`、`VoiceWritingPageUatTest.aRuleAddedImportedExportedSavedAndAllDeleted`；设备上不跑。

### WD-135 [P1] iPhone：自定义短语、常用词选几个一起删，能撤销
- **前提**：iPhone；**自定义短语** 里加了 qzx「一段话」、qzy「另一段」，**常用词** 里加了「猴王」→「石」。
- **操作**：**自定义短语** 右上角点 **选择**，点这两条，点底下的 **删除**，再点 **撤销**；**常用词** 里点 **选择**、**全选**、**删除**，再点 **撤销**。
- **预期**：选中时标题写「已选 2 个」，点一行是选它，不是打开它；删后底下写「已移除 2 个项目 · 撤销」；撤销后都回来，次序不变。选的时候点了上一次删除的 **撤销**，选中的还是原来那几条；手机没空间、撤销没写成时，「撤销」还在，能再点。
- **iOS**：`ios/tools/sim-test.sh` 的 testPhrasesPickedDeletedAndTakenBack、testPhrasePicksFollowTheList；没写成的撤销：WordPagesTests 的 testAnUndoNotWrittenIsOfferedStill。

### WD-136 [P2] 自定义短语：停用的改了还是停用，没有拖动的把手
- **前提**：一条自定义短语「北京市」，去掉它的勾。
- **操作**：点它，把短语改成 上海市，确定。
- **预期**：「上海市」还是没勾；每行没有拖动把手（先后由候选位置定）。
- **JVM**：`WordsPagesUatTest.aCustomPhraseTurnedOffStaysOffWhenEdited`；设备上不跑。
- **鸿蒙**：harness `CommonHarness/aPhraseTurnedOffStaysOffWhenItIsEdited`。

### WD-137 [P1] [共用] 导入的词撤掉以后再屏蔽、恢复，重新导入照最后说的
- **前提**：B0，`userwords.txt` 里有一个词库没有的词，比如「汪晓明」。
- **操作**：导入它，屏蔽「汪晓明」；删掉这次导入，在 **屏蔽的词** 里恢复它，撤销删除（或再导入一次），打 wangxiaoming。反过来：撤掉导入时把它加进屏蔽，再撤销。手动加同一个词、删掉它，再各做一遍。
- **预期**：恢复了的打得出，屏蔽着的打不出；不管手动加过、导入过几次，屏蔽着的都不出现。
- **JVM**：Rust `a_block_made_or_lifted_while_its_import_is_taken_back_holds_once_it_is_imported_again`、`a_word_added_imported_blocked_and_taken_off_in_any_order_is_offered_as_the_lists_say`（加、导入、屏蔽、恢复、删掉、撤销的随机顺序，每步和重开后都对照名单）；设备上不跑。

### WD-138 [P1] 鸿蒙：导入词库的同时打字，打的字不丢
- **前提**：鸿蒙，B0；一个上万词的 `.txt` 词库，再备一个小的。
- **操作**：在 App 里导入这两个，马上点一个输入框打 nihao，慢慢打，不停下；打完选字，等几秒，回 App 看导入结果。
- **预期**：n i h a o 五个字母都在，候选照常；打着字时不导入，选完字以后两个都写「导入完成」，词打得出。
- **自动**：harness `TypingHarness/keysTypedAsAWordListIsToBeImportedAreKeptAndItComesAfter`；`entry/src/test/Settle.test.ets` 的 `a_key_typed_while_an_import_is_begun_puts_it_off`、`an_import_put_off_in_a_field_begun_as_its_mark_was_written_is_done`、`a_key_typed_as_an_import_ends_is_kept_and_the_next_waits`。
