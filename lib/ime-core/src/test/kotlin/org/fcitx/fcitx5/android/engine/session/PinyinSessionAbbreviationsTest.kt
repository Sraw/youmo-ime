/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.data.pinyinDataOf
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.phrase.CommonWordBook
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.session.Action.Reset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 简拼 off ([Segmenter.initialsAlone]): no word comes by its initials, nor a common word by its initials' key; the last syllable begun reads as before. */
class PinyinSessionAbbreviationsTest {

    private val data = pinyinDataOf(
        Triple("中国", "zhong guo", -3f), Triple("中", "zhong", -3f), Triple("国", "guo", -3.5f), Triple("个", "ge", -2f),
        Triple("人", "ren", -2f), Triple("可以", "ke yi", -3f), Triple("可", "ke", -3f), Triple("以", "yi", -3f),
        Triple("苍茫的", "cang mang de", -6f), Triple("的", "de", -2f),
    )

    private fun session(segmenter: Segmenter, learner: Learner = Learner(data), kind: String = Kinds.FULL) = PinyinSession(
        data, segmenter, pageSize = 20, prediction = false, user = learner.model, learnTo = learner.learnTo(kind),
        commonWords = CommonWordBook(CommonWords.parse("苍茫的[cang'mang'de]\t沧海\n").words),
    )

    private fun Session.page(keys: String): List<String> {
        keys.forEach { apply(Key(it)) }
        return candidates(0, 20).map { it.text }.also { apply(Reset) }
    }

    @Test
    @Uat("PY-179")
    fun fullPinyinOffReadsNoWordByItsInitialsButTheLastSyllableBegun() {
        assertTrue(session(PinyinSegmenter()).page("zgr").first().startsWith("中国"))
        val off = session(PinyinSegmenter(initialsAlone = false))
        off.page("zgr").let { assertFalse("$it", it.any { c -> c.startsWith("中国") }) }
        assertEquals("中国", off.page("zhongg").first())
        assertEquals("中国", off.page("zhongguo").first())
    }

    @Test
    fun aCommonWordIsKeyedByItsInitialsOnlyWithAbbreviationsOn() {
        assertEquals("沧海", session(PinyinSegmenter()).page("cmd").first())
        val off = session(PinyinSegmenter(initialsAlone = false))
        assertFalse("沧海" in off.page("cmd"))
        assertEquals("沧海", off.page("cangmangde").first())
    }

    /** 自然码: 可以 typed once; k y read alone put it first with 简拼 on, nowhere off; ke then y begun offers it either way. */
    @Test
    fun shuangpinOffPutsNoTypedWordUpByLoneKeys() {
        fun typedOnce(initials: Boolean) = Learner(data).let { l ->
            session(ShuangpinSegmenter(ShuangpinScheme.ZIRANMA, initialsAlone = initials), l, Kinds.shuangpin("Ziranma")).also { s ->
                "keyi".forEach { s.apply(Key(it)) }
                s.apply(Action.Pick(s.candidates(0, 20).indexOfFirst { it.text == "可以" }))
                s.apply(Reset)
            }
        }
        assertEquals("可以", typedOnce(true).page("ky").first())
        val off = typedOnce(false)
        assertFalse("${off.page("ky")}", "可以" in off.page("ky"))
        assertTrue("可以" in off.page("key"))
    }
}
