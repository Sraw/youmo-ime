/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.data.escapeValue
import org.fcitx.fcitx5.android.engine.data.splitValues
import org.fcitx.fcitx5.android.engine.learn.Han
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.platform.UserFiles
import org.fcitx.fcitx5.android.engine.platform.write
import org.fcitx.fcitx5.android.engine.store.Unsaved
import org.fcitx.fcitx5.android.engine.store.replaceFile
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry
import org.fcitx.fcitx5.android.engine.user.imports.WordText
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset
import java.nio.charset.CharsetDecoder
import java.nio.charset.CodingErrorAction

/**
 * The words added by hand and the words blocked, a file per list in [dir] (`你好 ni'hao` a line), written whole on each
 * change; in memory without [dir]. Beside them the added words voice always puts in ([voiceAlways]), a text a line.
 */
class WordLists(private val dir: UserFiles?, private val onError: (IOException) -> Unit = {}) {
    // a list whose file did not read is not written over
    private val unread = HashSet<String>()
    // lines this build does not read are written back as they were, not lost to the next change
    private val unknown = HashMap<String, List<String>>()
    private val added = read(ADDED)
    // an emoji blocked in its word's reading has that word's syllables, not one per code point
    private val blocked = read(BLOCKED) { line -> splitValues(line).takeIf { it.size == 2 || it.size == 3 && it[2].toFloatOrNull() != null }?.let { blockedEntry(it[0], it[1]) } }

    // a file of its own: an older build reads the added list as it was, and drops none of it. One deleted by an older
    // build goes here, or adding it again would bring its mark back
    private val always: LinkedHashSet<String> = readTexts(ALWAYS).also { marked ->
        if (ADDED !in unread && marked.retainAll(addedTexts())) writeTexts(ALWAYS, marked)
    }

    val addedWords: List<Entry> get() = added.toList()

    /** Bumped at each change of [addedWords]: a table codes them again only then. */
    var addedChanges = 0
        private set

    /** Of the added words' texts. */
    val voiceAlways: Set<String> get() = addedTexts().let { texts -> always.filterTo(LinkedHashSet()) { it in texts } }

    /** Whether it changed: only an added word's is set. */
    fun setVoiceAlways(text: String, on: Boolean): Boolean {
        val changed = if (on) added.any { it.text == text } && always.add(text) else always.remove(text)
        if (changed) writeTexts(ALWAYS, always)
        return changed
    }

    /** Marks the added ones of [texts], beside those marked ([merge]) or as the only ones. */
    fun putVoiceAlways(texts: Collection<String>, merge: Boolean) {
        val next = LinkedHashSet<String>()
        if (merge) next += always
        addedTexts().let { all -> texts.filterTo(next) { it in all } }
        if (next == always) return
        always.clear()
        always += next
        writeTexts(ALWAYS, always)
    }

    private fun addedTexts() = added.mapTo(HashSet()) { it.text }
    val blockedWords: List<Entry> get() = blocked.toList()

    fun add(entry: Entry): Boolean = addAll(listOf(entry)).isNotEmpty()

    fun remove(entry: Entry): Boolean = removeAll(listOf(entry)).isNotEmpty()

    fun block(entry: Entry): Boolean = blockAll(listOf(entry)).isNotEmpty()

    fun unblock(entry: Entry): Boolean = unblockAll(listOf(entry)).isNotEmpty()

    // a list written once however many change: a thousand words imported are one write

    fun addAll(entries: Collection<Entry>): List<Entry> = change(ADDED, added, entries) { added.add(it) }

    fun removeAll(entries: Collection<Entry>): List<Entry> = change(ADDED, added, entries) { added.remove(it) }.also { removed ->
        // a word deleted is no longer always put in, nor is it again once added anew
        if (always.removeAll(removed.map { it.text }.filterTo(HashSet()) { t -> added.none { it.text == t } })) writeTexts(ALWAYS, always)
    }

    /** Puts [entries] back at their indexes (a delete taken back); those that were not there. */
    fun putBack(entries: List<IndexedValue<Entry>>): List<Entry> {
        val back = entries.filter { it.value !in added }.sortedBy { it.index }
        if (back.isEmpty()) return emptyList()
        val all = added.toMutableList()
        for ((i, e) in back) all.add(i.coerceAtMost(all.size), e)
        added.clear()
        added.addAll(all)
        addedChanges++
        write(ADDED, added)
        return back.map { it.value }
    }

    fun blockAll(entries: Collection<Entry>): List<Entry> = change(BLOCKED, blocked, entries) { blocked.add(it) }

    fun unblockAll(entries: Collection<Entry>): List<Entry> = change(BLOCKED, blocked, entries) { blocked.remove(it) }

    /** 「全部清空」: both lists emptied, unknown lines too, or a later build's block would come back; a list whose file did not read is deleted unread, or its words return at the next start. */
    fun clear() {
        addedChanges++
        for ((name, list) in listOf(ADDED to added, BLOCKED to blocked)) {
            if (name in unread) {
                list.clear()
                val file = dir?.file(name)
                if (file != null && file.taken() && !file.delete()) onError(Unsaved("$file did not read: not cleared")) else unread -= name
            } else if (list.isNotEmpty() || name in unknown) {
                list.clear()
                unknown.remove(name)
                write(name, list)
            }
        }
        if (always.isNotEmpty()) {
            always.clear()
            writeTexts(ALWAYS, always)
        }
    }

    private inline fun change(name: String, list: Set<Entry>, entries: Collection<Entry>, op: (Entry) -> Boolean) =
        entries.filter(op).also {
            if (it.isNotEmpty()) {
                if (list === added) addedChanges++
                write(name, list)
            }
        }

    fun applyTo(model: UserModel) {
        added.forEach { model.listByHand(it) }
        blocked.forEach { model.block(it) }
    }

    private fun read(name: String, entry: (String) -> Entry? = WordText::dictionaryEntry): LinkedHashSet<Entry> {
        val file = dir?.file(name) ?: return LinkedHashSet()
        return try {
            if (!file.taken()) LinkedHashSet() else file.input().bufferedReader().useLines { lines ->
                val kept = ArrayList<String>()
                val entries = lines.mapNotNullTo(LinkedHashSet()) { line -> entry(line).also { if (it == null && line.isNotBlank()) kept += line } }
                if (kept.isNotEmpty()) unknown[name] = kept
                entries
            }
        } catch (e: IOException) {
            onError(e)
            unread += name
            LinkedHashSet()
        }
    }

    private fun write(name: String, entries: Collection<Entry>) {
        val dir = dir ?: return
        val file = dir.file(name)
        if (name in unread) {
            onError(Unsaved("$file did not read: not written over"))
            return
        }
        try {
            dir.mkdirs()
            // a whole list or the one before it, never half, nor an empty one after a power cut
            replaceFile(file, dir.file("$name.new")) { temp ->
                val lines = entries.map { "${escapeValue(it.text)} ${it.apostrophed()}" } + unknown[name].orEmpty()
                temp.write(lines.joinToString("") { "$it\n" }.toByteArray())
            }
        } catch (e: IOException) {
            // kept in memory: what the user sees stays as they asked, till the next start
            onError(Unsaved("$file not written", e))
        }
    }

    private fun readTexts(name: String): LinkedHashSet<String> {
        val file = dir?.file(name) ?: return LinkedHashSet()
        return try {
            if (!file.taken()) LinkedHashSet() else file.input().bufferedReader().useLines { lines -> lines.map { it.trim() }.filterTo(LinkedHashSet()) { it.isNotEmpty() } }
        } catch (e: IOException) {
            onError(e)
            unread += name
            LinkedHashSet()
        }
    }

    private fun writeTexts(name: String, texts: Collection<String>) {
        val dir = dir ?: return
        if (name in unread) return onError(Unsaved("${dir.file(name)} did not read: not written over"))
        try {
            dir.mkdirs()
            replaceFile(dir.file(name), dir.file("$name.new")) { temp -> temp.write(texts.joinToString("") { "$it\n" }.toByteArray()) }
        } catch (e: IOException) {
            onError(Unsaved("${dir.file(name)} not written", e))
        }
    }

    /** An imported word list line: a word and its pinyin either way round, a count after them ignored, or a word alone ([pinyin] null); `!` blocks it. */
    data class Line(val text: String, val pinyin: String?, val blocked: Boolean) {
        companion object {
            val UNREAD = Line("", null, false)
        }
    }

    companion object {
        const val ADDED = "words.added"
        const val BLOCKED = "words.blocked"
        const val ALWAYS = "words.voice-always"

        /** Whether [text] is a word as block lists take one: Han, or an ASCII letter or digit, and no keycap emoji (1️⃣); else a blocked text is an emoji in its word's reading. */
        fun isWordly(text: String): Boolean = KEYCAP !in text && text.codePoints().anyMatch(::wordly)

        // not toFloat's: 3D and NaN are words
        private val NUMBER = Regex("-?\\d+(\\.\\d+)?")
        private val SPACES = Regex("\\s+")
        private val APART = Regex("[\\s']+")

        /** A word list as others write theirs: UTF-8, UTF-16 by BOM (Sogou), else GB18030 (older Windows). */
        fun decode(bytes: ByteArray): String {
            val marked = bomCharset(bytes, bytes.size)
            return when {
                marked != null -> String(bytes, 2, bytes.size - 2, marked)
                else -> try {
                    strictUtf8().decode(ByteBuffer.wrap(bytes)).toString()
                } catch (_: CharacterCodingException) {
                    String(bytes, GB18030)
                }
            }
        }

        /** [decode], or null for a file with a NUL: a picture or a pack picked by mistake decodes as GB18030 all the same. */
        fun decodeText(bytes: ByteArray): String? = decode(bytes).takeIf { '\u0000' !in it }

        internal fun bomCharset(head: ByteArray, size: Int): Charset? {
            fun bom(a: Int, b: Int) = size >= 2 && head[0] == a.toByte() && head[1] == b.toByte()
            return when {
                bom(0xFF, 0xFE) -> Charsets.UTF_16LE
                bom(0xFE, 0xFF) -> Charsets.UTF_16BE
                else -> null
            }
        }

        internal fun strictUtf8(): CharsetDecoder = Charsets.UTF_8.newDecoder()
            .onMalformedInput(CodingErrorAction.REPORT)
            .onUnmappableCharacter(CodingErrorAction.REPORT)

        internal val GB18030: Charset = Charset.forName("GB18030")

        fun line(line: String): Line? {
            var rest = line.trim().removePrefix("\uFEFF")
            if (rest.isEmpty() || rest.startsWith("#")) return null
            val blocked = rest.startsWith("!")
            if (blocked) rest = rest.substring(1)
            var text: String? = null
            val pinyin = ArrayList<String>()
            for (token in rest.split(SPACES)) when {
                token.isEmpty() || NUMBER.matches(token) -> {}
                token.all { it in 'a'..'z' || it in 'A'..'Z' || it == '\'' || it == 'ü' } -> pinyin += token
                text == null -> text = token
                else -> return Line.UNREAD
            }
            text ?: return Line.UNREAD
            return Line(text, pinyin.joinToString(" ").ifEmpty { null }, blocked)
        }

        /** [text] read as [pinyin] as a user types it: syllables apart by spaces or `'`, or run together where it splits one way; ü as v or ü. */
        fun entry(text: String, pinyin: String): Entry? {
            val word = text.trim()
            val chars = word.codePointCount(0, word.length)
            // as spelled first: a letter is a syllable of its own (A股 A'gu)
            val given = pieces(pinyin)
            // only where the word has that letter: 啊 A is the syllable a
            val letters = given.size == chars && word.isNotEmpty() && given.withIndex().all { (i, part) ->
                part.none { it.isUpperCase() } || part == String(Character.toChars(word.codePointAt(word.offsetByCodePoints(0, i))))
            }
            if (letters) WordText.entry(word, given.joinToString("'"))?.let { return it }
            val parts = pieces(pinyin.lowercase())
            if (word.isEmpty() || parts.isEmpty()) return null
            val syllables = if (parts.size == chars) parts else split(parts.joinToString(""), chars) ?: return null
            return WordText.entry(word, syllables.joinToString("'"))
        }

        /** A blocked [text] read as [pinyin]: as [entry], but a text with no Han (an emoji: 👍🏻 hao) takes the syllables given whatever its code points. */
        fun blockedEntry(text: String, pinyin: String): Entry? {
            val word = text.trim()
            val chars = word.codePointCount(0, word.length)
            // only a text with no Han, ASCII letter or digit; a Latin candidate blocked in pinyin is its letters (hello H'E'L'L'O)
            if (word.isNotEmpty() && word.codePoints().noneMatch(Han::isHan)) WordText.entry(word, pieces(pinyin).joinToString("'"))?.let { return it }
            if (word.isEmpty() || isWordly(word)) return entry(text, pinyin)
            val ids = pieces(pinyin.lowercase()).map { Syllables.id(WordText.spelling(it)) }
            return if (ids.isNotEmpty() && ids.none { it < 0 } && ids.size != chars) Entry(word, ids.toIntArray()) else entry(text, pinyin)
        }

        private fun pieces(pinyin: String) = pinyin.trim().replace('ü', 'v').split(APART).filter { it.isNotEmpty() }

        private fun split(spelling: String, count: Int): List<String>? {
            // the tables below are (n+1)×(count+1): a line of an imported file can be any length
            if (count > MAX_SPLIT || spelling.length > count * MAX_SPELLING) return null
            // ways[i][k]: splits of spelling[i:] into k syllables, capped at 2
            val n = spelling.length
            val ways = Array(n + 1) { IntArray(count + 1) }
            val next = Array(n + 1) { IntArray(count + 1) { -1 } }
            ways[n][0] = 1
            for (i in n - 1 downTo 0) for (k in 1..count) for (j in i + 1..minOf(n, i + MAX_SPELLING)) {
                if (ways[j][k - 1] == 0 || Syllables.id(WordText.spelling(spelling.substring(i, j))) < 0) continue
                ways[i][k] = minOf(2, ways[i][k] + ways[j][k - 1])
                next[i][k] = j
            }
            if (ways[0][count] != 1) return null
            val result = ArrayList<String>(count)
            var i = 0
            for (k in count downTo 1) {
                val j = next[i][k]
                result += spelling.substring(i, j)
                i = j
            }
            return result
        }

        private const val MAX_SPELLING = 6

        private const val MAX_SPLIT = 32
    }
}

private const val ASCII_END = 0x80

private const val KEYCAP = '\u20E3'

private fun wordly(c: Int) = Han.isHan(c) || c < ASCII_END && Character.isLetterOrDigit(c)
