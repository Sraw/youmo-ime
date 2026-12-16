/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import java.nio.ByteBuffer

/** OpenCC 1.2.0's `s2tw.json` (chttrans prefers s2tw). */
object ChineseConverter {
    /** Its dictionaries, in [OpenCCData]'s order. */
    val S2TW = listOf("STPhrases", "STCharacters", "TWVariants")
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
}
