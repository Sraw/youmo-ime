/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.engine.rs.ffi.RsCommonWord
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCommonWords
import org.fcitx.fcitx5.android.engine.rs.ffi.commonWordClean
import org.fcitx.fcitx5.android.engine.rs.ffi.commonWordKeys
import org.fcitx.fcitx5.android.engine.rs.ffi.commonWordProblem
import org.fcitx.fcitx5.android.engine.rs.ffi.commonWordsFormat
import org.fcitx.fcitx5.android.engine.rs.ffi.commonWordsImporting
import org.fcitx.fcitx5.android.engine.rs.ffi.commonWordsMerged
import org.fcitx.fcitx5.android.engine.rs.ffi.commonWordsRead
import org.fcitx.fcitx5.android.engine.rs.ffi.commonWordsUnread
import org.fcitx.fcitx5.android.engine.rs.ffi.syllablesPinyin
import org.fcitx.fcitx5.android.engine.rs.ffi.wordSyllables
import org.fcitx.fcitx5.android.engine.rs.wellFormed
import org.fcitx.fcitx5.android.engine.user.dictionaryCall

/** 常用词's file, read and written by the engine's rules, an IOException where they fail: each word with what it may be typed for. */
class CommonWords private constructor(private val of: RsCommonWords) {

    val words: List<Word> by lazy { of.words.map(::wordOf) }

    /** A later version's file: read as none, not to be written over. */
    val newer: Boolean get() = of.newer

    val isEmpty: Boolean get() = of.words.isEmpty()

    /** [syllables] one a character; [replacements] as offered. */
    class Word(val text: String, val syllables: IntArray, val replacements: List<String>) {
        /** `ni'hao` */
        val pinyin: String by lazy { syllablesPinyin(syllables.toList()) }

        override fun equals(other: Any?) =
            other is Word && text == other.text && syllables.contentEquals(other.syllables) && replacements == other.replacements

        override fun hashCode() = (text.hashCode() * 31 + syllables.contentHashCode()) * 31 + replacements.hashCode()

        override fun toString() = "$text[$pinyin] ${replacements.joinToString(" ")}"

        internal fun given() = RsCommonWord(text.wellFormed(), syllables.toList(), replacements.map { it.wellFormed() })
    }

    enum class Kind { WHOLE, FIRST_THREE, INITIALS }

    enum class Problem { NO_REPLACEMENT, NO_PINYIN, BAD_PINYIN, TOO_LONG, TOO_MANY, BLANK_IN_REPLACEMENT, NEWER }

    /** A [line] of a file (from 1) not read. */
    class Skipped(val line: Int, val text: String, val problem: Problem)

    class Read(val words: CommonWords, val skipped: List<Skipped>)

    /** [full]: the words past the most kept. */
    class Imported(val words: CommonWords, val added: Int, val updated: Int, val full: List<Word>)

    fun format(): String = dictionaryCall { commonWordsFormat(of) }

    /** These and [file]'s: a word both have becomes [file]'s; new ones are added, up to the most kept. */
    fun importing(file: CommonWords): Imported = dictionaryCall { commonWordsImporting(of, file.of) }.let { i ->
        Imported(CommonWords(i.words), i.added.toInt(), i.updated.toInt(), i.full.map(::wordOf))
    }

    companion object {
        /** Characters of a word at most. */
        const val MAX_WORD_CHARS = 16

        val EMPTY = of(emptyList())

        private fun wordOf(w: RsCommonWord) = Word(w.text, w.syllables.toIntArray(), w.replacements)

        fun of(words: List<Word>) = CommonWords(RsCommonWords(words.map { it.given() }, emptyList(), newer = false))

        /** [mine]'s changes since [base] laid over [theirs]. */
        fun merged(base: CommonWords, mine: CommonWords, theirs: CommonWords) =
            CommonWords(dictionaryCall { commonWordsMerged(base.of, mine.of, theirs.of) })

        /** What types [word] in full pinyin. */
        fun keys(word: Word): List<Pair<Kind, String>> = commonWordKeys(word.given()).map { Kind.entries[it.kind] to it.key }

        /** Null for one to keep. */
        fun problem(text: String, syllables: IntArray?, replacements: List<String>): Problem? =
            commonWordProblem(text.wellFormed(), syllables?.toList(), replacements.map { it.wellFormed() })?.let { Problem.entries[it] }

        fun clean(replacements: List<String>): List<String> = commonWordClean(replacements.map { it.wellFormed() })

        /** Null where [pinyin] is not [text]'s, a syllable a character. */
        fun syllables(text: String, pinyin: String): IntArray? = wordSyllables(text.wellFormed(), pinyin.wellFormed())?.toIntArray()

        /** [guess] is asked for the readings of the words the file gives none, all at once. */
        fun parse(text: String, guess: (List<String>) -> Map<String, String?> = { emptyMap() }): Read {
            val guessed = HashMap<String, String>()
            dictionaryCall { commonWordsUnread(text) }.takeIf { it.isNotEmpty() }?.let(guess)?.forEach { (word, pinyin) -> if (pinyin != null) guessed[word] = pinyin }
            val read = dictionaryCall { commonWordsRead(text, guessed) }
            return Read(CommonWords(read.words), read.skipped.map { Skipped(it.line.toInt(), it.text, Problem.entries[it.problem]) })
        }
    }
}
