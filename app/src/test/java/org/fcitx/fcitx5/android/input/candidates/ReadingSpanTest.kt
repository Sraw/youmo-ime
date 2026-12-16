/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.text.Spanned
import android.text.SpannableStringBuilder
import android.text.TextPaint
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.input.bar.CandidateBarHeight
import org.fcitx.fcitx5.android.input.bar.ReadingLine
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max

/** Several readings: pinyin made smaller to the floor before the candidate widens; zhuyin a column each. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class ReadingSpanTest {

    private val paint = TextPaint().apply { textSize = 60f }

    private fun width(reading: String, floor: Float = 0f) = ReadingSpan(reading, 0, floor = floor).getSize(paint, "行", 0, 1, null)

    private fun measured(text: String, size: Float) = TextPaint(paint).apply { textSize = size }.measureText(text)

    @Test
    fun severalPinyinReadingsShrinkToTheFloorThenWiden() {
        val char = paint.measureText("行")
        assertEquals(ceil(max(char, measured("xíng", 30f))).toInt(), width("xíng", 21f))
        assertEquals(ceil(measured("xíng/háng…", 30f)).toInt(), width("xíng/háng…"))
        val shrunk = width("xíng/háng…", 21f)
        assertEquals(ceil(max(char, measured("xíng/háng…", 21f))).toInt(), shrunk)
        assertTrue("$shrunk < ${width("xíng/háng…")}", shrunk < width("xíng/háng…"))
    }

    @Test
    fun severalZhuyinReadingsAColumnEach() {
        val one = width("ㄏㄠˇ")
        val two = width("ㄏㄠˇ/ㄏㄠˋ")
        val more = width("ㄒㄧㄥˊ/ㄏㄤˊ…")
        assertTrue("$one < $two", one < two)
        assertTrue("$two < $more", two < more)
        assertTrue(two - one > measured("ㄅ", 30f))
    }

    // at SDK 29 too: the text's own fonts are read from API 33 only
    @Test
    fun aPinyinReadingMakesRoomAboveTheLineAHintsDoesNot() {
        fun metrics(span: ReadingSpan) = Paint.FontMetricsInt().also { span.getSize(paint, "行", 0, 1, it) }
        val hint = metrics(ReadingSpan("jué", 0, hintSize = 20f, hintRoom = 10f))
        val read = metrics(ReadingSpan("xíng", 0))
        assertEquals(ceil(paint.textSize * CandidateBarHeight.READING_LINE).toInt(), hint.ascent - read.ascent)
        assertEquals(hint.descent, read.descent)
    }

    // what a word's spans draw where, left to right
    private class Drawn : Canvas(Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888)) {
        val chars = mutableListOf<Pair<String, Float>>()
        val readings = mutableListOf<Pair<String, Float>>()
        val sizes = mutableListOf<Float>()

        override fun drawText(text: CharSequence, start: Int, end: Int, x: Float, y: Float, paint: Paint) {
            chars += text.subSequence(start, end).toString() to x
        }

        override fun drawText(text: String, x: Float, y: Float, paint: Paint) {
            readings += text to x
            sizes += paint.textSize
        }
    }

    private fun annotated(text: String, readings: List<String>, hintSize: Float = 0f) =
        SpannableStringBuilder().also { ReadingSpan.annotate(it, text, readings, 0, hintSize, if (hintSize > 0f) 10f else 0f) }

    private fun spans(word: Spanned) = word.getSpans(0, word.length, ReadingSpan::class.java).sortedBy { word.getSpanStart(it) }

    private fun drawn(text: String, readings: List<String>, hintSize: Float = 0f): Drawn {
        val word = annotated(text, readings, hintSize)
        val canvas = Drawn()
        var x = 0f
        spans(word).forEach {
            val s = word.getSpanStart(it)
            val e = word.getSpanEnd(it)
            it.draw(canvas, word, s, e, x, 0, 60, 80, paint)
            x += it.getSize(paint, word, s, e, null)
        }
        return canvas
    }

    @Test
    fun aWordsCharactersStayEdgeToEdgeUnderWiderPinyin() {
        val d = drawn("后宣称", listOf("hòu", "xuǎn", "chēng"))
        assertEquals(listOf("后", "宣", "称"), d.chars.map { it.first })
        d.chars.zipWithNext().forEach { (a, b) -> assertEquals(paint.measureText(a.first), b.second - a.second, 1f) }
    }

    @Test
    fun aWordsSyllablesAreOneGapApart() {
        val small = TextPaint(paint).apply { textSize = 30f }
        for ((text, readings) in listOf("候选词" to listOf("hòu", "xuǎn", "cí"), "后宣称" to listOf("hòu", "xuǎn", "chēng"))) {
            val d = drawn(text, readings)
            val gaps = d.readings.zipWithNext().map { (a, b) -> b.second - a.second - small.measureText(a.first) }
            assertTrue("$text $gaps", gaps.all { abs(it - gaps[0]) < 0.01f && it >= 30f * 0.3f - 0.01f })
        }
    }

    // a cut word's readings stop where its characters do; its cells, whole px each, add up to its line's width
    @Test
    fun aCutWordsSpansStopBeforeItsEllipsisAndTheirCellsAreItsLine() {
        val word = annotated("后宣…", listOf("hòu", "xuǎn"))
        val spans = spans(word)
        assertEquals(listOf(0, 1), spans.map(word::getSpanStart))
        assertEquals(listOf(1, 2), spans.map(word::getSpanEnd))
        val small = TextPaint(paint).apply { textSize = 30f }
        val line = ReadingLine.place(
            floatArrayOf(paint.measureText("后"), paint.measureText("宣")),
            floatArrayOf(small.measureText("hòu"), small.measureText("xuǎn")),
            ReadingLine.GAP * 30f,
        )
        assertEquals(ceil(line.width).toInt(), spans.sumOf { it.getSize(paint, word, word.getSpanStart(it), word.getSpanEnd(it), null) })
    }

    // a character of no reading in a word read keeps its place: the characters edge to edge, no reading over it
    @Test
    fun aCharacterOfNoReadingInAWordStaysEdgeToEdge() {
        val word = annotated("后宣称", listOf("hòu", "", "chēng"))
        assertEquals(listOf(0, 1, 2), spans(word).map(word::getSpanStart))
        val d = drawn("后宣称", listOf("hòu", "", "chēng"))
        assertEquals(listOf("后", "宣", "称"), d.chars.map { it.first })
        d.chars.zipWithNext().forEach { (a, b) -> assertEquals(paint.measureText(a.first), b.second - a.second, 1f) }
        assertEquals(listOf("hòu", "chēng"), d.readings.map { it.first })
    }

    // a hint's readings: at the hint's size, one gap of that size apart
    @Test
    fun aHintsReadingsAreAtItsSizeOneGapApart() {
        val d = drawn("后宣称", listOf("hòu", "xuǎn", "chēng"), hintSize = 20f)
        assertEquals(listOf(20f, 20f, 20f), d.sizes)
        val small = TextPaint(paint).apply { textSize = 20f }
        val gaps = d.readings.zipWithNext().map { (a, b) -> b.second - a.second - small.measureText(a.first) }
        assertTrue("$gaps", gaps.all { abs(it - gaps[0]) < 0.01f && it >= 20f * ReadingLine.GAP - 0.01f })
        d.chars.zipWithNext().forEach { (a, b) -> assertEquals(paint.measureText(a.first), b.second - a.second, 1f) }
    }
}
