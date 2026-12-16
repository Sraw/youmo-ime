/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import java.util.BitSet

/**
 * The clipboard's search by letters: a Latin letter matches itself, any case; a Han character any of its
 * readings ([readingsOf]) in full or its start, so `gongyuan`, `gy` and `gyuan` all find 公园. Anything else
 * (digits, marks, spaces) breaks a match: the search keys have letters only.
 */
class ClipboardSearch(private val readingsOf: (codePoint: Int) -> Array<String>) {

    /** Where [query]'s letters first match in [text], as a range of its chars; null for none or no letters. */
    fun find(text: String, query: String): IntRange? = findLetters(text, letters(query))

    private fun findLetters(text: String, typed: String): IntRange? {
        if (typed.isEmpty()) return null
        val failed = Failed(typed.length)
        var start = 0
        while (start < text.length) {
            matchEnd(text, start, typed, 0, failed)?.let { return start until it }
            start += Character.charCount(text.codePointAt(start))
        }
        return null
    }

    /**
     * The first [limit] of [entries] [query] matches in, in their order, each with its match. [beforeEach] runs ahead
     * of each entry: a coroutine's `ensureActive`, so a search a newer key made stale stops.
     */
    fun <T> search(
        entries: List<T>,
        query: String,
        limit: Int = LIMIT,
        beforeEach: () -> Unit = {},
        text: (T) -> String,
    ): List<Pair<T, IntRange>> {
        val found = ArrayList<Pair<T, IntRange>>()
        val typed = letters(query)
        for (e in entries) {
            if (found.size >= limit) break
            beforeEach()
            findLetters(text(e), typed)?.let { found += e to it }
        }
        return found
    }

    /** The end (exclusive) of a match of [typed] from [q] at [i], or null. */
    private fun matchEnd(text: String, i: Int, typed: String, q: Int, failed: Failed): Int? {
        if (q == typed.length) return i
        if (i >= text.length || failed.has(i, q)) return null
        val c = text.codePointAt(i)
        val next = i + Character.charCount(c)
        var end: Int? = null
        if (c < ASCII) {
            if (Character.toLowerCase(c) == typed[q].code) end = matchEnd(text, next, typed, q + 1, failed)
        } else {
            val readings = readingsOf(c)
            var r = 0
            while (end == null && r < readings.size) {
                val reading = readings[r++]
                var taken = minOf(reading.length, typed.length - q)
                while (end == null && taken >= 1) {
                    if (typed.regionMatches(q, reading, 0, taken)) end = matchEnd(text, next, typed, q + taken, failed)
                    taken--
                }
            }
        }
        if (end == null) failed.add(i, q)
        return end
    }

    /**
     * The states that found no match: one fails the same from any start, so a long text is not walked again per
     * start. A state of no letters yet is tried once, by its start, and not kept; the bits come with the first other.
     */
    private class Failed(private val letters: Int) {
        private var bits: BitSet? = null

        fun has(i: Int, q: Int) = q > 0 && bits?.get(i * letters + q) == true

        fun add(i: Int, q: Int) {
            if (q > 0) (bits ?: BitSet().also { bits = it }).set(i * letters + q)
        }
    }

    companion object {
        private const val ASCII = 0x80
        private val NONE = emptyArray<String>()

        /** Results shown at most: a strip scrolled sideways, not a list to page through. */
        const val LIMIT = 64

        fun letters(query: String): String = query.lowercase().filter { it in 'a'..'z' }

        /**
         * Over the engine's character readings (syllable ids), spelled once here: a search asks per character. The
         * capital "syllables" are Latin letters, matched as letters; ü's lve and nve are also lue and nue, as often typed.
         */
        fun of(charSyllables: Map<Int, IntArray>): ClipboardSearch {
            val chars = charSyllables.keys.toIntArray().apply { sort() }
            val spelled = Array(chars.size) { k ->
                // an id off the table (data built for another one) is one reading lost, not every character's
                val readings = charSyllables.getValue(chars[k]).filter { it in 0 until Syllables.count }.map(Syllables::spelling)
                    .filter { it.first().isLowerCase() }
                (readings + readings.mapNotNull(U_AS_TYPED::get)).distinct().toTypedArray()
            }
            // a binary search, not a map: no boxed key per character looked at
            return ClipboardSearch { c -> chars.binarySearch(c).let { if (it >= 0) spelled[it] else NONE } }
        }

        private val U_AS_TYPED = mapOf("lve" to "lue", "nve" to "nue")

        /**
         * What a result shows of [text] with [match] in it: one line from up to [before] chars ahead of the match
         * (`…` for what is cut off), and where the match is in it.
         */
        fun excerpt(text: String, match: IntRange, before: Int = 6, chars: Int = 80): Pair<String, IntRange> {
            var from = maxOf(0, match.first - before)
            // not into a surrogate pair, at either end: half of one is drawn as a box
            if (from > 0 && Character.isLowSurrogate(text[from])) from--
            var end = minOf(text.length, maxOf(match.last + 1, from + chars))
            if (end < text.length && Character.isLowSurrogate(text[end])) end--
            val lead = if (from > 0) "…" else ""
            // one char for one: the match keeps its place
            val shown = lead + text.substring(from, end).map { if (it in LINE_BREAKS) ' ' else it }.joinToString("")
            val first = lead.length + match.first - from
            return shown to (first until minOf(shown.length, first + match.last + 1 - match.first))
        }

        private const val LINE_BREAKS = "\n\r\u000b\u000c\u0085\u2028\u2029"
    }
}
