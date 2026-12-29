/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.learn.Tier
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.ImportLayer
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.user.ImportedText
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import java.io.File

/** uat/13-words.md, the user lexicon's half, through the HostApi calls the pages make; an import's file read as the page reads it. */
class LexiconUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun EngineReplay.listed(kind: UserWord.Kind) = engines.userWords(kind).map { it.text }

    private fun lines(name: String) = UatEngines.fixture(name).readLines().asSequence()

    // LayerPrior::app: the new-word lexicon's score a little more, in one tier with the big one's
    @Test
    @Uat("PY-361")
    fun newWordsGoAmongTheCommonOnesALittleAhead() = with(EngineReplay()) {
        assertEquals(listOf("粉底", "芬迪", "坟地"), typed("fendi").take(3))
        val menu = learn(LearningOp.Menu(candidates.indexOf("芬迪"), "芬迪")) as LearningResult.Menu
        assertEquals(Tier.DICTIONARY, menu.why?.tier)
        val c = typed("chengwei")
        assertEquals("$c", listOf("成为", "称为"), c.take(2))
        assertTrue("$c", c.indexOf("橙味") in 2..4)
    }

    // lexicon/remove.tsv, readings.tsv and misreadings.tsv: a row a kind of case
    @Test
    @Uat("PY-363")
    fun wrongFormsAreGoneAndTheirCodesGiveTheRightOnes() {
        val pinyin by lazy { EngineReplay() }
        // the wrong form may still be put together from its characters, after it
        fun EngineReplay.gives(keys: String, right: String) = assertEquals(keys, right, typed(keys).firstOrNull())
        assertRows(
            listOf(
                "a typo once first at its code" to { assertFalse("自已" in pinyin.typed("ziyi").take(5)) },
                "a typo of another code, which now gives the right form" to { pinyin.gives("cuobujifang", "猝不及防") },
                "a reading put right" to { pinyin.gives("xuefolan", "雪佛兰") },
                "a word read two ways, by either" to { listOf("gana", "jiana").forEach { pinyin.gives(it, "戛纳") } },
                "五笔: the table's own typo, its right form at its own code" to {
                    with(EngineReplay(im = InputMethodCatalog.WUBI)) {
                        assertFalse("拚搏" in typed("rcrg"))
                        assertTrue("拼搏" in typed("rurg"))
                    }
                },
                "五笔拼音: its pinyin entries too" to {
                    with(EngineReplay(im = InputMethodCatalog.WUBI_PINYIN)) { assertFalse("丰富多采" in typed("fengfuduocai")) }
                },
            ),
            { it.first },
        ) { it.second() }
    }

    // lexicon/char-readings.tsv, and misreadings.tsv's characters
    @Test
    @Uat("PY-363")
    fun aCharactersReadingsAreTodays() = with(EngineReplay()) {
        assertFalse("被" in typed("pi"))
        typed("ga").let { assertTrue("$it", it.indexOf("嘎") in 0..<it.indexOf("夹")) }
        typed("en").let { assertTrue("$it", it.indexOf("嗯") in 0..<it.indexOf("唔")) }
        assertEquals(listOf("ńg", ""), listOf(readingOf("唔"), readingOf("嗯")))
        typed("le")
        assertEquals("lei", readingOf("嘞"))
        typed("wu")
        assertEquals("", readingOf("唔"))
    }

    // lexicon/apart.tsv's rules are broad, and together.tsv keeps the pairs of them with a plain use: at each level no
    // fewer come first than the same engine has with no such cuts (468 and 470, of the 573 then here), but for the sentences
    // of a pair read and left cut (`cut`)
    @Test
    @Uat("PY-37")
    fun whatIsSaidNearTheVulgarWordsComesFirstAsBefore() {
        val (said, cut) = File("data/pinyin-near-vulgar.tsv").readLines().filter { it.isNotBlank() && !it.startsWith("#") }.map { it.split('\t') }
            .partition { it[2] == "plain" }
        // a tag changed or an easy sentence added is seen here
        assertEquals(575 to 38, said.size to cut.size)
        val rows = listOf(ModelLevel.LOW to 468, ModelLevel.HIGH to 470).flatMap { (level, atLeast) ->
            val replay by lazy { EngineReplay().apply { engines.settings = engines.settings.copy(modelLevel = level) } }
            val first = "$level: at least $atLeast of ${said.size} first" to {
                // what came first instead
                val lost = said.map { (keys, text, _) -> text to replay.typed(keys).firstOrNull() }.filter { (text, first) -> text != first }
                assertTrue("${said.size - lost.size} first; not: $lost", said.size - lost.size >= atLeast)
            }
            // the count does not tell these lost: 鸡八 is coarse alone, not in a count or a price
            listOf(first) + listOf("小鸡八只", "一只鸡八元").map { text ->
                "$level: $text" to {
                    replay.typed(said.single { it[1] == text }[0])
                    replay.expectOnFirstPage(text)
                }
            }
        }
        assertRows(rows, { it.first }) { it.second() }
    }

    @Test
    @Uat("WD-06")
    fun aWordBlockedInTheSettingsIsNoCandidate() = with(EngineReplay()) {
        assertTrue(engines.blockWord("时间", "shi jian"))
        assertTrue(listed(UserWord.Kind.BLOCKED).toString(), "时间" in listed(UserWord.Kind.BLOCKED))
        assertFalse("时间" in typed("shijian"))
    }

    @Test
    @Uat("WD-07")
    fun aBlockedWordRestoredIsBack() = with(EngineReplay()) {
        type("shijian")
        engines.learning(im, LearningOp.Block(candidates.indexOf("时间"), "时间"))
        val blocked = engines.userWords(UserWord.Kind.BLOCKED)
        assertEquals(listOf("时间"), blocked.map { it.text })
        assertFalse("时间" in typed("shijian"))
        // 恢复显示 on the list: the blocked word removed
        engines.removeWords(blocked)
        assertTrue(listed(UserWord.Kind.BLOCKED).isEmpty())
        assertTrue("时间" in typed("shijian"))
    }

    @Test
    @Uat("WD-08")
    fun aLearnedWordDeletedIsGone() = with(EngineReplay()) {
        learnWangXiaoming()
        val learned = engines.userWords(UserWord.Kind.LEARNED).filter { it.text == "汪小明" }
        assertEquals(1, learned.size)
        engines.removeWords(learned)
        assertFalse("汪小明" in listed(UserWord.Kind.LEARNED))
        val name = wangXiaoming()
        assertEquals("王小明", name.first())
        assertFalse("汪小明" in name)
        assertFalse("汪小明" in typed("wxm"))
    }

    @Test
    @Uat("WD-08b")
    fun aLearnedWordDeletedIsNotLearnedAgainTypedRoundAfterRound() = with(EngineReplay()) {
        val before = typed("mohou").first()
        fun apart() {
            typed("mohou")
            pick("莫")
            pick("猴")
        }
        apart()
        typed("mohou")
        pick("莫猴")
        val learned = engines.userWords(UserWord.Kind.LEARNED).filter { it.text == "莫猴" }
        assertEquals(1, learned.size)
        engines.removeWords(learned)
        for (round in 1..5) {
            assertEquals("round $round", before, typed("mohou").first())
            assertFalse("round $round", "莫猴" in candidates)
            assertFalse("round $round", "莫猴" in listed(UserWord.Kind.LEARNED))
            apart()
        }
    }

    @Test
    @Uat("WD-09")
    fun aWordListImportedIntoTheUserDictionary() = with(EngineReplay()) {
        val done = engines.importWords(lines("userwords.txt"), "userwords.txt")
        assertEquals("$done", ImportLayer.Imported(added = 0, blocked = 1, unread = 0, imported = 2), done.copy(learned = 0))
        assertEquals(listOf("马上就好"), listed(UserWord.Kind.BLOCKED))
        val batch = engines.importBatches().single()
        assertEquals("userwords.txt", batch.file)
        assertEquals(setOf("幽默测试", "蓝鲸花园"), engines.importedWords(batch.id).map { it.text }.toSet())
    }

    @Test
    @Uat("WD-09b")
    fun aThousandWordsImportedIntoTheUserDictionary() = with(EngineReplay()) {
        val done = engines.importWords(lines("big-words.txt"), "big-words.txt")
        assertEquals("$done", 1001, done.imported)
        val batch = engines.importBatches().single()
        assertEquals("big-words.txt", batch.file)
        assertEquals("$batch", 1001, batch.left)
    }

    @Test
    @Uat("WD-10")
    fun anExportImportedElsewhereHasTheAddedBlockedAndLearned() {
        val copy = with(EngineReplay()) {
            learnWangXiaoming()
            assertTrue(engines.addWord("蓝鲸花园", "lan jing hua yuan"))
            assertTrue(engines.blockWord("时间", "shi jian"))
            // 导出: the learning as a backup's bytes (the .fxlb the page saves)
            (engines.learning(null, BackupOp.Copy) as BackupResult).bytes!!
        }
        with(EngineReplay()) {
            // picked, it is a backup: its head (source, date) for the confirmation, not 并入哪个词库
            assertNotNull((engines.learning(null, BackupOp.Peek(copy)) as BackupResult).head)
            assertTrue((engines.learning(null, BackupOp.Restore(copy)) as BackupResult).ok)
            assertEquals(listOf("蓝鲸花园"), listed(UserWord.Kind.ADDED))
            assertEquals(listOf("时间"), listed(UserWord.Kind.BLOCKED))
            assertTrue("汪小明" in listed(UserWord.Kind.LEARNED))
            assertEquals(1, engines.userWordCounts()[UserWord.Kind.ADDED])
            assertEquals("汪小明", wangXiaoming().first())
        }
    }

    // more learned words than one absorb's chunk (200): every one the user's, the last chunk's too
    @Test
    @Uat("WD-10b")
    fun anExportOfManyLearnedWordsIsLearnedWhole() = with(EngineReplay()) {
        val words = lines("big-words.txt").take(500).map { it.split(' ', limit = 2) }.toList()
        // as an export writes them: its mark first, then a learned word a line with its count
        val export = sequenceOf("# youmo-words 1") +
            words.asSequence().map { (text, pinyin) -> "~ $text ${pinyin.replace(' ', '\'')} 3" }
        assertEquals(500, engines.importWords(export, "youmo-words.txt").learned)
        val learned = listed(UserWord.Kind.LEARNED).toSet()
        for (i in listOf(0, 200, 499)) {
            val (text, pinyin) = words[i]
            assertTrue("$text learned", text in learned)
            focus("")
            type(pinyin.replace(" ", ""))
            expectFirst(text)
        }
    }

    @Test
    @Uat("WD-10a")
    fun aBackupKeepsTheImportedBatch() {
        val copy = with(EngineReplay()) {
            assertEquals(1001, engines.importWords(lines("big-words.txt"), "big-words.txt").imported)
            (engines.learning(null, BackupOp.Copy) as BackupResult).bytes!!
        }
        with(EngineReplay()) {
            assertTrue((engines.learning(null, BackupOp.Restore(copy)) as BackupResult).ok)
            val batch = engines.importBatches().single()
            assertEquals("big-words.txt", batch.file)
            assertEquals(1001, batch.left)
            // 撤掉这批 still works on it
            assertEquals(1001, engines.dropImport(batch.id))
            assertTrue(engines.importBatches().isEmpty())
        }
    }

    @Test
    @Uat("WD-14b")
    fun aDictFileIntoTheUserDictionaryRanksBecomesYoursDroppedAndUndone() = with(EngineReplay()) {
        val dict = File(UatEngines.tempDir("uat-dict"), "extra.txt").also { ImportedText.libimeAsDictionary(UatEngines.fixture("extra.dict"), it) }.readLines()
        assertEquals(2, engines.importWords(dict.asSequence(), "extra.dict").imported)
        assertEquals(2, engines.importBatches().single().left)
        val c1 = typed("congjing")
        assertEquals("first $c1", listOf("从警", "琮璟"), c1.take(2))
        pick("琮璟")
        val c2 = typed("congjing")
        assertEquals("second $c2", "琮璟", c2[1])
        pick("琮璟")
        assertEquals("third", "琮璟", typed("congjing").first())
        assertTrue("琮璟" in listed(UserWord.Kind.LEARNED))
        val batch = engines.importBatches().single()
        assertEquals("1 个词还不是你的", 1, batch.left)
        assertEquals(1, engines.dropImport(batch.id))
        assertTrue(engines.importBatches().isEmpty())
        assertFalse("骁骎" in typed("xiaoqin"))
        assertTrue("琮璟" in typed("congjing"))
        focus("")
        assertEquals(1, engines.importWords(dict.asSequence(), "extra.dict").imported)
        val again = engines.importBatches().single()
        assertEquals(1, engines.dropImport(again.id))
        // 撤销 on the bar
        assertTrue(engines.restoreImport(again.id))
        assertEquals(listOf("extra.dict"), engines.importBatches().map { it.file })
        assertTrue("骁骎" in typed("xiaoqin"))
    }

    // into the user dictionary a .scel is read straight to word-list lines; into the base it is converted first
    @Test
    @Uat("WD-14z")
    fun aScelFileIntoTheUserDictionaryIsImportedWords() = with(EngineReplay()) {
        val lines = ImportedText.scelLines(UatEngines.fixture("scel/extra.scel").readBytes())
        assertEquals(2, engines.importWords(lines.asSequence(), "extra.scel").imported)
        val batch = engines.importBatches().single()
        assertEquals("extra.scel", batch.file)
        assertEquals(setOf("骁骎", "琮璟"), engines.importedWords(batch.id).map { it.text }.toSet())
        val c = typed("congjing")
        assertEquals("congjing $c", listOf("从警", "琮璟"), c.take(2))
    }

    @Test
    @Uat("WD-16")
    fun aPhraseOfTwoLines() = with(EngineReplay()) {
        UatEngines.phrases = CustomPhrases.format(listOf(CustomPhrases.Phrase("qm", 1, "张三\n138 0000 0000")))
        engines.reload()
        type("qm")
        space()
        expectText("张三\n138 0000 0000")
    }

    // a WD-19 row: the input method, dz as its keyboard types it, where the phrase at 1 is among the candidates
    private data class PhraseCase(val im: String, val keys: String, val expectedIndex: Int)

    private fun dz(letters: NineKeyLetters) = "dz".map(letters::key).joinToString("")

    @Test
    @Uat("WD-19")
    fun aPhraseOnEveryKeyboard() = assertRows(
        listOf(
            PhraseCase(InputMethodCatalog.PINYIN, EngineReplay.nineKeys("39"), 0) to "pinyin's nine keys: first, as on the 26 keys",
            PhraseCase(InputMethodCatalog.PINYIN, dz(NineKeyLetters.G14), 0) to "the 14 keys: their codes reach the same phrase",
            PhraseCase(InputMethodCatalog.SHUANGPIN, "dz", 0) to "双拼 on the full keyboard: first",
            PhraseCase(InputMethodCatalog.SHUANGPIN, dz(NineKeyLetters.G18), 0) to "双拼's 18 keys: their codes reach it",
            PhraseCase(InputMethodCatalog.SHUANGPIN, dz(NineKeyLetters.NINE_SP), 0) to "九键双拼: its codes reach it",
            PhraseCase(InputMethodCatalog.WUBI, "dz", 1) to "a table: after the code's own first, never first",
            PhraseCase(InputMethodCatalog.ENGLISH, "dz", 1) to "English: after the word typed, which space still commits",
        ),
        { it.second },
    ) { (case, _) ->
        // each row its own replay: one row's switch and commit are not the next one's state
        with(EngineReplay(im = case.im)) {
            UatEngines.phrases = "dz,1=北京市海淀区\n"
            engines.reload()
            focus("")
            type(case.keys)
            assertEquals("${case.im}: ${candidates.take(4)}", case.expectedIndex, candidates.indexOf("北京市海淀区"))
            pick("北京市海淀区")
            expectText("北京市海淀区")
        }
    }

    @Test
    @Uat("WD-22")
    fun aPinUndoneInOneStep() = with(EngineReplay()) {
        type("shi")
        val before = candidates
        val c = before[4]
        engines.learning(im, LearningOp.Pin(4, c))
        assertEquals(c, typed("shi").first())
        val pins = engines.learning(null, LearningOp.ListItems(LearningOp.Listed.PINS)) as LearningResult.Listed
        assertEquals(listOf(c), pins.items.map { it.text })
        // 取消固定 in its confirmation
        engines.learning(null, LearningOp.RemoveItems(pins.items))
        assertTrue((engines.learning(null, LearningOp.ListItems(LearningOp.Listed.PINS)) as LearningResult.Listed).items.isEmpty())
        assertEquals(before.first(), typed("shi").first())
    }

    @Test
    @Uat("WD-25")
    fun clearingTheLearnedKeepsYourWordsUnlessAll() = with(EngineReplay()) {
        val fresh = taDl("点了").first()
        taDl("点了")
        learnWangXiaoming()
        focus("")
        type("shi")
        val c = candidates[4]
        engines.learning(im, LearningOp.Pin(4, c))
        focus("")
        type("shi")
        engines.learning(im, LearningOp.Block(candidates.indexOf("是"), "是"))
        focus("")
        ime(InputMethodCatalog.WUBI)
        type("fghy")
        engines.learning(im, LearningOp.Block(candidates.indexOf("寸"), "寸"))
        focus("")
        ime(InputMethodCatalog.PINYIN)

        assertTrue(engines.learning(null, LearningOp.ClearLearned(all = false)) is LearningResult.Cleared)
        assertEquals(fresh, taDl(null).first())
        focus("")
        commit("。")
        type("wxm")
        assertTrue("wxm $candidates", "汪小明" in candidates)
        val shi = typed("shi")
        assertEquals(c, shi.first())
        assertFalse("是" in shi)

        assertTrue(engines.learning(null, LearningOp.ClearLearned(all = true)) is LearningResult.Cleared)
        val name = wangXiaoming()
        assertEquals("王小明", name.first())
        assertFalse("汪小明" in name)
        val shi2 = typed("shi")
        // the block cleared: 是 back; the pin cleared: C no longer first, unless C is 是 itself
        assertTrue("是 not back: shi $shi2", "是" in shi2)
        assertTrue("$c still pinned: shi $shi2", c == "是" || shi2.first() != c)
        focus("")
        ime(InputMethodCatalog.WUBI)
        type("fghy")
        expectAmong("寸")
    }

    @Test
    @Uat("WD-33")
    fun aPhraseAlreadyBeforeDoesNotMoveTheNextUp() = with(EngineReplay()) {
        UatEngines.phrases = "nihao,2=你好\nnihao,3=您好呀\n"
        engines.reload()
        type("nihao")
        assertEquals("nihao $candidates", 1, candidates.count { it == "你好" })
        assertEquals("nihao $candidates", "您好呀", candidates[2])
    }

    // 常用词: 米字旁 → 米、糸 and 中华人民共和国 → 中国 as the settings page saves them
    private fun EngineReplay.commonWords(text: String) {
        UatEngines.commonWords = text
        engines.reload()
    }

    private val miZiPang = "米字旁[mi'zi'pang]\t米\t糸\n中华人民共和国[zhong'hua'ren'min'gong'he'guo]\t中国\n"

    @Test
    @Uat("WD-39")
    fun aCommonWordsReplacementsFirstByItsPinyinInitialsAndFirstThree() = with(EngineReplay()) {
        commonWords(miZiPang)
        for (keys in listOf("mizipang", "mzp")) {
            val shown = typed(keys)
            assertEquals("$keys $shown", listOf("米", "糸"), shown.take(2))
        }
        // the word itself after them as ever (no dictionary word of mzp: its initials alone offer it none)
        assertTrue("米字旁" in typed("mizipang"))
        // its first three: the replacement alone, the word not typed whole
        assertEquals("中国", typed("zhonghuaren").first())
        focus("")
        type("mzp")
        space()
        expectText("米")
    }

    @Test
    @Uat("WD-40")
    fun aCommonWordOnTheNineAnd14KeysAndInShuangpin() = assertRows(
        listOf(
            InputMethodCatalog.PINYIN to EngineReplay.nineKeys("697"),
            InputMethodCatalog.PINYIN to "mzp".map(NineKeyLetters.G14::key).joinToString(""),
            // 自然码: pang is ph
            InputMethodCatalog.SHUANGPIN to "miziph",
        ),
        { "${it.first} ${it.second}" },
    ) { (im, keys) ->
        with(EngineReplay(im = im)) {
            commonWords(miZiPang)
            focus("")
            type(keys)
            assertEquals("$im $keys ${candidates.take(3)}", "米", candidates.first())
        }
    }

    @Test
    @Uat("WD-41")
    fun commonWordsOfOneKeyBeforeAPinNoneForAPart() = with(EngineReplay()) {
        commonWords("米字旁[mi'zi'pang]\t米\n木字旁[mu'zi'pang]\t木\n")
        type("mzp")
        val pinned = candidates.drop(2).first()
        engines.learning(im, LearningOp.Pin(candidates.indexOf(pinned), pinned))
        assertEquals(listOf("米", "木", pinned), typed("mzp").take(3))
        val part = typed("mizipan")
        assertTrue("mizipan $part", "米" !in part.take(1) && "木" !in part.take(2))
        // nothing of the common words' placed: the list is the one without them
        commonWords("")
        assertEquals(typed("mizipan"), part)
    }

    @Test
    @Uat("WD-83")
    fun aPhraseKeepsItsPlaceAfterAWordOverPartOfTheKeys() = with(EngineReplay()) {
        UatEngines.phrases = "tianqibucuo,7=测试短语\n"
        engines.reload()
        type("tianqibucuo")
        assertTrue("tianqibucuo $candidates", "天气" in candidates.take(6))
        assertEquals("tianqibucuo $candidates", "测试短语", candidates[6])
    }
}
