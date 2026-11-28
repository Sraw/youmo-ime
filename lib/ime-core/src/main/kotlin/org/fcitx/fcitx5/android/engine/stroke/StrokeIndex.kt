/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import java.util.PriorityQueue

/**
 * 笔画's characters by a pattern of [Strokes.KEYS] and [StrokeKeys.WILDCARD]s (one stroke each), a prefix of any
 * order the table has. [mainland] says whether a character's mainland order matches (null: unknown); one matched
 * by another order alone goes after the likelier ones, as most users write the mainland's.
 */
class StrokeIndex(
    private val strokes: Strokes,
    private val mainland: (codePoint: Int, pattern: CharSequence, whole: Boolean) -> Boolean? = { _, _, _ -> null },
) {
    private val table get() = strokes.table

    // synchronized, as the table's own order: made ahead on the warm-up thread
    private val rankOf: IntArray by lazy {
        val order = strokes.order
        IntArray(order.size).also { r -> order.forEachIndexed { i, e -> r[e] = i } }
    }

    /** The characters [pattern] starts, each once: the mainland's likeliest first, those of another order alone held back by [ALT_PENALTY]. */
    fun chars(pattern: String): Sequence<String> {
        if (pattern.isEmpty() || pattern.any { it != StrokeKeys.WILDCARD && it !in Strokes.KEYS }) return emptySequence()
        return sequence {
            val source = ranked(pattern)?.iterator() ?: strokes.order.asSequence().filter { strokes.entryMatches(it, pattern, StrokeKeys.WILDCARD) }.iterator()
            val seen = HashSet<Char>()
            val held = ArrayDeque<Pair<String, Float>>()
            for (e in source) {
                val c = table.textChar(e, 0)
                if (!seen.add(c)) continue
                val text = c.toString()
                if (heldBack(text, pattern)) {
                    held.addLast(text to strokes.scoreOf(text) - ALT_PENALTY)
                } else {
                    if (held.isNotEmpty()) {
                        val score = strokes.scoreOf(text)
                        while (held.isNotEmpty() && held.first().second >= score) yield(held.removeFirst().first)
                    }
                    yield(text)
                }
            }
            for (h in held) yield(h.first)
        }
    }

    /** Makes now what the first key would. */
    fun warm() {
        rankOf
    }

    /** Whether [text], one of [chars] of [pattern], matched only by an order not the mainland's. */
    fun heldBack(text: String, pattern: String): Boolean = text.length == 1 && mainland(text[0].code, pattern, false) == false

    /** Up to [n] characters written in just [pattern]'s strokes (the mainland's order where known), likeliest first. */
    fun whole(pattern: String, n: Int): List<String> {
        if (pattern.isEmpty() || n <= 0) return emptyList()
        val exact = expanded(pattern)?.flatMap { prefix ->
            val range = table.prefixRange(prefix)
            // a code sorts before every longer one it starts: the whole ones lead the range
            range.asSequence().takeWhile { table.codeLength(it) == prefix.length }.toList()
        } ?: (0 until table.size).filter { strokes.entryMatches(it, pattern, StrokeKeys.WILDCARD, whole = true) }
        return exact.asSequence().map { table.textChar(it, 0) }.distinct()
            .filter { c -> mainland(c.code, pattern, true) ?: true }
            .map { it.toString() }
            .sortedByDescending { strokes.scoreOf(it) }
            .take(n).toList()
    }

    // the entries [pattern] starts in rank order, where few enough to sort; null: walk the ranked table instead
    private fun ranked(pattern: String): IntArray? {
        val ranges = expanded(pattern)?.map { table.prefixRange(it) } ?: return null
        val total = ranges.sumOf { if (it.isEmpty()) 0L else (it.last - it.first + 1).toLong() }
        if (total > SORTED_MAX) return null
        val keys = LongArray(total.toInt())
        var k = 0
        val r = rankOf
        for (range in ranges) for (e in range) keys[k++] = (r[e].toLong() shl Int.SIZE_BITS) or e.toLong()
        keys.sort()
        return IntArray(keys.size) { keys[it].toInt() }
    }

    // [pattern] with each wildcard spelt out as every stroke; null past [EXPANDED_MAX] wildcards
    private fun expanded(pattern: String): List<String>? {
        val wild = pattern.count { it == StrokeKeys.WILDCARD }
        if (wild > EXPANDED_MAX) return null
        var out = listOf("")
        for (p in pattern) out = if (p == StrokeKeys.WILDCARD) out.flatMap { s -> Strokes.KEYS.map { s + it } } else out.map { it + p }
        return out
    }

    companion object {
        /** In the sentence model's log10 units: a character matched by another order alone ranks as one ten times rarer. */
        const val ALT_PENALTY = 1f

        // past this many entries the ranked table is walked instead, stopping once a page is found
        private const val SORTED_MAX = 4096L

        private const val EXPANDED_MAX = 3
    }
}

/**
 * Words of 2 to 4 characters by a pattern a character each (笔画's 分词), from a vocabulary of [count] ids;
 * [score] the likeliest first. Made at the first use: each word in the bucket of its characters' first strokes
 * (in several where a character's orders start differently), each bucket likeliest first.
 */
class StrokeWords(
    private val strokes: Strokes,
    private val count: Int,
    private val text: (Int) -> String,
    private val score: (Int) -> Float,
) {
    private class Buckets(val start: IntArray, val ids: IntArray)

    private val buckets: Buckets by lazy { made() }

    /** Makes the buckets now (ahead of the first 分词); how many places they hold. */
    fun build(): Int = buckets.ids.size

    private fun firstStrokes(): ByteArray {
        val t = strokes.table
        val first = ByteArray(Char.MAX_VALUE.code + 1)
        for (e in 0 until t.size) {
            val k = Strokes.KEYS.indexOf(t.codeKey(e, 0))
            if (k >= 0) first[t.textChar(e, 0).code] = (first[t.textChar(e, 0).code].toInt() or (1 shl k)).toByte()
        }
        return first
    }

    private fun made(): Buckets {
        val first = firstStrokes()
        val counts = IntArray(BUCKETS + 1)
        // a word's buckets: one pass to count, one to place
        fun each(id: Int, at: (Int) -> Unit) {
            val t = text(id)
            if (t.length !in MIN_LENGTH..MAX_LENGTH) return
            var buckets = intArrayOf(BASE[t.length])
            var unit = 1
            for (c in t) {
                val mask = first[c.code].toInt()
                if (mask == 0) return
                buckets = buckets.flatMap { b -> (0 until Strokes.KEYS.length).filter { mask and (1 shl it) != 0 }.map { b + it * unit } }.toIntArray()
                unit *= Strokes.KEYS.length
            }
            buckets.forEach(at)
        }
        for (id in 0 until count) each(id) { counts[it + 1]++ }
        for (b in 1..BUCKETS) counts[b] += counts[b - 1]
        val keys = LongArray(counts[BUCKETS])
        val next = counts.copyOf()
        for (id in 0 until count) {
            each(id) { b ->
                // scores are log probabilities, at most 0: negated, their bits order as the values
                val bits = java.lang.Float.floatToIntBits(maxOf(0f, -score(id)))
                keys[next[b]++] = (bits.toLong() shl Int.SIZE_BITS) or id.toLong()
            }
        }
        for (b in 0 until BUCKETS) java.util.Arrays.sort(keys, counts[b], counts[b + 1])
        return Buckets(counts, IntArray(keys.size) { keys[it].toInt() })
    }

    /**
     * The words whose i-th character starts with the i-th of [parts] (empty: any), likeliest first, each once;
     * looks at no more than [MAX_LOOKED] words ([MAX_LOOKED_ANY] where a part starts with `*`).
     */
    fun find(parts: List<String>): Sequence<String> {
        val n = parts.size
        if (n !in MIN_LENGTH..MAX_LENGTH) return emptySequence()
        var bucketIds = listOf(BASE[n])
        var unit = 1
        for (p in parts) {
            val f = p.firstOrNull()
            val strokes = if (f == null || f == StrokeKeys.WILDCARD) Strokes.KEYS.indices.toList() else listOf(Strokes.KEYS.indexOf(f).takeIf { it >= 0 } ?: return emptySequence())
            bucketIds = bucketIds.flatMap { b -> strokes.map { b + it * unit } }
            unit *= Strokes.KEYS.length
        }
        val most = if (parts.any { it.firstOrNull() == StrokeKeys.WILDCARD }) MAX_LOOKED_ANY else MAX_LOOKED
        return sequence {
            val b = buckets
            val queue = PriorityQueue<IntArray>(compareByDescending { score(b.ids[it[1]]) })
            for (id in bucketIds) if (b.start[id] < b.start[id + 1]) queue += intArrayOf(id, b.start[id])
            val seen = HashSet<Int>()
            var looked = 0
            while (queue.isNotEmpty() && looked < most) {
                val cursor = queue.poll()
                val word = b.ids[cursor[1]]
                if (++cursor[1] < b.start[cursor[0] + 1]) queue += cursor
                looked++
                if (word in seen) continue
                val t = text(word)
                if (matches(t, parts) && seen.add(word)) yield(t)
            }
        }
    }

    /** Whether [word]'s characters start with [parts] in turn, as [find] has it: for the user's own words. */
    fun matches(word: String, parts: List<String>): Boolean =
        word.length == parts.size && word.indices.all { i -> parts[i].isEmpty() || strokes.matches(word[i], parts[i], StrokeKeys.WILDCARD) }

    companion object {
        const val MIN_LENGTH = 2
        const val MAX_LENGTH = 4

        // where each length's buckets start: 25 of two characters, 125 of three, 625 of four
        private val BASE = intArrayOf(0, 0, 0, 25, 150)
        private const val BUCKETS = 775

        /** Past this many words looked at, no more are found: a rare pattern in a big bucket. */
        const val MAX_LOOKED = 40_000

        /** As [MAX_LOOKED] where a part starts with `*`: five buckets for it, so a pattern matching few walks them all (tens of ms). */
        const val MAX_LOOKED_ANY = 5_000
    }
}
