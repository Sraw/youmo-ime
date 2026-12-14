/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.SourceException
import java.io.BufferedReader

/** Characters by their strokes typed `h s p n z` (点 is 捺), one order each: those starting so, commonest first by [score], unknown ones after by fewest strokes. */
class Strokes(internal val table: CodeTable, private val score: (String) -> Float) {

    /** Every entry, its character's likeliest first ([find]'s order); shared with [StrokeIndex]. */
    internal val order: IntArray by lazy {
        require(table.size < 1 shl INDEX_BITS) { "${table.size} entries" }
        // a sort of plain longs (it runs at the first key): score negated (non-negative, so bits order as values), strokes, table order
        val keys = LongArray(table.size) {
            val score = score(table.text(it)).takeIf(Float::isFinite) ?: Float.NEGATIVE_INFINITY
            val length = minOf(table.codeLength(it), (1 shl LENGTH_BITS) - 1)
            (java.lang.Float.floatToIntBits(maxOf(0f, -score)).toLong() shl Int.SIZE_BITS) or
                (length.toLong() shl INDEX_BITS) or it.toLong()
        }
        keys.sort()
        IntArray(keys.size) { (keys[it] and INDEX_MASK).toInt() }
    }

    // every entry by its character's code point, for 笔画筛选, made at the first stroke without making strings
    private val byChar: IntArray by lazy {
        val keys = LongArray(table.size) { (codePointOf(it).toLong() shl INDEX_BITS) or it.toLong() }
        keys.sort()
        IntArray(keys.size) { (keys[it] and INDEX_MASK).toInt() }
    }

    private fun charAt(i: Int) = codePointOf(byChar[i])

    /** Entry [e]'s character as a code point: a character past the BMP is two units. */
    fun codePointOf(e: Int): Int {
        val c = table.textChar(e, 0)
        if (Character.isHighSurrogate(c) && table.textLength(e) > 1) {
            val low = table.textChar(e, 1)
            if (Character.isLowSurrogate(low)) return Character.toCodePoint(c, low)
        }
        return c.code
    }

    /** Each entry's character as a code point, for 生僻字屏蔽 (RareGrid). */
    fun codePoints(): Sequence<Int> = (0 until table.size).asSequence().map(::codePointOf)

    private fun firstOf(c: Int): Int {
        var lo = 0
        var hi = byChar.size
        while (lo < hi) {
            val mid = (lo + hi) ushr 1
            if (charAt(mid) < c) lo = mid + 1 else hi = mid
        }
        return lo
    }

    /** Whether code point [c] is written in an order starting with [strokes]; false if unknown or nothing drawn. */
    fun startsWith(c: Int, strokes: CharSequence): Boolean {
        if (strokes.isEmpty()) return false
        var i = firstOf(c)
        while (i < byChar.size && charAt(i) == c) {
            val entry = byChar[i++]
            if (table.codeLength(entry) >= strokes.length && strokes.indices.all { table.codeKey(entry, it) == strokes[it] }) return true
        }
        return false
    }

    /** As [startsWith], [wildcard] standing for any one stroke; [whole]: an order of just as many strokes. */
    fun matches(c: Int, pattern: CharSequence, wildcard: Char, whole: Boolean = false): Boolean {
        if (pattern.isEmpty()) return !whole && firstOf(c).let { it < byChar.size && charAt(it) == c }
        var i = firstOf(c)
        while (i < byChar.size && charAt(i) == c) {
            if (entryMatches(byChar[i++], pattern, wildcard, whole)) return true
        }
        return false
    }

    internal fun entryMatches(entry: Int, pattern: CharSequence, wildcard: Char, whole: Boolean = false): Boolean {
        val length = table.codeLength(entry)
        if (if (whole) length != pattern.length else length < pattern.length) return false
        for (k in pattern.indices) {
            val p = pattern[k]
            if (p != wildcard && table.codeKey(entry, k) != p) return false
        }
        return true
    }

    fun scoreOf(text: String): Float = score(text)

    fun ordersOf(c: Int): List<String> {
        val orders = ArrayList<String>()
        var i = firstOf(c)
        while (i < byChar.size && charAt(i) == c) orders += table.code(byChar[i++])
        return orders
    }

    /** The characters whose strokes start with [strokes], likeliest first, each once, made as they are gone through. */
    fun find(strokes: String): Sequence<String> {
        if (strokes.isEmpty()) return emptySequence()
        val range = table.prefixRange(strokes)
        if (range.isEmpty()) return emptySequence()
        return sequence {
            val seen = HashSet<String>()
            val ranked = order.iterator()
            var left = range.last - range.first + 1
            while (left > 0) {
                val i = ranked.nextInt()
                if (i !in range) continue
                left--
                val text = table.text(i)
                if (seen.add(text)) yield(text)
            }
        }
    }

    companion object {
        private const val INDEX_BITS = 24
        private const val LENGTH_BITS = 8
        private const val INDEX_MASK = (1L shl INDEX_BITS) - 1

        const val KEYS = "hspnz"

        const val SHOWN = "一丨丿丶乛"

        fun shown(strokes: CharSequence) = strokes.map { SHOWN[KEYS.indexOf(it)] }.joinToString("")

        /**
         * A Rime stroke dictionary's lines (`字<TAB>strokes` after `...`), every order a line gives.
         *
         * @throws SourceException on a malformed line
         */
        fun read(text: BufferedReader, source: String): CodeTable.Builder {
            val builder = CodeTable.Builder()
            var data = false
            var longest = 0
            var number = 0
            text.forEachLine { line ->
                number++
                when {
                    !data -> data = line.trimEnd() == "..."
                    line.isBlank() || line.startsWith('#') -> {}
                    else -> {
                        val fields = line.trimEnd().split('\t')
                        val strokes = fields.getOrNull(1).orEmpty()
                        if (fields[0].isEmpty() || strokes.isEmpty() || strokes.any { it !in KEYS }) {
                            throw SourceException(source, number, "expected \"字<TAB>strokes\": $line")
                        }
                        if (fields[0].codePointCount(0, fields[0].length) == 1) {
                            builder.entry(strokes, fields[0])
                            longest = maxOf(longest, strokes.length)
                        }
                    }
                }
            }
            return builder.header("键码", KEYS).header("码长", longest.toString())
        }

        /**
         * One order a character: `lexicon/stroke-order.tsv`'s (`字<TAB>shapes`, [StrokeShape] codes) and
         * `lexicon/stroke-kinds.tsv`'s (`字<TAB>strokes`, [KEYS] letters) for every other character.
         *
         * @throws SourceException on a malformed line or a character twice
         */
        fun readOrders(orders: BufferedReader, ordersSource: String, kinds: BufferedReader, kindsSource: String): CodeTable.Builder {
            val builder = CodeTable.Builder()
            val seen = HashSet<String>()
            var longest = 0
            fun take(text: BufferedReader, source: String, keys: (String) -> String?) {
                text.lineSequence().forEachIndexed { n, line ->
                    if (line.isBlank() || line.startsWith('#')) return@forEachIndexed
                    val f = line.trimEnd('\r').split('\t')
                    val c = f[0]
                    val order = f.getOrNull(1)?.let(keys)
                    if (c.codePointCount(0, c.length) != 1 || order.isNullOrEmpty()) {
                        throw SourceException(source, n + 1, "expected \"字<TAB>strokes\": $line")
                    }
                    if (!seen.add(c)) throw SourceException(source, n + 1, "$c twice")
                    builder.entry(order, c)
                    longest = maxOf(longest, order.length)
                }
            }
            take(orders, ordersSource) { shapes ->
                shapes.split(' ').filter { it.isNotEmpty() }.map { StrokeShape.of(it) ?: return@take null }.let(StrokeShape::keys)
            }
            take(kinds, kindsSource) { it.takeIf { k -> k.all { c -> c in KEYS } } }
            return builder.header("键码", KEYS).header("码长", longest.toString())
        }
    }
}
