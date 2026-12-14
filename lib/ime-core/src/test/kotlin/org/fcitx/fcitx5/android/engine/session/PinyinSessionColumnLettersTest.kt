/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.data.pinyinDataOf
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.learn.LearnTo
import org.fcitx.fcitx5.android.engine.pinyin.GroupedShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.T9Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.g14Code
import org.fcitx.fcitx5.android.engine.session.Action.Backspace
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The bar's last items are the first untaken key's letters, in capitals; taken one by one, abd and ing are typed. */
class PinyinSessionColumnLettersTest {

    private val data = pinyinDataOf(
        Triple("啊", "a", -2f),
        Triple("吧", "ba", -2.5f),
        Triple("才", "cai", -3f),
        Triple("你好", "ni hao", -2.5f),
        Triple("英", "ying", -3f),
    )

    private fun t9(learner: Learner? = null) = PinyinSession(
        data, T9Segmenter(abbreviations = false), spell = true, user = learner?.model, prediction = false,
        learnTo = learner?.learnTo() ?: LearnTo(),
    )

    private fun Session.type(keys: String): Snapshot = keys.map { apply(Key(it)) }.last()

    private fun Session.letter(s: Snapshot, letter: String): Snapshot {
        val at = s.syllables.indexOf(letter)
        assertTrue("$letter in ${s.syllables}", at >= 0)
        return apply(Action.Syllable(at, s.syllablesId))
    }

    @Test
    @Uat("T9-112")
    fun theNineKeysLettersAreOfferedLastAndTakenOneByOne() {
        val session = t9()
        var s = session.type("223")
        // the first key's letters after its syllables and initials
        assertEquals(listOf("A", "B", "C"), s.syllables.takeLast(3))
        assertTrue(s.syllables.dropLast(3).none { it.length == 1 && it[0].isUpperCase() })
        // said as a letter, the syllables as they show
        assertEquals(s.syllables.dropLast(3) + listOf("字母 A", "字母 B", "字母 C"), s.syllablesSaid)
        s = session.letter(s, "A")
        // the next key on: the taken A is done with
        assertEquals(listOf("A", "B", "C"), s.syllables.takeLast(3))
        s = session.letter(s, "B")
        assertEquals(listOf("D", "E", "F"), s.syllables.takeLast(3))
        s = session.letter(s, "D")
        assertEquals("abd", s.candidates.first())
        assertEquals(emptyList<String>(), s.syllables)
        assertEquals("abd", session.apply(Key(' ')).commit)
    }

    @Test
    @Uat("T9-113")
    fun ingAndVbAreTypedALetterAtATime() {
        val session = t9()
        var s = session.type("464")
        for (l in listOf("I", "N", "G")) s = session.letter(s, l)
        assertEquals("ing", s.candidates.first())
        assertEquals("ing", s.preedit)
        assertEquals("ing", session.apply(Action.CommitRaw).commit)
        s = session.type("82")
        s = session.letter(s, "V")
        s = session.letter(s, "B")
        assertEquals("vb", s.candidates.first())
        assertEquals("vb", session.apply(Key(' ')).commit)
    }

    // the letters spelt are no word: nothing to block or forget on a long press
    @Test
    @Uat("T9-112")
    fun theLettersSpeltOfferNoBlock() {
        val learner = Learner(data)
        val session = PinyinSession(
            data, T9Segmenter(abbreviations = false), spell = true, user = learner.model, prediction = false,
            learnTo = learner.learnTo(), block = { },
        )
        var s = session.type("223")
        for (l in listOf("A", "B", "D")) s = session.letter(s, l)
        assertEquals("abd", s.candidates.first())
        assertFalse(Offer.BLOCK in session.offers(0))
        assertFalse(Offer.FORGET in session.offers(0))
    }

    @Test
    @Uat("T9-114")
    fun backspaceGivesALetterBackAndNoneIsLearned() {
        val learner = Learner(data)
        val session = t9(learner)
        var s = session.type("22")
        s = session.letter(s, "A")
        s = session.apply(Backspace)
        // the key back, its letters offered again
        assertEquals(listOf("A", "B", "C"), s.syllables.takeLast(3))
        s = session.letter(s, "A")
        s = session.letter(s, "B")
        assertEquals("ab", session.apply(Key(' ')).commit)
        // nothing filed under the bar's habit or the words: 22 offers its syllables first again
        val again = t9(learner).type("22")
        assertEquals("ba", again.syllables.first())
        assertFalse("ab" in again.candidates)
    }

    @Test
    fun onlyLettersFrom连按GetNoLetterString() {
        val session = t9()
        session.apply(Key('2'))
        val s = session.apply(Action.Letter('b', again = true))
        assertFalse(s.candidates.firstOrNull() == "b")
    }

    @Test
    @Uat("PY-313")
    fun theFourteenKeysUiOffersItsLetters() {
        val session = PinyinSession(data, T9Segmenter(abbreviations = false, letters = NineKeyLetters.G14), spell = true, prediction = false)
        var s = session.apply(Key(g14Code('u')))
        assertEquals(listOf("U", "I"), s.syllables.takeLast(2))
        s = session.letter(s, "I")
        s = session.type("${g14Code('b')}${g14Code('g')}")
        s = session.letter(s, "N")
        s = session.letter(s, "G")
        assertEquals("ing", s.candidates.first())
    }

    @Test
    @Uat("SP-100")
    fun shuangpinsNineKeysTakeLettersToo() {
        val letters = NineKeyLetters.NINE_SP
        val session = PinyinSession(data, GroupedShuangpinSegmenter(ShuangpinScheme.XIAOHE, letters), spell = true, prediction = false)
        var s = session.type(listOf('a', 'b', 'd').map { letters.key(it) }.joinToString(""))
        for (l in listOf("A", "B", "D")) s = session.letter(s, l)
        assertEquals("abd", s.candidates.first())
        assertEquals("abd", session.apply(Key(' ')).commit)
    }
}
