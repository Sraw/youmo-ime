/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph
import org.fcitx.fcitx5.android.engine.pinyin.SyllableMatches
import org.fcitx.fcitx5.android.engine.pinyin.Syllables

/**
 * Entries of [MIN] syllables or more, each by an index [keys] reads, sorted by syllables: the sentences
 * [UserModel.completions] offers whole where the input reads their start. A start is a range of [order] and the next
 * syllable a narrower one by binary search, so a hundred thousand imports take an int each, not a trie's nodes.
 */
internal class LongWords private constructor(val order: IntArray, private val keys: Keys) {

    /** An entry's syllables by its index. */
    interface Keys {
        fun length(index: Int): Int

        fun syllable(index: Int, at: Int): Int
    }

    val size: Int get() = order.size

    /** For tests: the steps and entries the last [find] took, its bound. */
    var walked = 0
        private set

    private var offered = 0

    /** These and [added] (any order). */
    fun with(added: IntArray): LongWords {
        if (added.isEmpty()) return this
        val more = sort(added, keys)
        val out = IntArray(order.size + more.size)
        // each new one's place found by binary search, the runs between copied whole
        var from = 0
        for ((j, index) in more.withIndex()) {
            var lo = from
            var hi = order.size
            while (lo < hi) {
                val mid = (lo + hi) ushr 1
                if (compare(order[mid], index, keys) <= 0) lo = mid + 1 else hi = mid
            }
            order.copyInto(out, from + j, from, lo)
            out[lo + j] = index
            from = lo
        }
        order.copyInto(out, from + more.size, from, order.size)
        return LongWords(out, keys)
    }

    /** Those [kept] says to keep, the rest let go. */
    fun keeping(kept: (index: Int) -> Boolean): LongWords {
        val out = IntArray(order.size)
        var n = 0
        for (index in order) if (kept(index)) out[n++] = index
        return if (n == order.size) this else LongWords(out.copyOf(n), keys)
    }

    /**
     * Each entry longer than [graph] whose start the whole input reads from [SyllableGraph.start], [least] syllables
     * typed at least (one more where a key stood for an initial before the last): [found] with its index. Not over
     * raw text or a slipped key, nor over an initial alone where [typedOnly]. [found] says whether it took it.
     */
    fun find(graph: SyllableGraph, least: Int, typedOnly: Boolean, found: (index: Int) -> Boolean) {
        walked = 0
        offered = 0
        if (size > 0) walk(graph, graph.start, 0, size, 0, 0, least, typedOnly, found)
    }

    // [from, to) of [order]: the entries whose first [typed] syllables the input so far reads
    private fun walk(
        graph: SyllableGraph, at: Int, from: Int, to: Int, typed: Int, initials: Int, least: Int, typedOnly: Boolean, found: (Int) -> Boolean,
    ) {
        for (e in graph.edges(at)) {
            val kind = graph.kind(e)
            if (!reads(graph, e, kind, typedOnly)) continue
            val matches = graph.matches(e)
            val next = graph.to(e)
            for (i in 0 until matches.size) {
                // past the bound below, every frame up the walk stops too
                if (walked > MAX_WALKED) return
                val flags = matches.flags(i)
                val s = matches.syllable(i)
                val lo = if (reads(flags, typedOnly)) first(from, to, typed, s) else to
                val hi = if (lo < to) first(lo, to, typed, s + 1) else lo
                if (lo == hi) continue
                if (++walked > MAX_WALKED) return
                val initial = kind == SyllableGraph.Kind.INITIAL || flags and SyllableMatches.ABBREV != 0
                if (next < graph.end) {
                    walk(graph, next, lo, hi, typed + 1, initials + if (initial) 1 else 0, least, typedOnly, found)
                } else if (typed + 1 >= least + if (initials > 0) 1 else 0) {
                    below(lo, hi, typed + 1, found)
                }
            }
        }
    }

    // the first of [from, to) whose syllable [at] is [s] or after; one that ends before [at] comes first
    private fun first(from: Int, to: Int, at: Int, s: Int): Int {
        var lo = from
        var hi = to
        while (lo < hi) {
            val mid = (lo + hi) ushr 1
            if (syllableOrEnd(order[mid], at) < s) lo = mid + 1 else hi = mid
        }
        return lo
    }

    private fun syllableOrEnd(index: Int, at: Int) = if (at < keys.length(index)) keys.syllable(index, at) else -1

    private fun reads(graph: SyllableGraph, e: Int, kind: SyllableGraph.Kind, typedOnly: Boolean) =
        kind != SyllableGraph.Kind.RAW && !graph.isSlip(e) && !(typedOnly && kind == SyllableGraph.Kind.INITIAL)

    private fun reads(flags: Int, typedOnly: Boolean) = flags and SyllableMatches.NEIGHBOUR == 0 && !(typedOnly && flags and SyllableMatches.ABBREV != 0)

    // the entries longer than [typed]: those the input reads whole are the decoder's
    private fun below(from: Int, to: Int, typed: Int, found: (Int) -> Boolean) {
        var k = from
        while (k < to && walked < MAX_WALKED && offered < MAX_FOUND) {
            val index = order[k++]
            walked++
            if (keys.length(index) > typed && found(index)) offered++
        }
    }

    companion object {
        /** Syllables an entry has at least: 4 are mostly idioms, typed whole in a breath. */
        const val MIN = 5

        /** Syllables typed before one is offered. */
        const val TYPED = 3

        // a key's bound per tree: a few hundred steps, whatever the input
        const val MAX_WALKED = 512

        // enough taken for the most used to be among them, those turned down (blocked, gone) not counted
        private const val MAX_FOUND = 64

        // the first syllables packed beside an index into a long, sorted as primitives; ties then by all
        private const val PACKED = 4
        private const val INDEX_BITS = 21
        private const val SMALL_GROUP = 16
        private val SYLLABLE_BITS = Int.SIZE_BITS - Integer.numberOfLeadingZeros(Syllables.count)

        // the sign bit left clear, else the longs sort wrong without a word
        internal fun packs(syllableBits: Int) = PACKED * syllableBits + INDEX_BITS < Long.SIZE_BITS

        init {
            check(packs(SYLLABLE_BITS)) { "${Syllables.count} syllables do not pack beside an index" }
        }

        fun of(indices: IntArray, keys: Keys) = LongWords(sort(indices, keys), keys)

        private fun compare(a: Int, b: Int, keys: Keys): Int {
            val n = minOf(keys.length(a), keys.length(b))
            for (at in 0 until n) {
                val c = keys.syllable(a, at).compareTo(keys.syllable(b, at))
                if (c != 0) return c
            }
            return keys.length(a).compareTo(keys.length(b))
        }

        private fun sort(indices: IntArray, keys: Keys): IntArray {
            if (indices.any { it >= 1 shl INDEX_BITS }) return indices.sortedWith { a, b -> compare(a, b, keys) }.toIntArray()
            val packed = LongArray(indices.size) { k ->
                val i = indices[k]
                var key = 0L
                for (at in 0 until PACKED) key = key shl SYLLABLE_BITS or keys.syllable(i, at).toLong()
                key shl INDEX_BITS or i.toLong()
            }
            packed.sort()
            val out = IntArray(packed.size) { (packed[it] and (1L shl INDEX_BITS) - 1).toInt() }
            var k = 0
            while (k < out.size) {
                var end = k + 1
                while (end < out.size && packed[end] ushr INDEX_BITS == packed[k] ushr INDEX_BITS) end++
                if (end - k > SMALL_GROUP) {
                    out.copyOfRange(k, end).sortedWith { a, b -> compare(a, b, keys) }.toIntArray().copyInto(out, k)
                } else {
                    // most share their first syllables with a few at most: one by one, nothing boxed
                    for (m in k + 1 until end) {
                        val index = out[m]
                        var at = m
                        while (at > k && compare(out[at - 1], index, keys) > 0) out[at] = out[--at]
                        out[at] = index
                    }
                }
                k = end
            }
            return out
        }
    }
}
