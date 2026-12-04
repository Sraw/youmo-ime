/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

import org.fcitx.fcitx5.android.engine.data.IntList
import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph.Kind

internal class GraphEdges private constructor(private val input: String, private val initialsAlone: Boolean) {
    private val firstEdge = IntArray(input.length + 2)
    private val from = IntList()
    private val to = IntList()
    private val kinds = ArrayList<Kind>()
    private val matches = ArrayList<SyllableMatches>()
    private val against = ArrayList<FloatArray?>()
    private val slips = ArrayList<Slips?>()

    /** An edge over [length] characters at [at], past any following separators; [taps] per match as [SyllableGraph.against]; [slip] for keys read as neighbours. */
    fun add(at: Int, length: Int, kind: Kind, m: SyllableMatches, taps: FloatArray? = null, slip: Slips? = null) {
        val end = skipSeparators(input, at + length)
        // 简拼 off: an initial alone only as the last syllable begun
        if (!initialsAlone && kind == Kind.INITIAL && end < input.length) return
        from += at
        to += end
        kinds += kind
        matches += m
        against += taps
        slips += slip
    }

    companion object {
        /** Where [walk] adds no edge, one character is kept as typed, so every path goes on; [initialsAlone] as [Segmenter.initialsAlone]. */
        fun build(input: String, lettersTyped: Boolean = true, initialsAlone: Boolean = true, walk: (at: Int, edges: GraphEdges) -> Unit): SyllableGraph {
            val n = input.length
            val edges = GraphEdges(input, initialsAlone)
            val start = skipSeparators(input, 0)
            val reachable = BooleanArray(n + 1).also { it[start] = true }
            for (at in 0..n) {
                edges.firstEdge[at] = edges.size
                if (at == n || !reachable[at]) continue
                val before = edges.size
                walk(at, edges)
                if (edges.size == before) edges.add(at, 1, Kind.RAW, SyllableMatches.EMPTY)
                for (e in before until edges.size) reachable[edges.to[e]] = true
            }
            edges.firstEdge[n + 1] = edges.size
            return edges.toGraph(start, lettersTyped)
        }

        /** Adds 拆字's one edge, the Latin U, where [input] starts in it ([NineKeyLetters.CHAIZI]) at [at]; whether it did. */
        fun addedChaizi(input: String, at: Int, edges: GraphEdges): Boolean {
            if (at != 0 || input.firstOrNull() != NineKeyLetters.CHAIZI) return false
            edges.add(0, 1, Kind.SYLLABLE, CHAIZI_U)
            return true
        }

        private val CHAIZI_U by lazy { SyllableMatches(intArrayOf(Syllables.id("U")), intArrayOf(0)) }

        fun skipSeparators(input: String, at: Int): Int {
            var i = at
            while (i < input.length && SyllableGraph.isSeparator(input[i])) i++
            return i
        }
    }

    private val size get() = from.size

    private fun toGraph(start: Int, lettersTyped: Boolean) =
        SyllableGraph(
            input, start, firstEdge, from.toArray(), to.toArray(), kinds.toTypedArray(), matches.toTypedArray(),
            against.takeIf { a -> a.any { it != null } }?.toTypedArray(),
            slips.takeIf { a -> a.any { it != null } }?.toTypedArray(),
            lettersTyped,
        )
}
