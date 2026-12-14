/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.stroke.StrokeIndex
import org.fcitx.fcitx5.android.engine.stroke.StrokeSession
import org.fcitx.fcitx5.android.engine.stroke.StrokeWords
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.fcitx.fcitx5.android.engine.table.TableLanguage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

class StrokeInputRunTest {

    private val data = PinyinData.load(
        ByteBuffer.wrap(
            PinyinDataBuilder()
                .unigram("<unk>", -7f, 0f)
                .unigram("号", -2f, 0f)
                .unigram("好", -2.5f, 0f)
                .unigram("口", -3f, 0f)
                .unigram("好号", -3.5f, 0f)
                .entry("号", intArrayOf(Syllables.id("hao")))
                .entry("好", intArrayOf(Syllables.id("hao")))
                .entry("口", intArrayOf(Syllables.id("kou")))
                .entry("好号", intArrayOf(Syllables.id("hao"), Syllables.id("hao")))
                .build().toByteArray(),
        ),
    )

    private val strokes = Strokes(
        CodeTable.load(ByteBuffer.wrap(Strokes.read("...\n号\tszhhz\n好\tzphzsh\n口\tszh\n".reader().buffered(), "stroke").build().toByteArray())),
    ) { c -> data.wordIndex.find(c).let { if (it < 0) Float.NEGATIVE_INFINITY else data.model.score(it) } }

    private fun run(words: (String) -> List<String> = { emptyList() }): StrokeInputRun {
        val session = StrokeSession(
            StrokeIndex(strokes),
            StrokeWords(strokes, data.vocabulary.size, data.vocabulary::word, data.model::score).also { it.build() },
            TableLanguage(TextWords(data.model, data.wordIndex)),
            StrokeSession.Options(offerWords = false),
        )
        return StrokeInputRun(session, { c -> strokes.ordersOf(c.code).firstOrNull() }, words)
    }

    @Test
    fun aCharacterIsTypedUntilFirstOrItsStrokesRunOut() {
        val r = run()
        assertEquals(StrokeInputRun.CharOutcome(5, 1, 1), r.char('号', ""))
        assertEquals(StrokeInputRun.CharOutcome(6, 1, 1), r.char('好', ""))
        // 口 is all of 号's start: on the page from its first stroke, never first
        assertEquals(StrokeInputRun.CharOutcome(3, -1, 1), r.char('口', ""))
        assertEquals(null, r.char('A', ""))
    }

    @Test
    fun aWordIsTypedBySplitWithFewerStrokesEachUntilFirst() {
        val r = run()
        assertEquals(StrokeInputRun.WordOutcome(2, 1, 4), r.word("好号", "", 4))
    }

    @Test
    fun aRunCountsCharactersWordsAndTimesEachKey() {
        val result = run { dictionaryWords(it) { w -> w == "好号" } }.run(listOf(Sample("haohao", "好号A", "t")))
        assertEquals(2, result.chars.size)
        assertEquals(1, result.skipped)
        assertEquals(listOf(StrokeInputRun.WordOutcome(2, 1, 4)), result.words)
        // 2 characters a stroke each, the word in 3 keys
        assertEquals(5, result.keyMicros.size)
        val rows = result.rows()
        assertTrue(rows.joinToString("\n"), rows.any { it.startsWith("first within 1 strokes: 100.0%") })
        assertTrue(rows.joinToString("\n"), rows.any { it.startsWith("keys a word found both ways: by 分词 4.00, a character at a time 4.00") })
    }

    @Test
    fun aProbeTimesEachKeyOfEachTimeButTheFirst() {
        assertEquals(3 * 4, run().probe("s'*", times = 4).size)
    }

    @Test
    fun wordsAreTheLongestKnownFromTheLeft() {
        val known = setOf("中国", "中国人", "人民", "银行")
        assertEquals(listOf("中国人", "银行"), dictionaryWords("中国人民银行", known::contains))
        assertEquals(emptyList<String>(), dictionaryWords("好", known::contains))
    }
}
