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
class ShuangpinParts(private val scheme: ShuangpinScheme, private val base: PartsLookup) : PartsLookup {

    // built at the first U, not with every 双拼 session
    private val segmenter by lazy { ShuangpinSegmenter(scheme, typos = false, abbreviations = false) }

    override val key: Char get() = ShuangpinSegmenter.CAPITAL_U

    override fun of(letters: String): List<Pair<String, String>> {
        val found = LinkedHashMap<String, Pair<String, String>>()
        // a key of two initials (乱序17) reads several spellings: each one's commonest before any one's rarer
        val read = readingsOnce(letters).map(base::of)
        for (place in 0 until (read.maxOfOrNull { it.size } ?: 0)) for (r in read) r.getOrNull(place)?.let { found.putIfAbsent(it.first, it) }
        if (asPinyin(letters)) base.of(letters).forEach { found.putIfAbsent(it.first, it) }
        return found.values.toList()
    }

    override fun shownIn(text: String, before: String, hint: String?) = base.shownIn(text, before, hint)

    override fun spelling(letters: String): List<String>? {
        if (!asPinyin(letters) || base.of(letters).isEmpty() || readingsOnce(letters).any { base.of(it).isNotEmpty() }) return null
        return syllables(letters)
    }

    // of() and spelling() ask at the same key: segmented once
    private var readFor: String? = null
    private var read: List<String> = emptyList()

    private fun readingsOnce(letters: String): List<String> {
        if (letters != readFor) {
            read = readings(letters)
            readFor = letters
        }
        return read
    }

    private fun asPinyin(letters: String) = letters.isNotEmpty() && letters.all { it in 'a'..'z' }

    /** [keys] as the full pinyin of whole syllables, each way they cut. */
    internal fun readings(keys: String): List<String> {
        if (keys.isEmpty()) return emptyList()
        val graph = segmenter.segment(keys)
        fun exact(edge: Int) = graph.kind(edge) == SyllableGraph.Kind.SYLLABLE && graph.matches(edge).let { m -> (0 until m.size).any { m.flags(it) == 0 } }
        // only ways on to the end are walked: a last key that ends no syllable (half the time while typing) costs nothing
        val reaches = BooleanArray(graph.end + 1).also { it[graph.end] = true }
        for (at in graph.end - 1 downTo 0) reaches[at] = graph.edges(at).any { exact(it) && reaches[graph.to(it)] }
        val out = ArrayList<String>()
        fun walk(at: Int, spelt: String) {
            if (out.size >= MAX_READINGS) return
            if (at == graph.end) {
                out += spelt
                return
            }
            for (edge in graph.edges(at)) {
                if (graph.kind(edge) != SyllableGraph.Kind.SYLLABLE || !reaches[graph.to(edge)]) continue
                val m = graph.matches(edge)
                for (i in 0 until m.size) {
                    if (m.flags(i) == 0) walk(graph.to(edge), spelt + Syllables.spelling(m.syllable(i)))
                }
            }
        }
        if (reaches[0]) walk(0, "")
        return out
    }

    // each syllable as long as it goes (xian, not xi an); a place that leads nowhere is tried once, or the cuts multiply
    private fun syllables(letters: String): List<String>? {
        val nowhere = BooleanArray(letters.length)
        fun from(at: Int): List<String>? {
            if (at == letters.length) return emptyList()
            if (nowhere[at]) return null
            for (to in minOf(letters.length, at + LONGEST) downTo at + 1) {
                val s = letters.substring(at, to)
                if (Syllables.id(s) < 0) continue
                from(to)?.let { return listOf(s) + it }
            }
            nowhere[at] = true
            return null
        }
        return from(0)
    }

    private companion object {
        // a, e, o alone and two-way keys (lo, 首道's dk) double the ways at each: past this many the parts were mistyped anyway
        const val MAX_READINGS = 16

        // zhuang, shuang
        const val LONGEST = 6
    }
}
