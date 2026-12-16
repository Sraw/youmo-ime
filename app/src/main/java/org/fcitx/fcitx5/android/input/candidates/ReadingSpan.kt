/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.candidates

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Build
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextPaint
import android.text.style.ReplacementSpan
import org.fcitx.fcitx5.android.engine.reading.CandidateReadings.Companion.MORE
import org.fcitx.fcitx5.android.engine.reading.CandidateReadings.Companion.SEPARATOR
import org.fcitx.fcitx5.android.input.bar.CandidateBarHeight
import org.fcitx.fcitx5.android.input.bar.ReadingLine
import org.fcitx.fcitx5.android.input.keyboard.canvas.lruMap
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Pinyin over the characters, a word's laid out together ([ReadingLine]: one gap between syllables, the characters never
 * parted); zhuyin upright to its right, ˊˇˋ beside the last and ˙ over the first, as Taiwan's textbooks print it. A
 * handwritten character's several readings come joined: pinyin made smaller down to [floor], zhuyin a column each. A
 * hint's reading ([hintSize] above 0) is in the line's height, so the candidate stays where its neighbours are.
 */
class ReadingSpan private constructor(
    private val reading: String,
    private val color: Int,
    private val hintSize: Float,
    internal val hintRoom: Float,
    private val floor: Float,
    // the pinyin of the word this character is [index] of; null: of this character alone
    private var word: Word?,
    private val index: Int,
) : ReplacementSpan() {

    constructor(reading: String, color: Int, hintSize: Float = 0f, hintRoom: Float = 0f, floor: Float = 0f) :
        this(reading, color, hintSize, hintRoom, floor, null, 0)

    private val hint = hintSize > 0f
    private val zhuyin = !hint && isZhuyin(reading)

    private val more = !hint && reading.endsWith(MORE) && SEPARATOR in reading
    private val columns = (if (more) reading.dropLast(1) else reading).split(SEPARATOR)
    private val small = TextPaint(Paint.ANTI_ALIAS_FLAG)

    // read at every draw: one kept, not two made each time
    private val faceMetrics = Paint.FontMetrics()

    private fun small(paint: Paint, size: Float = if (hint) hintSize else paint.textSize * CandidateBarHeight.READING_SCALE): TextPaint = small.apply {
        set(paint)
        textSize = size
        color = this@ReadingSpan.color
    }

    private fun laid(paint: Paint, text: CharSequence, start: Int, end: Int): Word =
        (word ?: Word(text.subSequence(start, end).toString(), listOf(reading), hintSize, floor).also { word = it }).apply { lay(paint) }

    override fun getSize(paint: Paint, text: CharSequence, start: Int, end: Int, fm: Paint.FontMetricsInt?): Int {
        if (fm != null) {
            // a Han character's fallback is taller than the paint's: a line of it plain and one read are then the same
            // height (that overload is API 33; below it, NoSuchMethodError: hanLine)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                paint.getFontMetricsInt(text, start, end - start, start, end - start, false, fm)
            } else {
                hanLine(paint, fm)
            }
            // where the view lays out by lines (the floating window's)
            if (!zhuyin && !hint) {
                val line = ceil(paint.textSize * CandidateBarHeight.READING_LINE).toInt()
                fm.ascent -= line
                fm.top -= line
            }
        }
        if (!zhuyin) return laid(paint, text, start, end).cells[index]
        val column = columnWidth(paint)
        return ceil(paint.measureText(text, start, end) + column * columns.size + column * COLUMN_GAP * (columns.size - 1) + if (more) moreWidth(paint) else 0f).toInt()
    }

    private fun columnWidth(paint: Paint): Float = small(paint).measureText(COLUMN_SAMPLE) * COLUMN_ROOM

    private fun moreWidth(paint: Paint): Float = small(paint).measureText(VERTICAL_MORE)

    override fun draw(canvas: Canvas, text: CharSequence, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint) {
        if (!zhuyin) {
            val word = laid(paint, text, start, end)
            canvas.drawText(text, start, end, x + word.charAt[index], y.toFloat(), paint)
            if (reading.isEmpty()) return
            val p = small(paint, word.sizes[index])
            val baseline = if (hint) max(y - paint.textSize * CandidateBarHeight.HAN_TOP - p.descent() - HINT_GAP, y - hintRoom - p.ascent()) else y + paint.ascent() - p.descent()
            canvas.drawText(reading, x + word.readAt[index], baseline, p)
            return
        }
        val w = paint.measureText(text, start, end)
        canvas.drawText(text, start, end, x, y.toFloat(), paint)
        // each symbol no larger than half the character, all of one size: that of the longest
        paint.getFontMetrics(faceMetrics)
        val faceTop = y + faceMetrics.top
        val faceHeight = faceMetrics.bottom - faceMetrics.top
        val half = paint.textSize * CandidateBarHeight.READING_SCALE
        val longest = columns.maxOf { c -> c.count { it !in TONES } }
        if (longest == 0) return
        val column = columnWidth(paint)
        val p = small(paint, min(half, faceHeight / longest))
        var left = x + w
        columns.forEach { c ->
            drawColumn(canvas, c, left, faceTop, faceHeight, p)
            left += column * (1 + COLUMN_GAP)
        }
        if (more) {
            val m = small(paint)
            canvas.drawText(VERTICAL_MORE, left - column * COLUMN_GAP, faceTop + (faceHeight - m.descent() - m.ascent()) / 2, m)
        }
    }

    private fun drawColumn(canvas: Canvas, reading: String, left: Float, faceTop: Float, faceHeight: Float, p: TextPaint) {
        val tone = reading.firstOrNull { it in TONES }
        val neutral = reading.startsWith(NEUTRAL)
        val body = reading.filter { it !in TONES && it != NEUTRAL }
        if (body.isEmpty()) return
        val step = p.descent() - p.ascent()
        var line = faceTop + (faceHeight - step * (body.length + if (neutral) 1 else 0)) / 2 - p.ascent()
        if (neutral) {
            canvas.drawText(NEUTRAL.toString(), left, line, p)
            line += step
        }
        body.forEach { c ->
            canvas.drawText(c.toString(), left, line, p)
            line += step
        }
        if (tone != null) canvas.drawText(tone.toString(), left + p.measureText(body.last().toString()), line - step * TONE_RAISE, p)
    }

    companion object {
        private const val TONES = "ˊˇˋ"
        private const val NEUTRAL = '˙'
        private const val COLUMN_SAMPLE = "ㄅ"

        private const val VERTICAL_MORE = "⋮"

        private const val COLUMN_GAP = 0.25f

        // the symbol and its tone mark beside it, narrower
        private const val COLUMN_ROOM = 1.5f

        private const val TONE_RAISE = 0.75f

        fun isZhuyin(reading: String): Boolean = reading.any { it in 'ㄅ'..'ㄯ' }

        // below API 33 the paint's metrics are its font's, shorter than the Han fallback a floating window's line
        // is laid out by, so a candidate read and one not stood on two baselines. A layout made instead, kept one
        // per typeface and size. The paint's locale list is not in the key, and a character in another fallback
        // (Ext B …) is not measured: accepted
        private const val HAN_SAMPLE = "中"
        private const val KEPT_LINES = 4
        private val hanLines = lruMap<Pair<Typeface?, Float>, Paint.FontMetricsInt>(KEPT_LINES)

        private fun hanLine(paint: Paint, fm: Paint.FontMetricsInt) {
            val line = hanLines.getOrPut(paint.typeface to paint.textSize) {
                val p = TextPaint(paint)
                val layout = StaticLayout.Builder.obtain(HAN_SAMPLE, 0, HAN_SAMPLE.length, p, max(ceil(p.measureText(HAN_SAMPLE)).toInt(), 1))
                    .setIncludePad(true).setUseLineSpacingFromFallbacks(true).build()
                // the padding included, a line's ascent is its top and its descent its bottom; the padding the difference
                Paint.FontMetricsInt().apply {
                    top = layout.getLineAscent(0)
                    ascent = top - layout.topPadding
                    bottom = layout.getLineDescent(0)
                    descent = bottom - layout.bottomPadding
                }
            }
            fm.top = line.top
            fm.ascent = line.ascent
            fm.descent = line.descent
            fm.bottom = line.bottom
            fm.leading = 0
        }

        /** One reading per code point, empty for none; [floor] 0: never smaller, the candidate widened. */
        fun annotate(builder: SpannableStringBuilder, text: String, readings: List<String>, color: Int, hintSize: Float = 0f, hintRoom: Float = 0f, floor: Float = 0f) {
            val start = builder.length
            builder.append(text)
            if (readings.none { it.isNotEmpty() }) return
            // the characters read, not a cut word's "…"
            val read = text.offsetByCodePoints(0, min(readings.size, text.codePointCount(0, text.length)))
            // pinyin a span on every character, so the word's padding is at its ends and not round its first reading
            val word = if (hintSize <= 0f && readings.any(::isZhuyin)) null else Word(text.substring(0, read), readings, hintSize, floor)
            var at = 0
            var i = 0
            while (at < read) {
                val n = Character.charCount(text.codePointAt(at))
                val reading = readings.getOrNull(i).orEmpty()
                if (word != null || reading.isNotEmpty()) {
                    builder.setSpan(ReadingSpan(reading, color, hintSize, hintRoom, floor, word, i), start + at, start + at + n, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                }
                at += n
                i++
            }
        }

        // out of the hint's size, so the bar keeps its height
        private const val HINT_GAP = 1f

        fun hintSize(paint: Paint, baseline: Float, floor: Float): Float {
            val fm = paint.fontMetrics
            val room = baseline - paint.textSize * CandidateBarHeight.HAN_TOP - HINT_GAP
            return CandidateBarHeight.hintSize(paint.textSize, room, (fm.descent - fm.ascent) / paint.textSize, floor)
        }
    }
}

/** A word's pinyin laid out once for the spans of all its characters, each its whole px cell; laid anew as the paint changes. */
private class Word(private val text: String, private val readings: List<String>, private val hintSize: Float, private val floor: Float) {
    private val small = TextPaint(Paint.ANTI_ALIAS_FLAG)
    private var laidFor: Triple<Float, Typeface?, Float>? = null
    var cells = IntArray(0)
    var charAt = FloatArray(0)
    var readAt = FloatArray(0)
    var sizes = FloatArray(0)

    fun lay(paint: Paint) {
        val key = Triple(paint.textSize, paint.typeface, paint.textScaleX)
        if (key == laidFor) return
        laidFor = key
        val ends = mutableListOf(0)
        while (ends.last() < text.length) ends += ends.last() + Character.charCount(text.codePointAt(ends.last()))
        val n = ends.size - 1
        val half = paint.textSize * CandidateBarHeight.READING_SCALE
        val advances = FloatArray(n) { paint.measureText(text, ends[it], ends[it + 1]) }
        val widths = FloatArray(n)
        sizes = FloatArray(n) { i ->
            val reading = readings.getOrNull(i).orEmpty()
            val size = when {
                hintSize > 0f -> hintSize
                SEPARATOR !in reading -> half
                else -> CandidateBarHeight.readingsSize(paint.textSize, advances[i], measure(paint, reading, half), floor)
            }
            if (reading.isNotEmpty()) widths[i] = measure(paint, reading, size)
            size
        }
        val placed = ReadingLine.place(advances, widths, ReadingLine.GAP * if (hintSize > 0f) hintSize else half)
        // whole px each, ends rounded where the characters' are, so they sit edge to edge as the font sets them
        val lefts = FloatArray(n)
        var x = placed.textLeft
        val bounds = IntArray(n + 1)
        for (i in 0 until n) {
            lefts[i] = x
            bounds[i] = if (i == 0) 0 else x.roundToInt()
            x += advances[i]
        }
        bounds[n] = ceil(placed.width).toInt()
        cells = IntArray(n) { bounds[it + 1] - bounds[it] }
        charAt = FloatArray(n) { lefts[it] - bounds[it] }
        readAt = FloatArray(n) { placed.readingLefts[it] - bounds[it] }
    }

    private fun measure(paint: Paint, reading: String, size: Float): Float = small.apply {
        set(paint)
        textSize = size
    }.measureText(reading)
}
