/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import org.fcitx.fcitx5.android.engine.pinyin.Syllables

/**
 * The clipboard's search by letters: a Latin letter matches itself, any case; a Han character any of its
 * readings ([syllablesOf]) in full or its start, so `gongyuan`, `gy` and `gyuan` all find 公园. Anything else
 * (digits, marks, spaces) breaks a match: the search keys have letters only.
 */
class ClipboardSearch(private val syllablesOf: (codePoint: Int) -> List<String>) {

    /** Where [query]'s letters first match in [text], as a range of its chars; null for none or no letters. */
    fun find(text: String, query: String): IntRange? {
        val typed = letters(query)
        if (typed.isEmpty()) return null
        // a state that failed fails from any start: kept across starts, a long text is not walked again per start
        val failed = HashSet<Long>()
        var start = 0
        while (start < text.length) {
            matchEnd(text, start, typed, 0, failed)?.let { return start until it }
            start += Character.charCount(text.codePointAt(start))
        }
        return null
    }

    /** The first [limit] of [entries] [query] matches in, in their order, each with its match. */
    fun <T> search(entries: List<T>, query: String, limit: Int = LIMIT, text: (T) -> String): List<Pair<T, IntRange>> =
        entries.asSequence().mapNotNull { e -> find(text(e), query)?.let { e to it } }.take(limit).toList()

    /** The end (exclusive) of a match of [typed] from [q] at [i], or null. */
    private fun matchEnd(text: String, i: Int, typed: String, q: Int, failed: HashSet<Long>): Int? {
        if (q == typed.length) return i
        if (i >= text.length) return null
        val key = i.toLong() * (typed.length + 1) + q
        if (key in failed) return null
        val c = text.codePointAt(i)
        val next = i + Character.charCount(c)
        val end = if (c < ASCII) {
            if (Character.toLowerCase(c) == typed[q].code) matchEnd(text, next, typed, q + 1, failed) else null
        } else {
            syllablesOf(c).firstNotNullOfOrNull { syllable ->
                (minOf(syllable.length, typed.length - q) downTo 1).firstNotNullOfOrNull { taken ->
                    if (typed.regionMatches(q, syllable, 0, taken)) matchEnd(text, next, typed, q + taken, failed) else null
                }
            }
        }
        if (end == null) failed += key
        return end
    }

    companion object {
        private const val ASCII = 0x80

        /** Results shown at most: a strip scrolled sideways, not a list to page through. */
        const val LIMIT = 64

        fun letters(query: String): String = query.lowercase().filter { it in 'a'..'z' }

        /** Over the engine's character readings (syllable ids); the capital "syllables" are Latin letters, matched as letters. */
        fun of(charSyllables: Map<Int, IntArray>): ClipboardSearch = ClipboardSearch { c ->
            charSyllables[c]?.map(Syllables::spelling)?.filter { s -> s.first().isLowerCase() }.orEmpty()
        }

        /**
         * What a result shows of [text] with [match] in it: one line from up to [before] chars ahead of the match
         * (`…` for what is cut off), and where the match is in it.
         */
        fun excerpt(text: String, match: IntRange, before: Int = 6, chars: Int = 80): Pair<String, IntRange> {
            var from = maxOf(0, match.first - before)
            // not into a surrogate pair
            if (from > 0 && Character.isLowSurrogate(text[from])) from--
            val lead = if (from > 0) "…" else ""
            val end = minOf(text.length, maxOf(match.last + 1, from + chars))
            val shown = lead + text.substring(from, end).replace('\n', ' ')
            val first = lead.length + match.first - from
            return shown to (first until minOf(shown.length, first + match.last + 1 - match.first))
        }
    }
}
