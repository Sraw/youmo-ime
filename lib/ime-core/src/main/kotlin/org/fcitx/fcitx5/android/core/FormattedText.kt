/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

/** fcitx-utils/textformatflags.h, and [Corrected], this app's own. */
enum class TextFormatFlag(val flag: Int) {
    NoFlag(0),
    Underline(1 shl 3),
    HighLight(1 shl 4),
    DontCommit(1 shl 5),
    Bold(1 shl 6),
    Strike(1 shl 7),
    Italic(1 shl 8),
    /** Read other than as typed (a slip, a misspelling): the keyboard's code line draws it dimmer. */
    Corrected(1 shl 9),
}

fun Int.hasFlag(flag: TextFormatFlag) = this and flag.flag == flag.flag

data class FormattedText(
    val strings: Array<String>,
    val flags: IntArray,
    /** In Java String units. */
    val cursor: Int
) {

    constructor() : this(arrayOf(), intArrayOf(), -1)

    companion object {
        @JvmStatic
        val Empty = FormattedText()
    }

    val length: Int
        get() = strings.sumOf { it.length }

    override fun toString() = buildString { strings.forEach { append(it) } }

    fun isEmpty() = strings.all { it.isEmpty() }

    fun isNotEmpty() = strings.any { it.isNotEmpty() }

    /** With [range] (String units) marked: the pieces cut at its ends. */
    fun highlighted(range: IntRange): FormattedText {
        val texts = ArrayList<String>()
        val marks = ArrayList<Int>()
        var at = 0
        strings.forEachIndexed { i, piece ->
            val from = (range.first - at).coerceIn(0, piece.length)
            val to = (range.last + 1 - at).coerceIn(from, piece.length)
            val lit = flags[i] or TextFormatFlag.HighLight.flag
            for ((text, flag) in listOf(piece.take(from) to flags[i], piece.substring(from, to) to lit, piece.drop(to) to flags[i])) {
                if (text.isEmpty()) continue
                texts += text
                marks += flag
            }
            at += piece.length
        }
        return FormattedText(texts.toTypedArray(), marks.toIntArray(), cursor)
    }

    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (javaClass != other?.javaClass) return false

        other as FormattedText

        if (cursor != other.cursor) return false
        if (!flags.contentEquals(other.flags)) return false
        if (!strings.contentEquals(other.strings)) return false

        return true
    }

    override fun hashCode(): Int {
        var result = strings.contentHashCode()
        result = 31 * result + flags.contentHashCode()
        result = 31 * result + cursor
        return result
    }
}
