/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.reading

import org.fcitx.fcitx5.android.engine.stroke.StrokeShape

/**
 * A character's card: its readings in pinyin and zhuyin with up to two example words each, in candidate
 * order; radical, strokes, parts with readings, and stroke order by shape (one the mainland's table lacks,
 * by kind only: 國 丨乛一…). Unknown fields are null and left out.
 */
data class CharCard(
    val text: String,
    val readings: List<Row>,
    val radical: String?,
    val strokes: Int?,
    val parts: List<Part>?,
    val strokeOrder: List<StrokeShape>?,
) {
    /** [zhuyin] is empty for an unwritable syllable or unknown tone; [inWord]: the reading in the word the card was opened from, drawn first in accent colour. */
    data class Row(val pinyin: String, val zhuyin: String, val examples: List<String>, val inWord: Boolean = false)

    /** [pinyin] is the commonest reading, null for none (丅). */
    data class Part(val text: String, val pinyin: String?)

    /** One TalkBack sentence: 行，读音 xíng、háng，部首 彳，6 画，拆字 彳 亍，笔顺 撇、撇、竖、横、横、竖钩. */
    fun spoken(words: Words): String = buildList {
        add(text)
        if (readings.isNotEmpty()) add(words.readings + readings.joinToString(words.between) { it.pinyin })
        radical?.let { add(words.radical + it) }
        strokes?.let { add(words.strokes(it)) }
        parts?.let { p -> add(words.parts + p.joinToString(" ") { it.text }) }
        strokeOrder?.let { o -> add(words.order + o.joinToString(words.between) { words.stroke(it) }) }
    }.joinToString(words.comma)

    /** 丿丿丨一一亅; null for none. */
    fun orderShown(): String? = strokeOrder?.joinToString("") { it.shown.toString() }

    /** 彳 亍（chì chù）, — for a part without reading; null for none. */
    fun partsShown(): String? = parts?.let { p ->
        val read = p.map { it.pinyin ?: UNKNOWN }
        p.joinToString(" ") { it.text } + if (read.all { it == UNKNOWN }) "" else read.joinToString(" ", "（", "）")
    }

    /** The app-language labels [spoken] reads, [stroke] a shape's name (竖钩). */
    class Words(
        val readings: String,
        val radical: String,
        val parts: String,
        val order: String,
        val between: String,
        val comma: String,
        val strokes: (Int) -> String,
        val stroke: (StrokeShape) -> String,
    )

    companion object {
        private const val UNKNOWN = "—"
    }
}

/** A candidate's reading of a character, for its word-card row or card's first row; [tone] null where unknown (䏝 chun). */
data class CardReading(val syllable: Int, val tone: Int?)
