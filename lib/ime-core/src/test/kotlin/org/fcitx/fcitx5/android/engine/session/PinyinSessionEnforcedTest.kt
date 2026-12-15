/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.engine.data.pinyinDataOf
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession.Companion.NO_PIECE
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.rerank.SentencePicker
import org.fcitx.fcitx5.android.engine.session.Action.Context
import org.fcitx.fcitx5.android.engine.session.Action.Demote
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.session.Action.Pin
import org.fcitx.fcitx5.android.engine.session.Action.Reset
import org.fcitx.fcitx5.android.engine.session.Action.Select
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the user's sentences keep: their firsts, pins and words added by hand in the decoder's sentences. */
class PinyinSessionEnforcedTest {

    private val data = pinyinDataOf(
        Triple("我", "wo", -1f), Triple("喔", "wo", -4f), Triple("知道", "zhi dao", -1.5f), Triple("指导", "zhi dao", -3f),
        Triple("了", "le", -1.5f), Triple("老师", "lao shi", -2f), Triple("知道了", "zhi dao le", -2.5f),
        Triple("王", "wang", -2f), Triple("往", "wang", -2.5f), Triple("忘", "wang", -3f), Triple("汪", "wang", -4f),
        Triple("小明", "xiao ming", -2f), Triple("王小明", "wang xiao ming", -1.5f), Triple("吃饭", "chi fan", -2f),
        Triple("的", "de", -1f), Triple("得", "de", -3f), Triple("书", "shu", -2f),
    )
    private val learner = Learner(data)

    private fun session(user: UserModel = learner.model, added: Set<String> = emptySet()) =
        PinyinSession(data, PinyinSegmenter(), pageSize = 20, prediction = false, user = user, learnTo = learner.learnTo(), addedWords = { added })

    private val session = session()

    private fun Session.type(keys: String): Snapshot = keys.map { apply(Key(it)) }.lastOrNull() ?: apply(Action.Ink(NO_PIECE))

    private fun Session.pick(keys: String, text: String) {
        val shown = type(keys).candidates
        assertTrue("$text in $shown", text in shown)
        apply(Select(shown.indexOf(text)))
    }

    // sentence.txt: 我 → 指导 twice makes wozhidao 我指导, its score the decoder's
    @Test
    fun aFirstAfterItsWordIsKeptInSentences() {
        assertEquals("我知道", session.type("wozhidao").candidates.first())
        session.apply(Reset)
        repeat(2) {
            session.apply(Context("我"))
            session.pick("zhidao", "指导")
        }
        session.apply(Reset)
        assertEquals("我指导", session.type("wozhidao").candidates.first())
        session.apply(Reset)
        assertEquals("喔知道", session.type("wozhidao").candidates.firstOrNull { it.startsWith("喔") })
        session.apply(Reset)
        assertEquals("老师知道了", session.type("laoshizhidaole").candidates.first())
    }

    @Test
    fun aPinIsKeptInSentencesAfterAnyWord() {
        session.apply(Pin(session.type("zhidao").candidates.indexOf("指导")))
        session.apply(Reset)
        assertEquals("我指导", session.type("wozhidao").candidates.first())
        session.apply(Reset)
        assertEquals("喔指导", session.type("wozhidao").candidates.firstOrNull { it.startsWith("喔") })
    }

    @Test
    fun aPinIsKeptInSentencesTypedWithASeparator() {
        session.apply(Pin(session.type("zhidao").candidates.indexOf("指导")))
        session.apply(Reset)
        assertEquals("我指导", session.type("wo'zhidao").candidates.first())
    }

    // a character pinned is first alone, the sentence's to read in a sentence
    @Test
    fun aCharacterPinnedIsNotKeptInSentences() {
        session.apply(Pin(session.type("de").candidates.indexOf("得")))
        session.apply(Reset)
        assertEquals("得", session.type("de").candidates.first())
        session.apply(Reset)
        assertEquals("我的书", session.type("wodeshu").candidates.first())
    }

    // 过西 pinned reads guoxian as guo xi an, the decoder's first 过先 guo xian, so 过西安 waits
    // with the rest; typed guo'xi'an, the decoder's first is split so too, and it leads
    @Test
    fun aSentenceWithTheWordSplitOtherwiseWaitsUntilTypedSo() {
        val data = pinyinDataOf(
            Triple("过", "guo", -1f), Triple("先", "xian", -1f), Triple("西", "xi", -2f), Triple("安", "an", -2f), Triple("过西", "guo xi", -4f),
        )
        val learner = Learner(data)
        val s = PinyinSession(data, PinyinSegmenter(), pageSize = 20, prediction = false, user = learner.model, learnTo = learner.learnTo())
        val before = s.type("guoxian").candidates.also { s.apply(Reset) }
        s.apply(Pin(s.type("guoxi").candidates.indexOf("过西")))
        s.apply(Reset)
        val after = s.type("guoxian").candidates.also { s.apply(Reset) }
        assertEquals(after.toString(), before.first(), after.first())
        val typed = s.type("guo'xi'an").candidates
        assertEquals(typed.toString(), "过西安", typed.first())
    }

    // 西安 pinned reads xian as xi an, its ends on the decoder's first 先吗's: put in, it still goes after that one
    @Test
    fun aSentencePutInSplitOtherwiseGoesAfterTheOneItWasMadeOf() {
        val data = pinyinDataOf(Triple("先", "xian", -1f), Triple("西", "xi", -2f), Triple("安", "an", -2f), Triple("西安", "xi an", -4f), Triple("吗", "ma", -1f))
        val learner = Learner(data)
        val s = PinyinSession(data, PinyinSegmenter(), pageSize = 20, prediction = false, user = learner.model, learnTo = learner.learnTo())
        s.apply(Pin(s.type("xian").candidates.indexOf("西安")))
        s.apply(Reset)
        val shown = s.type("xianma").candidates
        assertEquals(shown.toString(), "先吗", shown.first())
    }

    // the decoder reads 王小明 listed by hand first itself: the list is its own, as without the word kept
    @Test
    fun whereTheDecoderReadsTheWordFirstNothingIsPutIn() {
        val data = pinyinDataOf(
            Triple("王", "wang", -2f), Triple("往", "wang", -2.5f), Triple("网", "wang", -2.6f), Triple("汪", "wang", -2.7f),
            Triple("小", "xiao", -5f), Triple("明", "ming", -5f), Triple("了", "le", -1.5f), Triple("乐", "le", -3f),
        )
        fun session(added: Set<String>): PinyinSession {
            val model = UserModel(data.dictionary, data.vocabulary, index = data.wordIndex)
            model.listByHand(UserModel.Entry("王小明", intArrayOf(Syllables.id("wang"), Syllables.id("xiao"), Syllables.id("ming"))))
            return PinyinSession(data, PinyinSegmenter(), pageSize = 20, prediction = false, user = model, learnTo = Learner(data).learnTo(), addedWords = { added })
        }
        val own = session(emptySet()).type("wangxiaomingle").candidates
        val kept = session(setOf("王小明")).type("wangxiaomingle").candidates
        assertEquals(own.toString(), "王小明了", own.first())
        assertEquals(own.filter { it.length == 4 }, kept.filter { it.length == 4 })
    }

    // the sentences the pin makes the same are taken of more of the decoder's: two go first, as many as before after
    @Test
    fun aPinPutsTwoSentencesFirstAndAsManyAsBeforeAfter() {
        val many = pinyinDataOf(
            Triple("我", "wo", -1f), Triple("喔", "wo", -2f), Triple("握", "wo", -2.2f), Triple("窝", "wo", -2.4f), Triple("沃", "wo", -2.6f),
            Triple("知道", "zhi dao", -1f), Triple("指导", "zhi dao", -1.5f), Triple("之道", "zhi dao", -1.6f),
        )
        val learner = Learner(many)
        val s = PinyinSession(many, PinyinSegmenter(), pageSize = 20, prediction = false, user = learner.model, learnTo = learner.learnTo())
        fun sentences() = s.type("wozhidao").candidates.filter { it.length == 3 }.also { s.apply(Reset) }
        val before = sentences()
        s.apply(Pin(s.type("zhidao").candidates.indexOf("指导")))
        s.apply(Reset)
        val pinned = sentences()
        // a pin is the user's choice, no ban on the keys' other readings
        assertEquals(pinned.toString(), before.size + HabitOrder.PUT_FIRST, pinned.size)
        assertTrue(pinned.toString(), pinned.take(HabitOrder.PUT_FIRST).all { it.endsWith("指导") })
        assertTrue(pinned.toString(), "我知道" in pinned.drop(HabitOrder.PUT_FIRST))
    }

    /** 油墨后 added by hand left 幽默后 nowhere on youmohou: every sentence was made it. A sentence model picks among the ones after it. */
    @Test
    fun aWordAddedByHandOverTheWholeInputLeavesItsHomophonesShown() {
        val alone = pinyinDataOf(Triple("王", "wang", -2f), Triple("汪", "wang", -4f), Triple("小明", "xiao ming", -2f))
        val model = UserModel(alone.dictionary, alone.vocabulary, index = alone.wordIndex)
        model.listByHand(UserModel.Entry("汪小明", intArrayOf(Syllables.id("wang"), Syllables.id("xiao"), Syllables.id("ming"))))
        val picker = SentencePicker { _, readings, _ -> readings.indexOf("王小明").coerceAtLeast(0) }
        for (reranker in listOf(null, picker)) {
            val s = PinyinSession(alone, PinyinSegmenter(), pageSize = 20, prediction = false, user = model, learnTo = Learner(alone).learnTo(), addedWords = { setOf("汪小明") }, reranker = reranker)
            val shown = s.type("wangxiaoming").candidates
            assertEquals(shown.toString(), "汪小明", shown.first())
            assertTrue(shown.toString(), "王小明" in shown)
            if (reranker != null) assertEquals(shown.toString(), "王小明", shown[1])
        }
    }

    @Test
    fun aWordAddedByHandAloneOverItsKeysIsKept() {
        val alone = pinyinDataOf(Triple("王", "wang", -2f), Triple("汪", "wang", -4f), Triple("小明", "xiao ming", -2f), Triple("吃饭", "chi fan", -2f))
        val model = UserModel(alone.dictionary, alone.vocabulary, index = alone.wordIndex)
        model.listByHand(UserModel.Entry("汪小明", intArrayOf(Syllables.id("wang"), Syllables.id("xiao"), Syllables.id("ming"))))
        val learner = Learner(alone)
        val s = PinyinSession(alone, PinyinSegmenter(), pageSize = 20, prediction = false, user = model, learnTo = learner.learnTo(), addedWords = { setOf("汪小明") })
        assertEquals("汪小明吃饭", s.type("wangxiaomingchifan").candidates.first())
        s.apply(Reset)
        // its keys alone: that is the whole sentence, 汪 still to pick alone
        val itsKeys = s.type("wangxiaoming").candidates
        assertEquals("汪小明", itsKeys.first())
        assertTrue(itsKeys.toString(), "汪" in itsKeys)

        // a word of the dictionary's of the same keys: on the first page after the first, never kept in sentences
        val other = UserModel(data.dictionary, data.vocabulary, index = data.wordIndex)
        other.listByHand(UserModel.Entry("汪小明", intArrayOf(Syllables.id("wang"), Syllables.id("xiao"), Syllables.id("ming"))))
        assertEquals("王小明吃饭", session(other, setOf("汪小明")).type("wangxiaomingchifan").candidates.first())
        val same = session(other, setOf("汪小明")).type("wangxiaoming").candidates
        assertEquals(same.toString(), listOf("王小明", "汪小明"), same.take(2))
    }

    private val withLe = pinyinDataOf(
        Triple("王", "wang", -2f), Triple("往", "wang", -2.5f), Triple("汪", "wang", -4f), Triple("小明", "xiao ming", -2f),
        Triple("了", "le", -1.5f), Triple("乐", "le", -3f), Triple("勒", "le", -3.5f),
    )

    private fun withLeSession(added: () -> Set<String>, reranker: SentencePicker? = null, model: UserModel = UserModel(withLe.dictionary, withLe.vocabulary, index = withLe.wordIndex), pageSize: Int = 20): PinyinSession {
        model.listByHand(UserModel.Entry("汪小明", intArrayOf(Syllables.id("wang"), Syllables.id("xiao"), Syllables.id("ming"))))
        return PinyinSession(withLe, PinyinSegmenter(), pageSize = pageSize, prediction = false, user = model, learnTo = Learner(withLe).learnTo(), addedWords = added, reranker = reranker)
    }

    // the first [n] sentences of [shown] ([chars] long) all [with]
    private fun assertWithAhead(shown: List<String>, chars: Int, n: Int, with: (String) -> Boolean) {
        val sentences = shown.filter { it.length == chars }
        assertTrue(shown.toString(), sentences.size >= n && sentences.take(n).all(with))
    }

    /** youmohoule: 油墨后 added over part of the keys left only sentences with it. */
    @Test
    fun aWordAddedByHandOverPartOfTheInputGoesFirstTheDecodersSentencesAfter() {
        val shown = withLeSession({ setOf("汪小明") }).type("wangxiaomingle").candidates
        assertEquals(shown.toString(), "汪小明了", shown.first())
        assertTrue(shown.toString(), "王小明了" in shown)
        assertWithAhead(shown, 4, 2) { it.startsWith("汪小明") }
    }

    // 我 → 指导 twice: wozhidao puts 我指导 first, 我知道 still after it
    @Test
    fun aFirstAfterItsWordGoesFirstTheDecodersSentencesAfter() {
        repeat(2) {
            session.apply(Context("我"))
            session.pick("zhidao", "指导")
        }
        session.apply(Reset)
        val shown = session.type("wozhidao").candidates
        assertEquals(shown.toString(), "我指导", shown.first())
        assertTrue(shown.toString(), "我知道" in shown)
        assertWithAhead(shown, 3, 1) { it.startsWith("我指导") }
    }

    // 汪小明了 and 汪小明乐 go first, the model's pick of them first; 汪小明勒 with the decoder's own after (here
    // past as many as there were), a model picking 王小明了 there never over the two
    @Test
    fun twoWithTheWordGoFirstTheRestWithTheDecodersOwn() {
        val picker = SentencePicker { _, readings, _ -> listOf("汪小明乐", "王小明了").map { readings.indexOf(it) }.firstOrNull { it >= 0 } ?: 0 }
        val shown = withLeSession({ setOf("汪小明") }, picker).type("wangxiaomingle").candidates
        assertEquals(shown.toString(), listOf("汪小明乐", "汪小明了", "王小明了"), shown.take(3))
    }

    // a model picking 王小明了 of the decoder's own puts it first of them, never over the two with the word
    @Test
    fun aModelsPickWithoutTheWordGoesAfterTheTwo() {
        val picker = SentencePicker { _, readings, _ -> readings.indexOf("王小明了").coerceAtLeast(0) }
        val shown = withLeSession({ setOf("汪小明") }, picker).type("wangxiaomingle").candidates
        assertWithAhead(shown, 4, 2) { it.startsWith("汪小明") }
        assertEquals(shown.toString(), "王小明了", shown.filter { it.length == 4 }[2])
    }

    // the blocks go back in place before a demotion, not after it: the first with the word demoted leaves the page
    @Test
    fun aSentenceWithTheWordDemotedLeavesTheFirstPage() {
        val s = withLeSession({ setOf("汪小明") }, pageSize = 3)
        val shown = s.type("wangxiaomingle").candidates
        assertTrue(shown.toString(), Offer.DEMOTE in s.offers(0))
        val moved = s.apply(Demote(0)).candidates
        assertTrue(moved.toString(), shown.first() !in moved.take(3))
    }

    // 老师 pinned is in the decoder's 老师|知道了, 指导 pinned is not: a sentence with it, split 知道|乐, is still one of
    // the two, not past the decoder's own
    @Test
    fun aPinTheDecodersFirstLacksGoesFirstThoughAnotherIsInIt() {
        val data = pinyinDataOf(
            Triple("老师", "lao shi", -2f), Triple("知道", "zhi dao", -1.5f), Triple("指导", "zhi dao", -3f), Triple("知道了", "zhi dao le", -2.5f),
            Triple("了", "le", -1.5f), Triple("乐", "le", -2f), Triple("勒", "le", -2.2f),
        )
        val learner = Learner(data)
        val s = PinyinSession(data, PinyinSegmenter(), pageSize = 20, prediction = false, user = learner.model, learnTo = learner.learnTo())
        s.apply(Pin(s.type("laoshi").candidates.indexOf("老师")))
        s.apply(Reset)
        s.apply(Pin(s.type("zhidao").candidates.indexOf("指导")))
        s.apply(Reset)
        val shown = s.type("laoshizhidaole").candidates
        assertEquals(shown.toString(), "老师知道了", shown.first())
        assertTrue(shown.toString(), shown.take(HabitOrder.PUT_FIRST).any { "指导" in it })
    }

    // 往小明了 pinned over the whole of wangxiaomingle, 汪小明 added: the pin is one of the two, 汪小明了 the other
    @Test
    fun aPinOverTheWholeInputIsOneOfTheTwo() {
        val s = withLeSession({ setOf("汪小明") })
        s.apply(Pin(s.type("wangxiaomingle").candidates.indexOf("往小明了")))
        s.apply(Reset)
        val shown = s.type("wangxiaomingle").candidates
        assertEquals(shown.toString(), listOf("往小明了", "汪小明了"), shown.take(2))
    }

    // 往小明了 used before goes up after the first, as habits rank: among the decoder's own, not over 汪小明乐
    @Test
    fun aSentenceUsedBeforeGoesFirstOfTheDecodersOwnNotOverThoseWithTheWord() {
        val s = withLeSession({ setOf("汪小明") })
        s.pick("wangxiaomingle", "往小明了")
        s.apply(Reset)
        val shown = s.type("wangxiaomingle").candidates
        assertWithAhead(shown, 4, 2) { it.startsWith("汪小明") }
        assertEquals(shown.toString(), "往小明了", shown.first { it.length == 4 && !it.startsWith("汪小明") })
    }

    // names:36: 汪 picked under wang goes before 往 in wangxiaomingchifan, whose first word is 王小明
    @Test
    fun aWordOfTheStartUsedThereIsRankedWhereItEnds() {
        val fresh = session.type("wangxiaomingchifan").candidates
        assertTrue(fresh.toString(), fresh.indexOf("往") < fresh.indexOf("汪"))
        session.apply(Reset)
        session.pick("wangxiaoming", "汪")
        session.pick("", "小明")
        session.apply(Reset)
        val shown = session.type("wangxiaomingchifan").candidates
        assertTrue(shown.toString(), shown.indexOf("汪") in 0 until shown.indexOf("往"))
    }
}
