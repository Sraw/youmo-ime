/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.input.bar.CandidateBarHeight

/**
 * The candidate bar's and the expanded page's measures, by the board crate's `bar_layout` and `expanded_layout` through
 * plain JNI (the ffi crate's `bar_door.rs`): numbers alone cross as a key lays the bar out. On any thread. Where the library
 * did not load no word is listed, and the bar is its default size.
 */
object RustBar {
    /** A word as drawn, its readings counted. */
    abstract class Word {
        /** Px of the word up to [end]; of "…" for -1. Asked from inside a call: it calls nothing of the library. */
        abstract fun start(end: Int): Float
    }

    /** A word of no more characters is never cut: [cut] need not be asked. */
    const val NEVER_CUT = 5

    private const val DEFAULT_PADDING_DP = 9

    fun heightDp(textSp: Int, reading: ReadingStyle, percent: Double): Int =
        if (TouchLibrary.loaded) height(textSp, reading == ReadingStyle.PINYIN, percent) else CandidateBarHeight.DEFAULT_DP

    /** The space on each side of a candidate. */
    fun paddingDp(textSp: Int): Int = if (TouchLibrary.loaded) padding(textSp) else DEFAULT_PADDING_DP

    /** Where [text], [width] px wide and its label and comment [aside], is cut on a bar whose words have [room], -1 where it is shown whole. */
    fun cut(word: Word, text: String, room: Int, width: Float, aside: Float): Int =
        if (TouchLibrary.loaded) cutAt(word, text, room, width, aside) else -1

    /** The least px of an English word in a room [width] wide, each followed by [trailing]. */
    fun englishSlot(width: Int, trailing: Int): Int = if (TouchLibrary.loaded) slot(width, trailing) else 0

    /**
     * How many of [listed] words show, the first always: [sizes] has the px the first [measured] want, up to the first past
     * [width], and is left with what those shown get. [total]: with those behind ⌄, below 0 where not told. Not [fills]: the
     * row is only as wide as its words. [most]: 候选栏最多显示几个词, 0 for 自动.
     */
    @Suppress("LongParameterList")
    fun row(
        sizes: IntArray, measured: Int, listed: Int, total: Int, width: Int, trailing: Int, least: Int, english: Boolean, fills: Boolean,
        most: Int = 0,
    ): Int = if (TouchLibrary.loaded) fit(sizes, measured, listed, total, width, trailing, least, english, fills, most) else 0

    /** The expanded page's. */
    fun columns(landscape: Boolean): Int = if (TouchLibrary.loaded) columnsAcross(landscape) else 1

    /** The px of a bar button's icon drawn [dp] at 100%: [percent] of it as the theme says, no more than a slot [cell] px wide in a row [row] px high holds. */
    fun iconSide(dp: Int, percent: Double, cell: Int, row: Int, density: Float): Int =
        if (TouchLibrary.loaded) iconSideOf(dp, percent, cell, row, density) else (dp * density).toInt()

    /** The icon [name]'s % by [rules], a "name\tscenes\tpercent" line each, the winning one last; null where they set none. */
    fun iconPercent(name: String, rules: String): Double? =
        if (TouchLibrary.loaded) iconPercentOf(name, rules).takeIf { it > 0 } else null

    /** 展开候选's bar under the list and keys, the list's rows [row] px high. */
    fun filterBarHeight(row: Int): Int = if (TouchLibrary.loaded) filterBarHeightOf(row) else row

    /**
     * What that bar filters [im]'s candidates by: [FILTER_NONE] (no bar), [FILTER_KINDS] (strokes or tones, the
     * key between them) or [FILTER_TONES] (tones alone); 全/单 and × in each.
     */
    fun filterBar(im: String): Int = if (TouchLibrary.loaded) filterBarOf(im) else FILTER_NONE

    const val FILTER_NONE = 0
    const val FILTER_KINDS = 2
    const val FILTER_TONES = 3

    /**
     * The columns of [columns] each word takes into [spans], the first from column [at]; [ems] the [n] words' widths, the
     * last only for the one before it unless the list [ends] there.
     */
    @Suppress("LongParameterList")
    fun cells(columns: Int, at: Int, ems: FloatArray, n: Int, ends: Boolean, spans: IntArray) {
        if (TouchLibrary.loaded) spans(columns, at, ems, n, ends, spans) else spans.fill(1)
    }

    @JvmStatic private external fun height(textSp: Int, pinyin: Boolean, percent: Double): Int
    @JvmStatic private external fun padding(textSp: Int): Int
    @JvmStatic private external fun cutAt(word: Word, text: String, room: Int, width: Float, aside: Float): Int
    @JvmStatic private external fun slot(width: Int, trailing: Int): Int
    @Suppress("LongParameterList")
    @JvmStatic private external fun fit(
        sizes: IntArray, measured: Int, listed: Int, total: Int, width: Int, trailing: Int, least: Int, english: Boolean, fills: Boolean,
        most: Int,
    ): Int
    @JvmStatic private external fun columnsAcross(landscape: Boolean): Int
    @JvmStatic private external fun filterBarHeightOf(row: Int): Int

    @JvmStatic private external fun iconPercentOf(name: String, rules: String): Double
    @JvmStatic private external fun iconSideOf(dp: Int, percent: Double, cell: Int, row: Int, density: Float): Int
    @JvmStatic private external fun filterBarOf(im: String): Int
    @Suppress("LongParameterList")
    @JvmStatic private external fun spans(columns: Int, at: Int, ems: FloatArray, n: Int, ends: Boolean, spans: IntArray)
}
