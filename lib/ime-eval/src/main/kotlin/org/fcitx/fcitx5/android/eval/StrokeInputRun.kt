/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.StrokeSession
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import java.util.Locale

/**
 * What 笔画 costs to type: each sample's characters stroke by stroke in [order] (the mainland's, else the table's
 * first), the text before as context, every key timed; and its [words] by 分词, k strokes of each character.
 */
class StrokeInputRun(
    private val session: StrokeSession,
    private val order: (Char) -> String?,
    private val words: (String) -> List<String> = { emptyList() },
) {

    /** A character's: the strokes after which it was first, or on the first page (-1 never). */
    data class CharOutcome(val strokes: Int, val firstAfter: Int, val pageAfter: Int)

    /** A word's: the strokes of each character after which it was first by 分词 (-1 not within [MAX_WORD_STROKES]); its keys one by one. */
    data class WordOutcome(val length: Int, val firstAt: Int, val charKeys: Int?)

    data class Result(val chars: List<CharOutcome>, val words: List<WordOutcome>, val keyMicros: List<Long>, val skipped: Int) {
        fun rows(): List<String> {
            val sorted = keyMicros.sorted()
            fun ms(p: Int) = (Metrics.percentile(sorted, p) ?: 0) / MICROS_PER_MS
            val found = chars.filter { it.firstAfter >= 0 }
            fun pct(n: Int, of: Int) = 100.0 * n / of.coerceAtLeast(1)
            val rows = mutableListOf(
                "characters %d (left out: %d, no strokes)".format(Locale.ROOT, chars.size, skipped),
                "a key: n %d  p50 %.2f ms  p95 %.2f ms  max %.2f ms".format(Locale.ROOT, sorted.size, ms(50), ms(95), (sorted.lastOrNull() ?: 0) / MICROS_PER_MS),
                "first at last: %.1f%%; keys a character to first (strokes + space) %.2f, its strokes %.2f".format(
                    Locale.ROOT, pct(found.size, chars.size), found.map { it.firstAfter + 1.0 }.average(), chars.map { it.strokes.toDouble() }.average(),
                ),
                "keys a character to the first page (strokes + tap) %.2f".format(Locale.ROOT, chars.filter { it.pageAfter >= 0 }.map { it.pageAfter + 1.0 }.average()),
            )
            rows += (1..SHOWN_STROKES).map { k -> "first within %d strokes: %5.1f%%".format(Locale.ROOT, k, pct(chars.count { it.firstAfter in 0..k }, chars.size)) }
            if (words.isNotEmpty()) {
                rows += "words %d (2–4 characters)".format(Locale.ROOT, words.size)
                rows += (1..MAX_WORD_STROKES).map { k -> "word first by 分词, %d stroke(s) a character: %5.1f%%".format(Locale.ROOT, k, pct(words.count { it.firstAt in 1..k }, words.size)) }
                val both = words.filter { it.firstAt > 0 && it.charKeys != null }
                // k strokes a character, a 分词 between, the pick
                val wordKeys = both.map { it.firstAt * it.length + (it.length - 1) + 1.0 }.average()
                rows += "keys a word found both ways: by 分词 %.2f, a character at a time %.2f (n %d)".format(
                    Locale.ROOT, wordKeys, both.map { it.charKeys!!.toDouble() }.average(), both.size,
                )
            }
            return rows
        }
    }

    private val keyMicros = ArrayList<Long>()

    private fun key(c: Char): Snapshot {
        val start = System.nanoTime()
        return session.apply(Action.Key(c)).also { keyMicros += (System.nanoTime() - start) / NANOS_PER_MICRO }
    }

    private fun begin(before: String) {
        session.apply(Action.Reset)
        session.apply(Action.Context(before, host = true))
    }

    private fun screen(stroke: Char) = StrokeKeys.CHARS[Strokes.KEYS.indexOf(stroke)]

    /** [c] typed after [before]; null for one with no strokes. */
    fun char(c: Char, before: String): CharOutcome? {
        val strokes = order(c) ?: return null
        begin(before)
        var first = -1
        var page = -1
        for ((k, s) in strokes.withIndex()) {
            val shown = key(screen(s)).candidates
            if (page < 0 && shown.any { it.singleOrNull() == c }) page = k + 1
            if (shown.firstOrNull()?.singleOrNull() == c) {
                first = k + 1
                break
            }
        }
        return CharOutcome(strokes.length, first, page)
    }

    /** [word] by 分词, 1 to [MAX_WORD_STROKES] strokes of each character; [charKeys]: its characters' keys to first one by one. */
    fun word(word: String, before: String, charKeys: Int?): WordOutcome? {
        val orders = word.map { order(it) ?: return null }
        for (k in 1..MAX_WORD_STROKES) {
            begin(before)
            var shown: Snapshot? = null
            orders.forEachIndexed { i, o ->
                if (i > 0) shown = key(StrokeKeys.SPLIT)
                o.take(k).forEach { shown = key(screen(it)) }
            }
            if (shown?.candidates?.firstOrNull() == word) return WordOutcome(word.length, k, charKeys)
        }
        return WordOutcome(word.length, -1, charKeys)
    }

    /** Each key's time typing [keys] (h s p n z, `*`, `'`) afresh [times] times, after once untimed. */
    fun probe(keys: String, times: Int = PROBE_TIMES): List<Long> {
        val micros = ArrayList<Long>()
        repeat(times + 1) { n ->
            begin("")
            for (k in keys) {
                val start = System.nanoTime()
                session.apply(Action.Key(typed(k)))
                if (n > 0) micros += (System.nanoTime() - start) / NANOS_PER_MICRO
            }
        }
        return micros
    }

    private fun typed(k: Char) = when (k) {
        StrokeKeys.WILDCARD -> StrokeKeys.ANY
        StrokeKeys.SEPARATOR -> StrokeKeys.SPLIT
        else -> screen(k)
    }

    fun run(samples: List<Sample>): Result {
        // one character typed untimed first: the classes loaded are no sample's cost
        samples.firstNotNullOfOrNull { s -> s.expected.firstOrNull()?.let { char(it, "") } }
        keyMicros.clear()
        val chars = ArrayList<CharOutcome>()
        val found = ArrayList<WordOutcome>()
        var skipped = 0
        for (s in samples) {
            val text = s.expected
            val outcomes = text.mapIndexed { i, c -> char(c, s.context + text.substring(0, i)).also { if (it == null) skipped++ } }
            chars += outcomes.filterNotNull()
            var at = 0
            for (w in words(text)) {
                val from = text.indexOf(w, at).takeIf { it >= 0 } ?: continue
                at = from + w.length
                val each = outcomes.subList(from, at)
                val keys = if (each.all { it != null && it.firstAfter > 0 }) each.sumOf { it!!.firstAfter + 1 } else null
                word(w, s.context + text.substring(0, from), keys)?.let(found::add)
            }
        }
        return Result(chars, found, keyMicros.toList(), skipped)
    }

    companion object {
        const val MAX_WORD_STROKES = 3

        /** What a key costs where the index is least help: a first stroke, `*` (leading only a word's later character: idle it types itself), a word. */
        val PROBES = listOf(
            "h", "n", "h*", "h*z", "h**zz", "h****z", "hs*pn", "h'h", "hs'hs", "h'*z", "h'**zz", "h'*'p",
            // 分词 right after a whole character (我 phshzpn, 天 hhpn): the word walk with the most to look through
            "phshzpn'", "hhpn'", "nzpszhhhphsn'", "hsspzszhphpnnhhhszh'",
        )
        private const val PROBE_TIMES = 20
        private const val SHOWN_STROKES = 6
        private const val NANOS_PER_MICRO = 1000L
        private const val MICROS_PER_MS = 1000.0
    }
}
