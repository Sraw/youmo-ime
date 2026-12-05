/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.engine.data.pinyinDataOf
import org.fcitx.fcitx5.android.engine.learn.HabitRanker
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.lattice.PinyinDecoder
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.session.Action.NextPage
import org.fcitx.fcitx5.android.engine.session.Action.Reset
import org.fcitx.fcitx5.android.engine.session.Action.Select
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Reading further, as a list is shown further (the bar scrolled, the panel opened, a page turned), moves nothing
 * already handed out: the host acts on the indexes it fetched. Words the habits put up front are in the first read.
 */
class PinyinSessionReadOnTest {

    // more words of the first keys than the decoder's first read, each likelier than the user's word read by initials
    private val many = (0 until PinyinDecoder.DEFAULT_WORDS + 16).map { (0x5000 + it).toChar().toString() }

    private fun Session.type(keys: String): Snapshot = keys.map { apply(Key(it)) }.last()

    private fun Session.pick(keys: String, text: String) {
        val at = type(keys).let { candidates(0, 200).indexOfFirst { it.text == text } }
        assertTrue("$keys: $text", at >= 0)
        apply(Action.Pick(at))
        apply(Reset)
    }

    private fun Session.texts(count: Int) = candidates(0, count).map { it.text }

    // each read as the host reads: the bar's page, its first chunks, the panel, a long press's look-alikes
    private fun Session.moves(): List<String> {
        var before = texts(7)
        val moved = ArrayList<String>()
        for (n in listOf(16, 39, 53, 101, 200)) {
            val now = texts(n)
            before.indices.firstOrNull { before[it] != now.getOrNull(it) }?.let { moved += "${before.size}→$n at $it: ${before[it]}→${now.getOrNull(it)}" }
            before = now
        }
        return moved
    }

    /** 自然码: 可以 typed once, then k y (kuai, or 可以 by its initials) and xian; the decoder's first read lacks it. */
    @Test
    fun aWordTypedOnceReadByItsInitialsIsInTheFirstReadAndNothingMoves() {
        val data = pinyinDataOf(
            *many.mapIndexed { i, c -> Triple(c, "kuai", -2f - i * 0.01f) }.toTypedArray(),
            Triple("可以", "ke yi", -3f), Triple("先", "xian", -2f), Triple("现", "xian", -2.1f),
        )
        val learner = Learner(data)
        val s = PinyinSession(data, ShuangpinSegmenter(ShuangpinScheme.ZIRANMA), pageSize = 7, prediction = false, user = learner.model, learnTo = learner.learnTo(Kinds.shuangpin("Ziranma")))
        s.pick("keyi", "可以")
        s.type("kyxm")
        val first = s.texts(16)
        assertTrue("可以 in the bar's first fetch: $first", "可以" in first)
        assertEquals(emptyList<String>(), s.moves())
        // a digit on the second page, after the list was read on, takes the word that page showed
        val page = s.apply(NextPage).candidates
        s.texts(200)
        assertEquals(page[0], s.apply(Select(0)).preedit.take(page[0].length))
    }

    /** 自然码: four words of ke yi typed once each, then ky: the first read takes the likeliest ALONE_WORDS, in that order. */
    @Test
    fun ofMoreWordsTypedUnderOneCodeTheFirstReadTakesTheLikeliestFew() {
        val typed = listOf("可以", "克意", "可依", "刻意")
        val data = pinyinDataOf(
            *many.mapIndexed { i, c -> Triple(c, "kuai", -2f - i * 0.01f) }.toTypedArray(),
            *typed.mapIndexed { i, t -> Triple(t, "ke yi", -3f - i * 0.1f) }.toTypedArray(),
            Triple("先", "xian", -2f), Triple("现", "xian", -2.1f),
        )
        val learner = Learner(data)
        val s = PinyinSession(data, ShuangpinSegmenter(ShuangpinScheme.ZIRANMA), pageSize = 7, prediction = false, user = learner.model, learnTo = learner.learnTo(Kinds.shuangpin("Ziranma")))
        // typed in the order of likelihood, so the user's own order and the decoder's agree
        typed.forEach { s.pick("keyi", it) }
        s.type("kyxm")
        assertEquals(typed.take(HabitRanker.ALONE_WORDS), s.texts(16).filter { it in typed })
        assertEquals(emptyList<String>(), s.moves())
    }

    /** 时间 typed in full twice rises under sj (LIFTED); it and the rest stay where the first read put them. */
    @Test
    fun aWordLiftedUnderItsInitialsStaysWhereTheFirstReadPutIt() {
        val sj = many.map { c -> Triple("${c}剑", "shi jian", -3f) }
        val data = pinyinDataOf(*sj.toTypedArray(), Triple("剑", "jian", -2f), Triple("时间", "shi jian", -6f))
        val learner = Learner(data)
        val s = PinyinSession(data, PinyinSegmenter(), pageSize = 7, prediction = false, user = learner.model, learnTo = learner.learnTo(Kinds.FULL))
        repeat(2) { s.pick("shijian", "时间") }
        s.type("sj")
        assertTrue("时间 lifted: ${s.texts(7)}", "时间" in s.texts(7))
        assertEquals(emptyList<String>(), s.moves())
    }
}
