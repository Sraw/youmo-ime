/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

/**
 * A word's pinyin over its characters as one line: the characters side by side as the font sets them, the syllables
 * one gap apart, the same gap all along, each as near the middle of its character as that allows. A line wider than
 * the characters widens the word on both sides alike and stands centred over them; the characters never part.
 * iOS's CandidateFace and HarmonyOS's Readings.ets lay it out the same.
 */
object ReadingLine {

    /** The least gap between two syllables, of the readings' size: about a space. */
    const val GAP = 0.3f

    /**
     * [width] of the word, its characters from [textLeft]; [readingLefts] each character's reading's left, NaN where
     * it has none. All from the word's left.
     */
    class Placed(val width: Float, val textLeft: Float, val readingLefts: FloatArray)

    /** [advances] of the characters, [widths] of their readings (0: none), [gap] the least between two, px. */
    fun place(advances: FloatArray, widths: FloatArray, gap: Float): Placed {
        val text = advances.sum()
        val read = widths.indices.filter { widths[it] > 0f }
        val lefts = FloatArray(advances.size) { Float.NaN }
        if (read.isEmpty()) return Placed(text, 0f, lefts)
        // how far each would have to start from the first's start to stand over its character: a straight line through
        // those, its slope the gap, fitted by least squares
        var before = 0f
        var at = 0f
        val wanted = FloatArray(read.size)
        var r = 0
        for (i in advances.indices) {
            if (widths[i] > 0f) {
                wanted[r] = before + advances[i] / 2 - at - widths[i] / 2
                at += widths[i]
                r++
            }
            before += advances[i]
        }
        val n = read.size
        val mid = (n - 1) / 2f
        val mean = wanted.average().toFloat()
        var spread = 0f
        var along = 0f
        for (k in 0 until n) {
            spread += (k - mid) * (k - mid)
            along += (k - mid) * (wanted[k] - mean)
        }
        val g = if (n < 2) 0f else maxOf(along / spread, gap)
        val line = at + g * (n - 1)
        val width = maxOf(text, line)
        val textLeft = (width - text) / 2
        // from the characters' start; kept over the word, so a line wider than them stands centred. Not coerceIn: for
        // such a line its two bounds are equal but in floats may come out a ulp the wrong way round, and it throws
        val start = minOf(maxOf(mean - g * mid, -textLeft), text + textLeft - line)
        var x = textLeft + start
        read.forEach { i ->
            lefts[i] = x
            x += widths[i] + g
        }
        return Placed(width, textLeft, lefts)
    }
}
