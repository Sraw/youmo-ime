/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph
import org.fcitx.fcitx5.android.engine.pinyin.Syllables

/**
 * 拆字 for 双拼, after [ShuangpinSegmenter.CAPITAL_U]: the parts typed in [scheme]'s keys and as full pinyin both
 * read, the scheme's characters first ([base] looks up full pinyin). Only exact readings: a fuzzy or slipped
 * one would offer rare characters nobody spelled.
 */
class ShuangpinParts(scheme: ShuangpinScheme, private val base: PartsLookup) : PartsLookup {

    private val segmenter = ShuangpinSegmenter(scheme, typos = false, abbreviations = false)

    override val key: Char get() = ShuangpinSegmenter.CAPITAL_U

    override fun of(letters: String): List<Pair<String, String>> {
        val found = LinkedHashMap<String, Pair<String, String>>()
        val spelt = readings(letters) + listOfNotNull(letters.takeIf { it.isNotEmpty() && it.all { c -> c in 'a'..'z' } })
        for (pinyin in spelt.distinct()) base.of(pinyin).forEach { found.putIfAbsent(it.first, it) }
        return found.values.toList()
    }

    override fun shownIn(text: String, before: String, hint: String?) = base.shownIn(text, before, hint)

    /** [keys] as the full pinyin of whole syllables, each way they cut. */
    internal fun readings(keys: String): List<String> {
        if (keys.isEmpty()) return emptyList()
        val graph = segmenter.segment(keys)
        val out = ArrayList<String>()
        fun walk(at: Int, spelt: String) {
            if (out.size >= MAX_READINGS) return
            if (at == graph.end) {
                out += spelt
                return
            }
            for (edge in graph.edges(at)) {
                if (graph.kind(edge) != SyllableGraph.Kind.SYLLABLE) continue
                val m = graph.matches(edge)
                for (i in 0 until m.size) {
                    if (m.flags(i) == 0) walk(graph.to(edge), spelt + Syllables.spelling(m.syllable(i)))
                }
            }
        }
        walk(0, "")
        return out
    }

    private companion object {
        // a, e, o alone and two-way keys (lo, 首道's dk) multiply: past this many the parts were mistyped anyway
        const val MAX_READINGS = 16
    }
}
