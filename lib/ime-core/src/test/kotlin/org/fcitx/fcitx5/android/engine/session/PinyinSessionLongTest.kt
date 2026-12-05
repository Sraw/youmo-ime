/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.data.pinyinDataOf
import org.fcitx.fcitx5.android.engine.learn.ImportedWords
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.ImportUndo
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.learn.control.LearningMenu
import org.fcitx.fcitx5.android.engine.learn.import
import org.fcitx.fcitx5.android.engine.phrase.CommonWordBook
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.phrase.PhraseBook
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.T9Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.session.Action.Pick
import org.fcitx.fcitx5.android.engine.session.Action.Pin
import org.fcitx.fcitx5.android.engine.session.Action.Reset
import org.fcitx.fcitx5.android.engine.user.LongCompletions
import org.fcitx.fcitx5.android.engine.user.LongWords
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

/** 长句联想: a sentence of the user's dictionary offered whole once the input reads its first syllables. */
class PinyinSessionLongTest {

    private val data = pinyinDataOf(
        Triple("苍茫", "cang mang", -4f), Triple("苍", "cang", -5f), Triple("茫", "mang", -5f), Triple("的", "de", -2f),
        Triple("得", "de", -3f), Triple("天", "tian", -3f), Triple("天涯", "tian ya", -4f), Triple("涯", "ya", -5f),
        Triple("是", "shi", -2f), Triple("我", "wo", -2f), Triple("爱", "ai", -3f), Triple("觉得", "jue de", -3f),
        Triple("我觉得", "wo jue de", -3.5f), Triple("空", "kong", -4f), Triple("地", "di", -3f),
        // the dictionary's own long word: no one's sentence
        Triple("苍茫的天地之间", "cang mang de tian di zhi jian", -9f),
    )

    private val song = entry("苍茫的天涯是我的爱", "cang mang de tian ya shi wo de ai")

    private fun entry(text: String, reading: String) = UserModel.Entry(text, reading.split(' ').map(Syllables::id).toIntArray())

    private fun session(learner: Learner, segmenter: Segmenter = PinyinSegmenter(), spell: Boolean = false, kind: String = Kinds.FULL) =
        PinyinSession(
            data, segmenter, spell = spell, pageSize = 20, prediction = false, user = learner.model, learnTo = learner.learnTo(kind), addedWords = { setOf(song.text) },
            block = { learner.model.block(it) },
        )

    private fun added(vararg entries: UserModel.Entry) = Learner(data).also { l -> entries.forEach { l.model.listByHand(it) } }

    private fun Session.shown(keys: String): List<String> {
        keys.forEach { apply(Key(it)) }
        return candidates(0, 20).map { it.text }
    }

    private fun Session.page(keys: String) = shown(keys).also { apply(Reset) }

    @Test
    @Uat("PY-170")
    fun aSentenceAddedByHandIsSecondOnceThreeSyllablesAreTyped() {
        val s = session(added(song))
        assertFalse("two syllables are too common a start", song.text in s.page("cangmang"))
        assertEquals(song.text, s.page("cangmangde")[1])
        // the last one begun
        assertEquals(song.text, s.page("cangmangdeti")[1])
        assertEquals(song.text, s.page("cangmangdetianyashi")[1])
        // typed whole it is the decoder's, once
        assertEquals(1, s.page("cangmangdetianyashiwodeai").count { it == song.text })
        // the dictionary's own long word never comes so
        assertFalse("苍茫的天地之间" in s.page("cangmangdeti"))
    }

    @Test
    @Uat("PY-171")
    fun byInitialsAloneItTakesFour() {
        val s = session(added(song))
        assertFalse(song.text in s.page("cmd"))
        s.page("cmdt").let { assertEquals("$it", song.text, it[1]) }
        // typed in full but the last: three are enough
        s.page("cangmangd").let { assertEquals("$it", song.text, it[1]) }
    }

    // 简拼 off: initials alone offer no sentence; the last syllable begun still does
    @Test
    fun withAbbreviationsOffOnlyTheLastMayBeAnInitial() {
        val s = session(added(song), PinyinSegmenter(initialsAlone = false))
        assertFalse(song.text in s.page("cmdt"))
        s.page("cangmangd").let { assertEquals("$it", song.text, it[1]) }
    }

    @Test
    fun whetherAnEntryAddedByHandIsOffered() = assertRows(
        "four characters are no sentence" to {
            val four = entry("苍茫的天", "cang mang de tian")
            assertFalse(four.text in session(added(four)).page("cangmangde"))
        },
        "a dictionary word added by hand is the user's" to {
            val base = entry("苍茫的天地之间", "cang mang de tian di zhi jian")
            assertEquals(base.text, session(added(base)).page("cangmangde")[1])
        },
        "not where glided" to {
            val s = session(added(song))
            "cangmangde".forEach { s.apply(Key(it, glided = true)) }
            assertFalse(song.text in s.candidates(0, 20).map { it.text })
        },
    )

    @Test
    fun fuzzyAsSetButNoSlippedKey() {
        assertEquals(song.text, session(added(song), PinyinSegmenter(setOf(Fuzzy.AN_ANG))).page("canmangde")[1])
        assertFalse(song.text in session(added(song)).page("canmangde"))
        val slips = session(added(song), PinyinSegmenter(neighbours = true))
        assertEquals(song.text, slips.page("cangmangdeti")[1])
        assertFalse(song.text in slips.page("cangmangfeti"))
    }

    @Test
    @Uat("PY-172")
    fun notWhereNothingIsLearnedNorBlocked() {
        val learner = added(song)
        val s = session(learner)
        s.learning = false
        assertFalse(song.text in s.page("cangmangde"))
        s.learning = true
        assertEquals(song.text, s.page("cangmangde")[1])
        learner.model.block(song)
        assertFalse(song.text in s.page("cangmangde"))
        // deleted from the list it is gone too
        val deleted = added(song).also { it.model.unlist(song) }
        assertFalse(song.text in session(deleted).page("cangmangde"))
        // the table's pinyin lookup offers none
        val lookUp = PinyinSession(data, PinyinSegmenter(), pageSize = 20, prediction = false, user = learner.model, longPhrases = false)
        learner.model.unblock(song)
        assertFalse(song.text in lookUp.page("cangmangde"))
    }

    @Test
    @Uat("PY-173")
    fun importedOnesComeAfterTheUsersOwn() {
        val learner = added(song)
        learner.model.attachImports(ImportedWords().import("苍茫的天空飘着云" to "cang mang de tian kong piao zhe yun"))
        val shown = session(learner).page("cangmangdeti")
        assertEquals(listOf(song.text, "苍茫的天空飘着云"), shown.subList(1, 3))
        // an imported one alone too
        val imported = Learner(data).also { it.model.attachImports(ImportedWords().import("苍茫的天空飘着云" to "cang mang de tian kong piao zhe yun")) }
        assertEquals("苍茫的天空飘着云", session(imported).page("cangmangde")[1])
    }

    // picked twice an imported one is the user's: before the imports, and over initials alone
    @Test
    fun anImportedOnePickedTwiceIsTheUsersTillForgotten() {
        val imported = entry("苍茫的天空飘着云", "cang mang de tian kong piao zhe yun")
        val learner = added(song)
        learner.model.attachImports(ImportedWords().import(imported.text to "cang mang de tian kong piao zhe yun"))
        val s = session(learner)
        assertFalse(imported.text in s.page("cmdt"))
        repeat(2) {
            s.shown("cangmangdeti")
            s.apply(Pick(2)).also { check(it.commit == imported.text) { "${it.commit}" } }
            s.apply(Reset)
        }
        assertTrue(imported.text in s.page("cmdt"))
        assertEquals(2, learner.model.longs.mineLong().size)
        learner.model.disown(imported)
        assertFalse(imported.text in s.page("cmdt"))
        assertTrue(imported.text in s.page("cangmangdeti"))
    }

    @Test
    fun notOnceItsImportIsUndone() {
        val imports = ImportedWords().import("苍茫的天空飘着云" to "cang mang de tian kong piao zhe yun")
        val learner = Learner(data).also { it.model.attachImports(imports) }
        val s = session(learner)
        assertEquals("苍茫的天空飘着云", s.page("cangmangde")[1])
        assertTrue(imports.apply(ImportUndo(imports.batch(0))))
        learner.model.importsChanged()
        assertFalse("苍茫的天空飘着云" in s.page("cangmangde"))
    }

    // its place taken again after a key let it go: 撤销 of 撤掉这批, the file imported anew, imported after forgetting
    @Test
    fun backOnceItsImportIsRestored() {
        val sentence = "苍茫的天空飘着云" to "cang mang de tian kong piao zhe yun"
        fun goneThenBack(drop: (ImportedWords) -> Unit, back: (ImportedWords) -> Unit) {
            val imports = ImportedWords().import(sentence)
            val learner = Learner(data).also { it.model.attachImports(imports) }
            val s = session(learner)
            assertEquals(sentence.first, s.page("cangmangde")[1])
            drop(imports)
            learner.model.importsChanged()
            assertFalse(sentence.first in s.page("cangmangde"))
            val places = imports.places
            back(imports)
            learner.model.importsChanged()
            assertEquals(places, imports.places)
            assertEquals(sentence.first, s.page("cangmangde")[1])
        }
        goneThenBack({ assertTrue(it.apply(ImportUndo(it.batch(0)))) }, { w -> w.restore(w.batch(0)).forEach { w.apply(it) } })
        goneThenBack({ assertTrue(it.apply(ImportUndo(it.batch(0)))) }, { it.import(sentence) })
        goneThenBack({ assertTrue(it.forget(sentence.first)) }, { it.import(sentence) })
    }

    // one text in two readings is offered once, the user's
    @Test
    fun aTextIsOfferedOnce() {
        val other = entry(song.text, "cang mang de tian ya shi wo di ai")
        val learner = added(song, other)
        learner.model.attachImports(ImportedWords().import(song.text to "cang mang de tian ya shi wo de ai"))
        assertEquals(listOf(song.text), learner.model.completions(PinyinSegmenter().segment("cangmangdeti"), 8).map { it.entry.text })
        assertEquals(1, session(learner).page("cangmangde").count { it == song.text })
    }

    // a replacement first, then the decoder's first, then the sentence
    @Test
    fun aCommonWordsReplacementStaysFirst() {
        val s = PinyinSession(
            data, PinyinSegmenter(), pageSize = 20, prediction = false, user = added(song).model, learnTo = Learner(data).learnTo(),
            commonWords = CommonWordBook(CommonWords.parse("苍茫的[cang'mang'de]\t沧海\n").words),
        )
        assertEquals(listOf("沧海", "苍茫的", song.text), s.page("cangmangde").take(3))
    }

    // first under its keys, it leaves the decoder's order under longer ones as it was
    @Test
    fun firstUnderItsKeysItLeavesLongerOnesAlone() {
        val inputs = listOf("cangmangdetianyashi", "cangmangdetiandi", "cangmangdekong", "cangmangdeti")
        val fresh = session(added(song)).let { s -> inputs.map { s.page(it).first() } }
        val learner = added(song)
        val s = session(learner)
        repeat(2) {
            s.shown("cangmangde")
            s.apply(Pick(1))
            s.apply(Reset)
        }
        assertEquals(song.text, s.page("cangmangde")[0])
        assertEquals(fresh, inputs.map { s.page(it).first() })
    }

    @Test
    fun onShuangpinTheNineKeysAndTheFourteen() {
        // 自然码: cang ch, mang mh, de de, tian tm
        assertEquals(song.text, session(added(song), ShuangpinSegmenter(ShuangpinScheme.ZIRANMA), spell = true, kind = Kinds.shuangpin("Ziranma")).page("chmhde")[1])
        val nine = session(added(song), T9Segmenter(abbreviations = false), spell = true).page("226462643384")
        assertEquals("$nine", song.text, nine[1])
        val g14 = NineKeyLetters.G14
        val fourteen = session(added(song), T9Segmenter(abbreviations = false, letters = g14), spell = true).page(g14.typings("cangmangde").first())
        assertEquals("$fourteen", song.text, fourteen[1])
        // 小鹤: cang ch, mang mh, de de
        assertEquals(song.text, session(added(song), ShuangpinSegmenter(ShuangpinScheme.XIAOHE), spell = true, kind = Kinds.shuangpin("Xiaohe")).page("chmhde")[1])
    }

    // 注音: ㄘㄤ ㄇㄤ ㄉㄜ, a tone typed or not; its tone keys part the syllables
    @Test
    fun onZhuyin() {
        val codes = { z: String -> z.map { if (it in "12345") ZhuyinKeys.toneCode(it - '0') else ZhuyinKeys.symbolCode(it) }.joinToString("") }
        val s = session(added(song), T9Segmenter(abbreviations = false, letters = ZhuyinKeys.DACHEN), spell = true, kind = Kinds.ZHUYIN_DACHEN)
        assertEquals(song.text, s.page(codes("ㄘㄤㄇㄤㄉㄜ"))[1])
        assertEquals(song.text, s.page(codes("ㄘㄤ1ㄇㄤ2ㄉㄜ"))[1])
        assertEquals(song.text, s.page(codes("ㄘㄤ1ㄇㄤ2ㄉㄜ5ㄊㄧㄢ"))[1])
        // 大千's keys one symbol each: an import's start takes three, as on letters
        val learner = added(song).also { it.model.attachImports(ImportedWords().import("苍茫的天空飘着云" to "cang mang de tian kong piao zhe yun")) }
        val imports = session(learner, T9Segmenter(abbreviations = false, letters = ZhuyinKeys.DACHEN), spell = true, kind = Kinds.ZHUYIN_DACHEN)
        assertEquals(listOf(song.text, "苍茫的天空飘着云"), imports.page(codes("ㄘㄤㄇㄤㄉㄜ")).subList(1, 3))
    }

    @Test
    fun overAnInitialAloneOnlyTheUsersOwn() {
        val learner = added(song)
        val imported = "苍茫的天空飘着云"
        learner.model.attachImports(ImportedWords().import(imported to "cang mang de tian kong piao zhe yun"))
        fun found(graph: SyllableGraph) = learner.model.completions(graph, 8).map { it.entry.text }
        assertEquals(listOf(song.text, imported), found(PinyinSegmenter().segment("cangmangdeti")))
        assertEquals(listOf(song.text), found(PinyinSegmenter().segment("cmdt")))
        assertEquals(listOf(song.text), found(ShuangpinSegmenter(ShuangpinScheme.ZIRANMA).segment("cmhdetm")))
        // on the keyed keyboards an import's start takes four
        val nine = T9Segmenter(abbreviations = false)
        assertEquals(listOf(song.text), learner.model.completions(nine.segment("2264626433"), 8, importsTyped = 4).map { it.entry.text })
        assertEquals(listOf(song.text, imported), learner.model.completions(nine.segment("226462643384"), 8, importsTyped = 4).map { it.entry.text })
    }

    @Test
    @Uat("PY-174")
    fun pickedItCommitsWholeAndTwiceGoesFirst() {
        val learner = added(song)
        val s = session(learner)
        s.shown("cangmangde")
        assertEquals(song.spelled(), s.readingOf(1)?.single()?.let { Syllables.spelled(it.syllables) })
        assertEquals(LearningMenu.Reason.LONG, LearningMenu.reason(s.why(1)))
        assertTrue(s.offers(1).containsAll(listOf(Offer.FORGET, Offer.BLOCK, Offer.PIN)))
        assertEquals(song.text, s.apply(Pick(1)).commit)
        s.apply(Reset)
        assertEquals(song.text, s.page("cangmangde")[1])
        s.shown("cangmangde")
        s.apply(Pick(1))
        s.apply(Reset)
        assertEquals(song.text, s.page("cangmangde")[0])
        s.shown("cangmangde")
        assertEquals(LearningMenu.Reason.FIRST_HERE, LearningMenu.reason(s.why(0)))
        s.apply(Reset)
        // under other keys it is second still
        assertEquals(song.text, s.page("cangmangdeti")[1])
    }

    // a custom phrase keeps the place its order says; an emoji comes after the sentence
    @Test
    fun phrasesKeepTheirPlacesEmojiComeAfter() {
        fun shown(phrases: String) = PinyinSession(
            data, PinyinSegmenter(), pageSize = 20, prediction = false, user = added(song).model, learnTo = Learner(data).learnTo(),
            phraseBook = PhraseBook(CustomPhrases.parse(phrases)), emoji = { listOf("🌊") },
        ).page("cangmangde")
        shown("cangmangde,2=短语").let { assertEquals("$it", listOf("短语", song.text), it.subList(1, 3)) }
        shown("cangmangde,3=短语").let { assertEquals("$it", listOf(song.text, "短语"), it.subList(1, 3)) }
        shown("cangmangde,1=短语").let { assertEquals("$it", listOf("短语", song.text), listOf(it[0], it[2])) }
        val emoji = shown("x,1=y")
        assertEquals("$emoji", song.text, emoji[1])
        assertTrue("$emoji", emoji.indexOf("🌊") > 1)
    }

    @Test
    fun pinnedItGoesFirst() {
        val s = session(added(song))
        s.shown("cangmangde")
        assertEquals(song.text, s.apply(Pin(1)).candidates.first())
        s.apply(Reset)
        assertEquals(song.text, s.page("cangmangde")[0])
    }

    @Test
    fun afterAPiecePickedTheRestCompletes() {
        val s = session(added(song))
        val shown = s.shown("wojuedecangmangde")
        s.apply(Pick(shown.indexOf("我觉得").also { check(it >= 0) { "$shown" } }))
        val rest = s.candidates(0, 20).map { it.text }
        assertEquals("$rest", song.text, rest[1])
        assertEquals("我觉得" + song.text, s.apply(Pick(1)).commit)
    }

    // 2 000 sentences added and 100 000 imported, each key's walk bounded whatever is typed; an int a long import
    @Test
    fun aKeysWalkIsBounded() {
        // the first at 20 000 to compare and to warm up
        walkBounded(20_000)
        walkBounded(100_000)
    }

    private fun walkBounded(importedLong: Int) {
        val spellings = listOf("de", "shi", "wo", "ni", "ta", "zai", "you", "le", "bu", "ren", "yi", "ge", "zhong", "guo", "da", "xiao", "tian", "di", "shang", "xia")
        val random = Random(7)
        fun reading() = IntArray(random.nextInt(LongWords.MIN, 13)) { Syllables.id(spellings[random.nextInt(spellings.size)]) }
        fun text(n: Int) = String(CharArray(n) { '一' + random.nextInt(2000) })
        val learner = Learner(data)
        val own = List(2000) { reading().let { r -> UserModel.Entry(text(r.size), r) } }
        own.forEach { learner.model.listByHand(it) }
        val imports = ImportedWords()
        val incoming = List(importedLong) { reading().let { r -> text(r.size) to Syllables.spelled(r) } }
        imports.import(*incoming.toTypedArray())
        learner.model.attachImports(imports)
        val heap = Runtime.getRuntime()
        fun used(): Long {
            repeat(3) { System.gc() }
            return heap.totalMemory() - heap.freeMemory()
        }
        val before = used()
        val mineMs = System.nanoTime().let { t -> learner.model.longs.mineLong().also { check(it.size > 0) }.let { (System.nanoTime() - t) / 1e6 } }
        val built = System.nanoTime()
        val trees = learner.model.longs.mineLong() to learner.model.longs.importLong()
        val buildMs = (System.nanoTime() - built) / 1e6
        val treesKb = (used() - before) / 1024
        // built again warm, as the first is mostly the JIT's
        val warmMs = (1..3).map { System.nanoTime().let { t -> LongCompletions(learner.model).importLong().let { (System.nanoTime() - t) / 1e6 } } }.last()
        // a batch more merged in, not all sorted anew
        imports.import("天地之间我们一起" to "tian di zhi jian wo men yi qi")
        val merged = System.nanoTime()
        val more = learner.model.longs.importLong()!!
        val mergeMs = (System.nanoTime() - merged) / 1e6
        assertEquals(trees.second!!.size + 1, more.size)
        val segmenter = PinyinSegmenter()
        val nine = T9Segmenter(abbreviations = false)
        val inputs = listOf("deshiwo", "dswn", "zhongguoda", "nitazaiyou", "shangxiadi").map { segmenter.segment(it) } + listOf("743", "9466448").map { nine.segment(it) }
        var most = 0
        var found = 0
        repeat(200) { inputs.forEach { learner.model.completions(it, 2) } }
        val started = System.nanoTime()
        val rounds = 200
        repeat(rounds) {
            for (g in inputs) {
                found += learner.model.completions(g, 2).size
                most = maxOf(most, learner.model.longs.walked)
            }
        }
        val meanUs = (System.nanoTime() - started) / 1e3 / (rounds * inputs.size)
        println("long words, $importedLong imported: the user's built in %.1f ms, the imports' in %.1f ms (warm %.1f ms), about %d KB, a batch merged in %.1f ms; a key %.1f µs on average, at most %d walked".format(mineMs, buildMs, warmMs, treesKb, mergeMs, meanUs, most))
        assertTrue("found some", found > 0)
        // the user's own found among the imports, on the nine keys too
        fun digits(spelled: String) = spelled.filter { it != ' ' }.map { "22233344455566677778889999"[it - 'a'] }.joinToString("")
        val typed = own.first { e -> own.count { it.syllables.take(4) == e.syllables.take(4) } == 1 }
        val start = Syllables.spelled(typed.syllables, 0, 4)
        assertTrue(typed.text in learner.model.completions(segmenter.segment(start.replace(" ", "'")), 2).map { it.entry.text })
        assertTrue(typed.text in learner.model.completions(nine.segment(digits(start)), 2, importsTyped = 4).map { it.entry.text })
        assertTrue("walked $most", most <= 2 * (LongWords.MAX_WALKED + 1))
        // generous for a busy CI box; the budget is 20 µs a key, 5 MB and 15 ms a build on a desktop
        assertTrue("mean $meanUs µs", meanUs < 2000)
        assertTrue("$treesKb KB", treesKb < 16 * 1024)
        // a withdrawn batch is let go
        assertTrue(imports.apply(ImportUndo(imports.batch(0))))
        learner.model.importsChanged()
        assertEquals(1, learner.model.longs.importLong()!!.size)
    }
}
