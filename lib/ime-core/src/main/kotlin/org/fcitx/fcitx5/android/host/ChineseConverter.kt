/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import java.nio.ByteBuffer
import java.nio.CharBuffer
import java.nio.IntBuffer

/** Keys sorted by UTF-16 unit, each with its default value (`DictEntry::GetDefault`): all a conversion reads. */
class OpenCCDict internal constructor(
    private val keyOffsets: IntBuffer,
    private val keyChars: CharBuffer,
    private val valueOffsets: IntBuffer,
    private val valueChars: CharBuffer,
    val maxKeyLength: Int,
) {
    val size: Int get() = keyOffsets.limit() - 1

    /** `MarisaDict::MatchPrefix`'s longest key at [start], or -1, in one pass narrowing a unit at a time. */
    fun matchPrefix(text: String, start: Int, end: Int): Int {
        // a prefix's keys are a run, the bare prefix first, then by the next unit
        var low = 0
        var high = size
        var best = -1
        for (length in 1..minOf(maxKeyLength, end - start)) {
            val c = text[start + length - 1]
            low = bound(low, high, length - 1) { it >= c }
            high = bound(low, high, length - 1) { it > c }
            if (low >= high) break
            if (keyLength(low) == length) best = low
        }
        return best
    }

    // shorter keys (no unit at [at]) come first in the run
    private inline fun bound(low: Int, high: Int, at: Int, past: (Char) -> Boolean): Int {
        var lo = low
        var hi = high
        while (lo < hi) {
            val mid = (lo + hi) ushr 1
            if (keyLength(mid) > at && past(keyChars[keyOffsets[mid] + at])) hi = mid else lo = mid + 1
        }
        return lo
    }

    fun keyLength(index: Int): Int = keyOffsets[index + 1] - keyOffsets[index]

    fun value(index: Int): String {
        val from = valueOffsets[index]
        return text(valueChars, from, valueOffsets[index + 1] - from)
    }

    private fun text(chars: CharBuffer, from: Int, length: Int): String {
        val out = CharArray(length)
        for (j in 0 until length) out[j] = chars[from + j]
        return String(out)
    }
}

/**
 * OpenCC 1.2.0's `s2tw.json` (chttrans prefers s2tw), as `Converter::Convert`: `MaxMatchSegmentation` on STPhrases
 * (text ends at the first NUL), then each chain step converts **each segment on its own**, so no match crosses a
 * segment; STPhrases/STCharacters is a group: the **first** dictionary with a match, not the longest of the two.
 * A lone surrogate is one character, as its CESU-8 form is to OpenCC. Data frozen at 1.2.0.
 * A form [convert]'s `withheld` names is not written: the source is kept ([kept]).
 */
class ChineseConverter(
    private val phrases: OpenCCDict,
    private val characters: OpenCCDict,
    private val variants: OpenCCDict,
) {
    // made once: this runs on every candidate, preedit and aux shown
    private val group = listOf(phrases, characters)
    private val chain2 = listOf(variants)

    /** [withheld]: a character (as text) the user blocked, asked only of forms the conversion would write. */
    fun convert(text: String, withheld: (String) -> Boolean = { false }): String {
        val nul = text.indexOf('\u0000')
        val end = if (nul < 0) text.length else nul
        val out = StringBuilder(end)
        for (segment in segment(text, end)) {
            out.append(convert(convert(segment, group, withheld), chain2, withheld))
        }
        return out.toString()
    }

    /**
     * The forms [convert] asks `withheld` of in [texts] with none held, answered by one [withheldOf]: a page's at once.
     * A held form can change what the next step converts, so a later convert may ask one more.
     */
    fun forms(texts: List<String>, withheldOf: (List<String>) -> BooleanArray): Map<String, Boolean> = page(texts, withheldOf).forms

    /**
     * [forms], and each of [texts] whose forms are none held as [convert] makes it: the run that found the forms made
     * it already, so a page is converted once, not twice.
     */
    fun page(texts: List<String>, withheldOf: (List<String>) -> BooleanArray): Page {
        val forms = LinkedHashSet<String>()
        val made = ArrayList<Pair<String, String>>(texts.size)
        val asks = ArrayList<List<String>>(texts.size)
        for (t in texts) {
            val asked = ArrayList<String>(0)
            made += t to convert(t) { form ->
                asked += form
                false
            }
            forms += asked
            asks += asked
        }
        if (forms.isEmpty()) return Page(emptyMap(), made.toMap())
        val list = forms.toList()
        val answers = withheldOf(list)
        val answered = list.indices.associate { list[it] to answers[it] }
        val converted = HashMap<String, String>(made.size)
        made.forEachIndexed { i, (text, out) -> if (asks[i].none { answered[it] == true }) converted[text] = out }
        return Page(answered, converted)
    }

    /** [page]'s answers: each form's, and the texts converted already. */
    class Page(val forms: Map<String, Boolean>, val converted: Map<String, String>)

    private fun segment(text: String, end: Int): List<String> {
        val segments = ArrayList<String>()
        var start = 0
        var i = 0
        while (i < end) {
            val m = phrases.matchPrefix(text, i, end)
            if (m < 0) {
                i += charLength(text, i, end)
            } else {
                if (i > start) segments.add(text.substring(start, i))
                val length = phrases.keyLength(m)
                segments.add(text.substring(i, i + length))
                i += length
                start = i
            }
        }
        if (i > start) segments.add(text.substring(start, i))
        return segments
    }

    private fun convert(segment: String, dicts: List<OpenCCDict>, withheld: (String) -> Boolean): String {
        val out = StringBuilder(segment.length)
        var i = 0
        while (i < segment.length) {
            var matched = false
            for (dict in dicts) {
                val m = dict.matchPrefix(segment, i, segment.length)
                if (m >= 0) {
                    val length = dict.keyLength(m)
                    out.append(kept(segment.substring(i, i + length), dict.value(m), withheld))
                    i += length
                    matched = true
                    break
                }
            }
            if (!matched) {
                val n = charLength(segment, i, segment.length)
                out.append(segment, i, i + n)
                i += n
            }
        }
        return out.toString()
    }

    /**
     * [value] for [key], each withheld form back to its source character; a value of another length cannot be lined
     * up, so a withheld form in it keeps the whole key. The data has only the first of a one-to-many character's forms
     * (台: 臺 of 臺 檯 颱), and the others are other words (檯 is a desk), so the source stands in, not the next form.
     */
    private fun kept(key: String, value: String, withheld: (String) -> Boolean): String {
        if (key == value) return value
        val keys = key.codePoints().toArray()
        val values = value.codePoints().toArray()
        fun held(cp: Int) = withheld(String(Character.toChars(cp)))
        if (keys.size != values.size) return if (values.any { it !in keys && held(it) }) key else value
        val out = StringBuilder(value.length)
        for (j in values.indices) out.appendCodePoint(if (values[j] != keys[j] && held(values[j])) keys[j] else values[j])
        return out.toString()
    }

    private fun charLength(text: String, i: Int, end: Int) =
        if (Character.isHighSurrogate(text[i]) && i + 1 < end && Character.isLowSurrogate(text[i + 1])) 2 else 1

    companion object {
        /** In [OpenCCData]'s order. */
        val S2TW = listOf("STPhrases", "STCharacters", "TWVariants")

        fun s2tw(dicts: List<OpenCCDict>): ChineseConverter {
            require(dicts.size == S2TW.size)
            return ChineseConverter(dicts[0], dicts[1], dicts[2])
        }
    }
}

/**
 * `engine/opencc-s2tw.data` (ime-dict-tool's `opencc`), read from a mapped buffer. Big-endian: `OCS2TW01`, the
 * dictionary count, then each: key count n, longest key, key and value char lengths, n+1 key offsets, n+1 value
 * offsets, key chars, value chars (UTF-16).
 */
object OpenCCData {
    private val MAGIC = "OCS2TW01".toByteArray(Charsets.US_ASCII)

    /** `key\tvalue[ value...]`, `#` lines and lines with no tab skipped, as 1.2.0's `Lexicon`. */
    fun parse(text: String): List<Pair<String, String>> = text.lineSequence()
        .filter { it.isNotEmpty() && !it.startsWith("#") && '\t' in it }
        .map { line -> line.substringBefore('\t') to line.substringAfter('\t').trim().substringBefore(' ') }
        .toList()

    fun write(dicts: List<List<Pair<String, String>>>): ByteArray {
        val sorted = dicts.map { d ->
            d.sortedBy { it.first }.also { s ->
                require(s.zipWithNext().none { (a, b) -> a.first == b.first }) { "a key twice" }
            }
        }
        val size = MAGIC.size + 4 + sorted.sumOf { d ->
            16 + 8 * (d.size + 1) + 2 * d.sumOf { it.first.length + it.second.length }
        }
        val b = ByteBuffer.allocate(size)
        b.put(MAGIC).putInt(sorted.size)
        for (d in sorted) {
            b.putInt(d.size).putInt(d.maxOfOrNull { it.first.length } ?: 0)
            b.putInt(d.sumOf { it.first.length }).putInt(d.sumOf { it.second.length })
            var off = 0
            b.putInt(0)
            d.forEach { off += it.first.length; b.putInt(off) }
            off = 0
            b.putInt(0)
            d.forEach { off += it.second.length; b.putInt(off) }
            d.forEach { e -> e.first.forEach { b.putChar(it) } }
            d.forEach { e -> e.second.forEach { b.putChar(it) } }
        }
        check(!b.hasRemaining())
        return b.array()
    }

    fun read(buffer: ByteBuffer): List<OpenCCDict> {
        val b = buffer.duplicate().order(java.nio.ByteOrder.BIG_ENDIAN)
        val magic = ByteArray(MAGIC.size).also { b.get(it) }
        require(magic.contentEquals(MAGIC)) { "not an OpenCC data file" }
        return List(b.int) {
            val n = b.int
            val maxKey = b.int
            val keyChars = b.int
            val valueChars = b.int
            val keyOffsets = slice(b, 4 * (n + 1)).asIntBuffer()
            val valueOffsets = slice(b, 4 * (n + 1)).asIntBuffer()
            val keys = slice(b, 2 * keyChars).asCharBuffer()
            val values = slice(b, 2 * valueChars).asCharBuffer()
            OpenCCDict(keyOffsets, keys, valueOffsets, values, maxKey)
        }
    }

    private fun slice(b: ByteBuffer, bytes: Int): ByteBuffer {
        val s = b.slice().order(java.nio.ByteOrder.BIG_ENDIAN)
        // through Buffer: ByteBuffer's own limit/position overloads are Java 9's, not Android 29's
        (s as java.nio.Buffer).limit(bytes)
        (b as java.nio.Buffer).position(b.position() + bytes)
        return s
    }
}
