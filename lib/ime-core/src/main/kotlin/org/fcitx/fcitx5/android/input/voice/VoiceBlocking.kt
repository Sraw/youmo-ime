/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.input.voice.funasr.Fix

/**
 * Blocked words as typing blocks them: a word, not a run of characters (开饭 blocked in the recognizer's search took
 * 开饭店 and 打开饭盒). Hypotheses are split by the pinyin model's likeliest words; the first with no blocked word
 * standing as words is written. If each has one, the search runs again with them blocked (VoiceChoice). Fun-ASR gives one
 * result: a blocked word standing in it is written another way that sounds the same ([fix]), else recognized again with
 * it banned, else taken out ([deleted]).
 */
object VoiceBlocking {

    /** Typed without the recognizer's spaces; those with a blocked word in them at all, the only ones to split. */
    fun suspects(nbest: List<String>, blocked: List<String>): List<String> =
        nbest.map { typed(it) }.filter { text -> blocked.any { it in text } }.distinct()

    /**
     * The first in which none of [blocked] stands as words; null if none. A suspect with no boundaries counts as having
     * one. Below the first, only one without them at all (今天气很好 for 今天天气很好 with 天气 is a worse hearing);
     * the [last] search takes one standing-free below its first.
     */
    fun pick(nbest: List<String>, blocked: List<String>, boundaries: Map<String, IntArray>, last: Boolean = false): Int? =
        nbest.indices.firstOrNull { i ->
            val text = typed(nbest[i])
            blocked.none { word -> word in text && ((i > 0 && !last) || stands(text, word, boundaries[text])) }
        }

    // VoiceText takes out the spaces X-ASR puts by Chinese, and a blocked word is all Chinese
    private fun typed(text: String) = text.filterNot { it.isWhitespace() }

    // some occurrence of word starts and ends between words
    private fun stands(text: String, word: String, boundaries: IntArray?): Boolean = standsAt(text, word, boundaries).isNotEmpty()

    // every occurrence when there are no boundaries: a recognizer without them can't tell 开饭 from 打开饭盒
    private fun standsAt(text: String, word: String, boundaries: IntArray?): List<Int> {
        val found = ArrayList<Int>()
        var at = text.indexOf(word)
        while (at >= 0) {
            if (boundaries == null || (boundaries.binarySearch(at) >= 0 && boundaries.binarySearch(at + word.length) >= 0)) found += at
            at = text.indexOf(word, at + 1)
        }
        return found
    }

    /** Of [blocked], those standing as words in [text] somewhere. */
    fun standing(text: String, blocked: List<String>, boundaries: IntArray?): List<String> {
        val typed = typed(text)
        return blocked.filter { it.isNotEmpty() && it in typed && stands(typed, it, boundaries) }
    }

    /**
     * Fun-ASR's one result, typed: each blocked word standing in it written as the likeliest by [language] of the
     * ways [alike] gives that sound the same, if none of them leaves a blocked word standing; else, to be recognized
     * again with those standing banned.
     */
    suspend fun fix(text: String, blocked: List<String>, language: VoiceChoice.Language, alike: suspend (String) -> List<String>): Fix {
        val words = blocked.filter { it.isNotEmpty() }
        var typed = typed(text)
        // each live update comes here: the language's answer, a round trip to fcitx, only where a blocked word occurs
        if (words.none { it in typed }) return Fix.Clean(text)
        val boundaries = language.boundaries(listOf(typed))[typed]
        val standing = standing(typed, words, boundaries)
        if (standing.isEmpty()) return Fix.Clean(text)
        for (word in standing) {
            // as long as the word, so the words around keep their places
            val ways = alike(word).filter { way -> way != word && way.length == word.length && words.none { it in way } }
            if (ways.isEmpty()) return Fix.Redecode(standing, text)
            val at = standsAt(typed, word, boundaries)
            val texts = ways.map { way -> at.fold(typed) { t, from -> t.replaceRange(from, from + word.length, way) } }
            val scores = language.logProbs(texts.map(VoiceRerank::bare))
            typed = texts[scores?.let { s -> texts.indices.maxBy { s[it] } } ?: 0]
        }
        // a new writing may make a blocked word with what is next to it (开 放饭 for 开饭 and 放饭)
        if (standing(typed, words, language.boundaries(listOf(typed))[typed]).isNotEmpty()) return Fix.Redecode(standing, text)
        // written back over the text's own characters, so its spaces stay (「I love you」)
        val out = text.toCharArray()
        var k = 0
        for (i in out.indices) if (!out[i].isWhitespace()) out[i] = typed[k++]
        return Fix.Clean(String(out))
    }

    /** The last resort: [text] with each of [phrases] taken out, wherever it is, and a mark the gap would double or lead with. */
    fun deleted(text: String, phrases: List<String>): String {
        val words = phrases.filter { it.isNotEmpty() }.sortedByDescending { it.length }
        val out = StringBuilder()
        var gap = false
        var i = 0
        while (i < text.length) {
            val end = words.firstNotNullOfOrNull { matchedTo(text, i, it) }
            val c = text[i]
            i = end ?: (i + 1)
            when {
                end != null -> gap = true
                // 「oh damn it」 is 「oh it」, one space
                gap && c.isWhitespace() && out.lastOrNull()?.isWhitespace() != false -> Unit
                // the mark after the gap ends what the one before it ended
                gap && c in MARKS && out.lastOrNull()?.let { it in MARKS } != false -> if (out.isNotEmpty()) out.setCharAt(out.length - 1, c)
                else -> {
                    out.append(c)
                    gap = false
                }
            }
        }
        return out.toString()
    }

    // found as fix finds it, the recognizer's spaces inside passed over (坏 词 for 坏词): else it would never go
    private fun matchedTo(text: String, from: Int, word: String): Int? {
        var i = from
        for ((k, c) in word.withIndex()) {
            if (k > 0) while (i < text.length && text[i].isWhitespace() && !c.isWhitespace()) i++
            if (i >= text.length || text[i] != c) return null
            i++
        }
        return i
    }

    private const val MARKS = VoiceMarks.JOINING

    /**
     * Fun-ASR's one result with each 生僻字屏蔽 character it has written as the likeliest by [language] of the common
     * characters [alike] gives that sound the same; one with none stays (as a stretch whose every hypothesis has one).
     */
    suspend fun unheld(text: String, held: Set<String>, language: VoiceChoice.Language, alike: suspend (String) -> List<String>): String {
        if (held.isEmpty()) return text
        var out = text
        var i = 0
        while (i < out.length) {
            val c = String(Character.toChars(out.codePointAt(i)))
            if (c in held) {
                val ways = alike(c).filter { it !in held && it != c }
                if (ways.isNotEmpty()) {
                    val texts = ways.map { out.substring(0, i) + it + out.substring(i + c.length) }
                    val scores = language.logProbs(texts.map(VoiceRerank::bare))
                    val best = scores?.let { s -> ways.indices.maxBy { s[it] } } ?: 0
                    out = texts[best]
                    i += ways[best].length
                    continue
                }
            }
            i += c.length
        }
        return out
    }
}
