/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ReadingLineTest {

    private val han = floatArrayOf(24f, 24f, 24f)

    private fun gaps(p: ReadingLine.Placed, widths: FloatArray): List<Float> =
        (1 until widths.size).map { p.readingLefts[it] - p.readingLefts[it - 1] - widths[it - 1] }

    @Test
    fun syllablesOfOneWidthStandEachOverItsCharacter() {
        val widths = floatArrayOf(10f, 10f, 10f)
        val p = ReadingLine.place(han, widths, 3f)
        assertEquals(72f, p.width, 0f)
        assertEquals(0f, p.textLeft, 0f)
        listOf(12f, 36f, 60f).forEachIndexed { i, c -> assertEquals(c, p.readingLefts[i] + 5f, 1e-4f) }
    }

    // 候选词's hòu xuǎn cí: before, xuǎn touched hòu while cí stood far off
    @Test
    fun narrowerThanTheCharactersTheGapIsTheSameAndEachNearItsCharacter() {
        val widths = floatArrayOf(20f, 26f, 10f)
        val p = ReadingLine.place(han, widths, 3.6f)
        val g = gaps(p, widths)
        assertEquals(g[0], g[1], 1e-4f)
        assertTrue("$g", g[0] >= 3.6f)
        assertEquals(72f, p.width, 0f)
        listOf(12f, 36f, 60f).forEachIndexed { i, c ->
            val mid = p.readingLefts[i] + widths[i] / 2
            assertTrue("$i at $mid", kotlin.math.abs(mid - c) < 2f)
        }
    }

    // 后宣称's hòu xuǎn chēng: before, the characters parted under the wider syllables
    @Test
    fun widerThanTheCharactersTheLineIsCentredAndTheWordWidensOnBothSides() {
        val widths = floatArrayOf(20f, 26f, 33f)
        val p = ReadingLine.place(han, widths, 3.6f)
        val line = 79f + 2 * 3.6f
        assertEquals(line, p.width, 1e-4f)
        assertEquals((line - 72f) / 2, p.textLeft, 1e-4f)
        assertEquals(0f, p.readingLefts[0], 1e-4f)
        gaps(p, widths).forEach { assertEquals(3.6f, it, 1e-4f) }
    }

    @Test
    fun oneReadingIsCentredOverItsCharacterAndAWiderOneWidensIt() {
        val narrow = ReadingLine.place(floatArrayOf(24f), floatArrayOf(10f), 3f)
        assertEquals(24f, narrow.width, 0f)
        assertEquals(7f, narrow.readingLefts[0], 1e-4f)
        val wide = ReadingLine.place(floatArrayOf(24f), floatArrayOf(40f), 3f)
        assertEquals(40f, wide.width, 0f)
        assertEquals(8f, wide.textLeft, 1e-4f)
        assertEquals(0f, wide.readingLefts[0], 1e-4f)
    }

    // in floats the line's bounds can come out a ulp apart the wrong way round: a word measured by the font is any width
    @Test
    fun aLineWiderByAnyFractionStandsCentred() {
        listOf(24f to 27.1f, 21.265898f to 28.517712f, 104.44849f to 190.26331f).forEach { (text, line) ->
            val p = ReadingLine.place(floatArrayOf(text), floatArrayOf(line), 3f)
            assertEquals(line, p.width, 0f)
            assertEquals((line - text) / 2, p.textLeft, 1e-4f)
            assertEquals(0f, p.readingLefts[0], 1e-4f)
        }
    }

    @Test
    fun aCharacterWithoutAReadingHasNoneAndTheLineStaysOverTheWord() {
        val p = ReadingLine.place(floatArrayOf(12f, 24f, 24f), floatArrayOf(0f, 14f, 30f), 3f)
        assertTrue(p.readingLefts[0].isNaN())
        assertTrue(p.readingLefts[1] >= p.textLeft - 1e-4f)
        assertTrue(p.readingLefts[2] + 30f <= p.width + 1e-4f)
        val none = ReadingLine.place(floatArrayOf(12f, 12f), floatArrayOf(0f, 0f), 3f)
        assertEquals(24f, none.width, 0f)
        assertTrue(none.readingLefts.all { it.isNaN() })
    }
}
