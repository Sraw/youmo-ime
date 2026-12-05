/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph.Kind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** 简拼 off ([Segmenter.initialsAlone]): every pinyin segmenter reads a key as an initial alone only at the input's end. */
class SegmenterInitialsTest {

    // lone-initial edges short of the end, as from-to
    private fun SyllableGraph.midInitials() = (0 until edgeCount).filter { kind(it) == Kind.INITIAL && to(it) < end }.map { "${from(it)}-${to(it)}" }

    private fun SyllableGraph.syllables() = (0 until edgeCount).filter { kind(it) == Kind.SYLLABLE }.map { "${from(it)}-${to(it)}:${text(it)}" }.toSet()

    // the input's end read as an initial or a syllable begun (ha toward hao)
    private fun SyllableGraph.lastBegun() = (0 until edgeCount).any { to(it) == end && kind(it) in setOf(Kind.INITIAL, Kind.PARTIAL, Kind.EXTENDED) }

    /** [initials] read lone initials mid-input with 简拼 on and none off; [whole] still reads as whole syllables, only what [on] read; [begun]'s end still begins one. */
    private fun check(name: String, on: Segmenter, off: Segmenter, initials: String, whole: String, begun: String) {
        assertTrue("$name $initials on", on.segment(initials).midInitials().isNotEmpty())
        assertEquals("$name $initials off", emptyList<String>(), off.segment(initials).midInitials())
        assertTrue("$name $whole", off.segment(whole).let { it.readsWhole(it.start, it.end) })
        assertTrue("$name $whole", on.segment(whole).syllables().containsAll(off.segment(whole).syllables()))
        assertEquals("$name $whole off", emptyList<String>(), off.segment(whole).midInitials())
        assertTrue("$name $begun off", off.segment(begun).lastBegun())
    }

    private class Board(val name: String, val on: Segmenter, val off: Segmenter, val initials: String, val whole: String, val begun: String)

    @Test
    fun everyBoardReadsALoneInitialOnlyAtTheEnd() {
        fun grouped(keys: String, letters: NineKeyLetters) = keys.map(letters::key).joinToString("")
        val g14 = NineKeyLetters.G14
        fun g14Codes(s: String) = g14.typings(s).first()
        val ziranma = ShuangpinSegmenter(ShuangpinScheme.ZIRANMA)
        val ziranmaOff = ShuangpinSegmenter(ShuangpinScheme.ZIRANMA, initialsAlone = false)
        val boards = listOf(
            Board("全拼", PinyinSegmenter(), PinyinSegmenter(initialsAlone = false), "zgr", "zhongguo", "zhongg"),
            // f x pairs to no syllable; x m does (xian), x alone too with 简拼 on
            Board("自然码 fx", ziranma, ziranmaOff, "fx", "vsgo", "vsg"),
            Board("自然码 xm", ziranma, ziranmaOff, "xm", "nihk", "nih"),
            Board("乱序17", ShuangpinSegmenter(ShuangpinScheme.LUAN17), ShuangpinSegmenter(ShuangpinScheme.LUAN17, initialsAlone = false), "xf", "njhb", "njh"),
        ) + listOf(NineKeyLetters.G18, NineKeyLetters.NINE_SP).map { letters ->
            Board(
                "自然码 $letters", GroupedShuangpinSegmenter(ShuangpinScheme.ZIRANMA, letters), GroupedShuangpinSegmenter(ShuangpinScheme.ZIRANMA, letters, initialsAlone = false),
                grouped("nihk", letters), grouped("nihk", letters), grouped("nih", letters),
            )
        } + listOf(
            // 2 5 spells no syllable: read as initials (北京) only with 简拼 on
            Board("九键", T9Segmenter(abbreviations = false), T9Segmenter(abbreviations = false, initialsAlone = false), "25", "64426", "6442"),
            Board("14 键", T9Segmenter(abbreviations = false, letters = g14), T9Segmenter(abbreviations = false, letters = g14, initialsAlone = false), g14Codes("bj"), g14Codes("nihao"), g14Codes("nih")),
        )
        assertRows(boards, Board::name) { check(it.name, it.on, it.off, it.initials, it.whole, it.begun) }
    }
}
