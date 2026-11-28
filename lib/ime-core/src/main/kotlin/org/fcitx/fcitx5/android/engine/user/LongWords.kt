/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph
import org.fcitx.fcitx5.android.engine.pinyin.SyllableMatches
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry

/**
 * Entries of [MIN] syllables or more, by syllables: the sentences [UserModel.completions] offers whole where the
 * input reads their start. [places] is each one's place among the imports, -1 for none.
 */
internal class LongWords(private val ids: IntArray, private val entries: List<Entry>, private val places: IntArray) {
    private val trie = SyllableTrie().also { t -> entries.forEachIndexed { i, e -> t.add(e.syllables, i) } }

    val size: Int get() = ids.size

    fun id(index: Int) = ids[index]

    fun entry(index: Int) = entries[index]

    fun place(index: Int) = places[index]

    /** For tests: the trie steps and nodes the last [find] took, its bound. */
    var walked = 0
        private set

    /**
     * Each entry longer than [graph] whose start the whole input reads from [SyllableGraph.start], [least] syllables
     * typed at least (one more where a key stood for an initial before the last): [found] with its index. Not over
     * raw text or a slipped key, nor over an initial alone where [typedOnly].
     */
    fun find(graph: SyllableGraph, least: Int, typedOnly: Boolean, found: (index: Int) -> Unit) {
        walked = 0
        offered = 0
        if (size > 0) walk(graph, graph.start, 0, 0, 0, least, typedOnly, found)
    }

    private var offered = 0

    private fun walk(graph: SyllableGraph, at: Int, node: Int, typed: Int, initials: Int, least: Int, typedOnly: Boolean, found: (Int) -> Unit) {
        for (e in graph.edges(at)) {
            val kind = graph.kind(e)
            if (!reads(graph, e, kind, typedOnly)) continue
            val matches = graph.matches(e)
            val to = graph.to(e)
            for (i in 0 until matches.size) {
                val flags = matches.flags(i)
                val child = if (reads(flags, typedOnly)) trie.child(node, matches.syllable(i)) else -1
                if (child < 0) continue
                if (++walked > MAX_WALKED) return
                val initial = kind == SyllableGraph.Kind.INITIAL || flags and SyllableMatches.ABBREV != 0
                if (to < graph.end) {
                    walk(graph, to, child, typed + 1, initials + if (initial) 1 else 0, least, typedOnly, found)
                } else if (typed + 1 >= least + if (initials > 0) 1 else 0) {
                    below(child, found)
                }
            }
        }
    }

    private fun reads(graph: SyllableGraph, e: Int, kind: SyllableGraph.Kind, typedOnly: Boolean) =
        kind != SyllableGraph.Kind.RAW && !graph.isSlip(e) && !(typedOnly && kind == SyllableGraph.Kind.INITIAL)

    private fun reads(flags: Int, typedOnly: Boolean) = flags and SyllableMatches.NEIGHBOUR == 0 && !(typedOnly && flags and SyllableMatches.ABBREV != 0)

    // the entries under [node], not at it: those the input reads whole are the decoder's
    private fun below(node: Int, found: (Int) -> Unit) {
        val stack = ArrayDeque<Int>()
        stack.addLast(node)
        var first = true
        while (stack.isNotEmpty() && walked < MAX_WALKED && offered < MAX_FOUND) {
            val n = stack.removeLast()
            walked++
            if (!first) {
                for (w in 0 until trie.wordCount(n)) {
                    found(trie.word(n, w))
                    offered++
                }
            }
            first = false
            for (c in trie.childCount(n) - 1 downTo 0) stack.addLast(trie.childAt(n, c))
        }
    }

    companion object {
        /** Syllables an entry has at least: 4 are mostly idioms, typed whole in a breath. */
        const val MIN = 5

        /** Syllables typed before one is offered. */
        const val TYPED = 3

        // a key's bound per tree: a few hundred steps over a sparse trie, whatever the input
        const val MAX_WALKED = 512
        private const val MAX_FOUND = 16
    }
}
