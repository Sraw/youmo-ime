/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

/** What a clipboard card shows of its entry, to reduce render time of very long text. */
object ClipboardExcerpt {
    const val BULLET = "•"

    /** No more of the text is looked at than [lines] full lines and their breaks; a [mask]ed one keeps its line breaks. */
    fun of(text: String, mask: Boolean = false, lines: Int = 4, chars: Int = 128): String = buildString {
        // a very long text is not scanned to its end, yet the lines after a long one still show
        val scanEnd = minOf(text.length, lines * (chars + 1))
        var start = 0
        repeat(lines) {
            val lineBreak = (start until scanEnd).firstOrNull { text[it] == '\n' }
            var end = minOf(start + chars, lineBreak ?: scanEnd)
            // not into a surrogate pair: half of one is drawn as a box
            if (end > start && Character.isHighSurrogate(text[end - 1])) end--
            append(if (mask) BULLET.repeat(end - start) else text.substring(start, end))
            if (lineBreak == null) return@buildString
            append('\n')
            start = lineBreak + 1
        }
    }
}
