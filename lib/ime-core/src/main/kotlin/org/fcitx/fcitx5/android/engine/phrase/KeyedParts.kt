/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.SpellingIndex
import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph
import org.fcitx.fcitx5.android.engine.pinyin.Syllables

/**
 * 拆字 on grouped keys ([letters]), after [NineKeyLetters.CHAIZI]: each part spelling of [Chaizi] by every key string
 * it is typed with, its cuts into two to four whole syllables in [scheme]'s keys first (双拼), then as full pinyin.
 * Same keys: 双拼 readings first, then by place in the spelling (commonest first), then by [weight]; a character once.
 * Sorted key strings in one array, searched by halves: a hash map of the same is four times the size.
 *
 * Capped: a spelling's characters at [Chaizi.MAX] (8), its first 16 双拼 ways of typing it ([truncated] counts the
 * spellings with more), and 64 ways through fixed letters and bar-taken syllables a lookup tries.
 */
class KeyedParts private constructor(
    private val letters: NineKeyLetters,
    private val scheme: ShuangpinScheme?,
    private val spellings: Array<String>,
    private val chars: Array<List<String>>,
    private val keyChars: CharArray,
    // per key string: where its characters and its hits start, the last entry the ends
    private val keyStart: IntArray,
    private val hitStart: IntArray,
    // spelling shl 4 or place shl 1 or kind (1 full pinyin)
    private val hits: IntArray,
    private val longest: Int,
    /** Spellings with more 双拼 ways of typing them than are kept. */
    val truncated: Int,
) {
    /** Characters of the parts [typed] spells, best first; [typed] is the input after the marker: codes, fixed letters, bar-taken syllables. */
    fun of(typed: String): List<String> = found(typed).map { chars[it ushr SPELLING_SHIFT][(it ushr 1) and PLACE_MASK] }.distinct()

    /** [text]'s spelling where [typed] finds it: its full-pinyin syllables, each with where it ends in [typed]; null if not found. */
    fun spelling(typed: String, text: String): List<Pair<String, Int>>? {
        val tokens = tokens(typed) ?: return null
        for (hit in found(typed)) {
            val s = hit ushr SPELLING_SHIFT
            if (chars[s][(hit ushr 1) and PLACE_MASK] != text) continue
            return matching(tokens, spellings[s], hit and 1 == 1)
        }
        return null
    }

    val size: Int get() = keyStart.size - 1

    /** The table's own arrays, in bytes (the spellings and characters are [Chaizi]'s). */
    val bytes: Long get() = keyChars.size * 2L + (keyStart.size + hitStart.size + hits.size) * 4L

    private fun found(typed: String): List<Int> {
        val tokens = tokens(typed) ?: return emptyList()
        if (tokens.isEmpty() || tokens.size > longest) return emptyList()
        if (tokens.all { it.kind == Token.KEY }) return hitsOf(tokens.joinToString("") { it.text })
        // fixed letters and bar-taken syllables: each way they are keyed looked up, then each hit checked against them
        var ways = listOf("")
        for (t in tokens) {
            val options = keysOf(t)
            if (options.isEmpty()) return emptyList()
            ways = ways.flatMap { w -> options.map { w + it } }.distinct().take(WAYS)
        }
        val out = ArrayList<Int>()
        for (w in ways) for (hit in hitsOf(w)) if (hit !in out && matching(tokens, spellings[hit ushr SPELLING_SHIFT], hit and 1 == 1) != null) out += hit
        return out.sortedWith(compareBy({ it and 1 }, { (it ushr 1) and PLACE_MASK }))
    }

    private fun keysOf(t: Token): List<String> = when (t.kind) {
        Token.KEY -> listOf(t.text)
        Token.FIXED -> letters.keysOf(t.text[0]).map(Char::toString)
        else -> {
            val parts = SpellingIndex.split(t.text)
            val sp = when {
                scheme == null -> emptyList()
                Syllables.id(t.text) >= 0 && parts != null -> scheme.codes(parts.first, parts.second) + listOfNotNull(scheme.encode(Syllables.id(t.text)))
                else -> scheme.initialKeys(t.text).map(Char::toString)
            }
            (sp + t.text).flatMap(letters::typings).distinct()
        }
    }

    private fun hitsOf(keys: String): List<Int> {
        var lo = 0
        var hi = size - 1
        while (lo <= hi) {
            val mid = (lo + hi) ushr 1
            val c = compare(mid, keys)
            when {
                c < 0 -> lo = mid + 1
                c > 0 -> hi = mid - 1
                else -> return (hitStart[mid] until hitStart[mid + 1]).map { hits[it] }
            }
        }
        return emptyList()
    }

    private fun compare(index: Int, keys: String): Int {
        val start = keyStart[index]
        val length = keyStart[index + 1] - start
        for (i in 0 until minOf(length, keys.length)) {
            val d = keyChars[start + i].compareTo(keys[i])
            if (d != 0) return d
        }
        return length - keys.length
    }

    // [spelling]'s syllables as [tokens] type it, each with its end in the input; null if they do not
    private fun matching(tokens: List<Token>, spelling: String, full: Boolean): List<Pair<String, Int>>? {
        for (cut in cuts(spelling).ifEmpty { listOf(listOf(spelling)) }) {
            val typings = if (full || scheme == null) listOf(cut) else spTypings(scheme, cut)
            for (typing in typings) walk(tokens, 0, cut, typing, 0, full)?.let { return it }
        }
        return null
    }

    private fun walk(tokens: List<Token>, at: Int, cut: List<String>, typing: List<String>, syllable: Int, full: Boolean): List<Pair<String, Int>>? {
        if (syllable == cut.size) return if (at == tokens.size) emptyList() else null
        if (at == tokens.size) return null
        val typed = typing[syllable]
        val t = tokens[at]
        // a bar-taken syllable is a whole one; a taken initial its keys, the rest keyed after it
        var next = at
        var letter = 0
        if (t.kind == Token.TAKEN) {
            when {
                t.text == cut[syllable] -> letter = typed.length
                SpellingIndex.split(cut[syllable])?.first == t.text -> letter = if (full) t.text.length else 1
                else -> return null
            }
            next++
        }
        while (letter < typed.length) {
            val k = tokens.getOrNull(next) ?: return null
            val fits = when (k.kind) {
                Token.KEY -> typed[letter] in letters.letters(k.text[0])
                Token.FIXED -> typed[letter] == k.text[0]
                else -> false
            }
            if (!fits) return null
            letter++
            next++
        }
        val rest = walk(tokens, next, cut, typing, syllable + 1, full) ?: return null
        return listOf(cut[syllable] to tokens[next - 1].end) + rest
    }

    private class Token(val kind: Int, val text: String, val end: Int) {
        companion object {
            const val KEY = 0
            const val FIXED = 1
            const val TAKEN = 2
        }
    }

    // codes, fixed letters (upper case) and bar-taken syllables (lower case, then a separator); null for anything else
    private fun tokens(typed: String): List<Token>? {
        val out = ArrayList<Token>()
        var at = 0
        while (at < typed.length) {
            val c = typed[at]
            when {
                c == SyllableGraph.SEPARATOR || c == letters.separator && !letters.isCode(c) -> at++
                c in 'a'..'z' -> {
                    var end = at
                    while (end < typed.length && typed[end] in 'a'..'z') end++
                    val text = typed.substring(at, end)
                    if (typed.getOrNull(end) == SyllableGraph.SEPARATOR) end++
                    out += Token(Token.TAKEN, text, end)
                    at = end
                }
                c in 'A'..'Z' -> out += Token(Token.FIXED, c.lowercaseChar().toString(), ++at)
                letters.isCode(c) -> out += Token(Token.KEY, c.toString(), ++at)
                else -> return null
            }
        }
        return out
    }

    companion object {
        /** The most characters a lookup offers. */
        const val MAX = 16

        private const val SPELLING_SHIFT = 4
        private const val PLACE_MASK = 7

        // per spelling: 双拼's ways (a, e, o alone and 首道's two-way keys multiply them), ways through bar-taken syllables
        private const val TYPINGS = 16
        private const val WAYS = 64
        private const val LONGEST_SYLLABLE = 6
        private const val MOST_SYLLABLES = 4

        /** [chaizi]'s spellings keyed on [letters], in [scheme]'s keys too unless null; [weight] orders characters otherwise alike. */
        fun of(chaizi: Chaizi, letters: NineKeyLetters, scheme: ShuangpinScheme?, weight: (String) -> Float = { 0f }): KeyedParts {
            val spellings = chaizi.spellings.keys.sorted().toTypedArray()
            val chars = Array(spellings.size) { chaizi.spellings.getValue(spellings[it]) }
            val byKeys = HashMap<String, MutableList<Int>>()
            var truncated = 0
            for ((s, spelling) in spellings.withIndex()) {
                val (sp, cut) = if (scheme == null) emptySet<String>() to false else spKeys(scheme, letters, spelling)
                if (cut) truncated++
                val full = letters.typings(spelling).filterNot { it in sp }
                for ((kind, keys) in listOf(0 to sp, 1 to full)) {
                    for (k in keys) {
                        val list = byKeys.getOrPut(k) { ArrayList() }
                        for (place in chars[s].indices.take(PLACE_MASK + 1)) list += (s shl SPELLING_SHIFT) or (place shl 1) or kind
                    }
                }
            }
            val sorted = byKeys.keys.sorted()
            val keyStart = IntArray(sorted.size + 1)
            val hitStart = IntArray(sorted.size + 1)
            val keyChars = CharArray(sorted.sumOf { it.length })
            val hits = ArrayList<Int>()
            var at = 0
            for ((i, k) in sorted.withIndex()) {
                keyStart[i] = at
                k.toCharArray(keyChars, at)
                at += k.length
                hitStart[i] = hits.size
                val seen = HashSet<String>()
                val ordered = byKeys.getValue(k).sortedWith(
                    compareBy<Int>({ it and 1 }, { (it ushr 1) and PLACE_MASK }).thenByDescending { weight(chars[it ushr SPELLING_SHIFT][(it ushr 1) and PLACE_MASK]) },
                )
                for (hit in ordered) if (seen.add(chars[hit ushr SPELLING_SHIFT][(hit ushr 1) and PLACE_MASK])) hits += hit
            }
            keyStart[sorted.size] = at
            hitStart[sorted.size] = hits.size
            return KeyedParts(letters, scheme, spellings, chars, keyChars, keyStart, hitStart, hits.toIntArray(), sorted.maxOfOrNull { it.length } ?: 0, truncated)
        }

        // [spelling]'s 双拼 ways on [letters], at most [TYPINGS]; whether there were more
        private fun spKeys(scheme: ShuangpinScheme, letters: NineKeyLetters, spelling: String): Pair<Set<String>, Boolean> {
            val sp = LinkedHashSet<String>()
            var cut = false
            for (c in cuts(spelling)) {
                val ways = spTypings(scheme, c, TYPINGS + 1)
                cut = cut || ways.size > TYPINGS
                for (t in ways.take(TYPINGS)) {
                    val keys = letters.typings(t.joinToString(""))
                    if (sp.size < TYPINGS) sp += keys else if (keys.any { it !in sp }) cut = true
                }
            }
            return sp to cut
        }

        // each syllable in each of its codes (零声母's several, an spelt as is), at most [most]
        private fun spTypings(scheme: ShuangpinScheme, cut: List<String>, most: Int = TYPINGS): List<List<String>> {
            var out = listOf(emptyList<String>())
            for (syllable in cut) {
                val (init, fin) = SpellingIndex.split(syllable) ?: return emptyList()
                val codes = (scheme.codes(init, fin) + listOfNotNull(scheme.encode(Syllables.id(syllable)))).distinct()
                if (codes.isEmpty()) return emptyList()
                out = out.flatMap { t -> codes.map { t + it } }.take(most)
            }
            return out
        }

        /** Each way [spelling] cuts into two to four whole syllables (m, n, ng and Latin letters none), longer syllables first. */
        internal fun cuts(spelling: String): List<List<String>> {
            val out = ArrayList<List<String>>()
            fun cut(at: Int, so: List<String>) {
                if (at == spelling.length) {
                    if (so.size >= 2) out += so
                    return
                }
                if (so.size >= MOST_SYLLABLES) return
                for (to in minOf(spelling.length, at + LONGEST_SYLLABLE) downTo at + 1) {
                    val s = spelling.substring(at, to)
                    if (Syllables.id(s) >= 0 && SpellingIndex.split(s) != null) cut(to, so + s)
                }
            }
            cut(0, emptyList())
            return out
        }
    }
}
