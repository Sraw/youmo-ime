/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.SourceException
import org.fcitx.fcitx5.android.engine.data.escapeValue
import org.fcitx.fcitx5.android.engine.data.splitValues
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.user.HistoryLines
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.fcitx.fcitx5.android.engine.user.WordPack
import org.fcitx.fcitx5.android.engine.user.imports.WordText
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's golden files for words as text (lib/engine-rs/parity/user/text-in.txt and text.tsv): libime
 * dictionary lines split and read, word packs, the likeliest readings of bare texts and a typed history's rows, over
 * the words of `parity/fixture.data` and made-up lines ([TextDump]). `-Pparity.record=true` writes them anew.
 */
class UserTextParityTest {

    @Test
    fun kotlinReadsWordTextAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "user")
        val data = PinyinData.load(ByteBuffer.wrap(File(parity, UserParityTest.DATA).readBytes()))
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            File(dir, INPUT).writeText(TextDump.inputs(data, Random(UserParityTest.SEED)).joinToString("\n", postfix = "\n"))
            File(dir, OUTPUT).writeText(TextDump.run(data, File(dir, INPUT).readLines()))
        }
        val (e, a) = File(dir, OUTPUT).readText().lines() to TextDump.run(data, File(dir, INPUT).readLines()).lines()
        val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
        assertEquals("$OUTPUT line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
    }

    companion object {
        const val INPUT = "text-in.txt"
        const val OUTPUT = "text.tsv"
    }
}

/**
 * Input lines, a kind and a tab first: `L` a libime dictionary line (its values, their escaping, the word read and the
 * line rewritten), `P` a word pack with `¶` for its line breaks, `R` texts, space-separated, whose readings are looked
 * up (`R1`: a stray first syllable allowed), `H` a typed history with `¶` for its line breaks.
 */
internal object TextDump {

    private const val BREAK = '¶'

    fun run(data: PinyinData, lines: List<String>): String = buildString {
        for (line in lines) {
            val kind = line.substringBefore('\t')
            val rest = line.substringAfter('\t')
            when (kind) {
                "L" -> libime(rest, this)
                "P" -> pack(rest, this)
                "R", "R1" -> readings(data, rest, kind == "R1", this)
                "H" -> history(data, rest, this)
            }
        }
    }

    private fun libime(line: String, out: StringBuilder) {
        out.append("V\t").append(splitValues(line).joinToString("\t") { escapeValue(it) }).append('\n')
        out.append("E\t").append(escapeValue(line)).append('\n')
        out.append("D\t").append(WordText.dictionaryEntry(line)?.let { "${it.text}\t${spelled(it.syllables)}" } ?: "-").append('\n')
        out.append("T\t").append(WordText.dictionaryText(sequenceOf(line)).firstOrNull() ?: "-").append('\n')
    }

    private fun pack(text: String, out: StringBuilder) {
        val pack = try {
            WordPack.parse(text.split(BREAK).asSequence(), "p.words")
        } catch (e: SourceException) {
            out.append("P\t!").append(e.message).append('\n')
            return
        }
        out.append("P\t").append(pack.layer).append('\t').append(pack.words.size).append('\n')
        for (w in pack.words) {
            out.append("p\t").append(w.entry.text).append('\t').append(spelled(w.entry.syllables)).append('\t')
                .append("%08x".format(w.score.toRawBits())).append('\n')
        }
    }

    private fun readings(data: PinyinData, texts: String, strayFirst: Boolean, out: StringBuilder) {
        val wanted = texts.split(' ').filter { it.isNotEmpty() }.toSet()
        val found = WordText.readings(data.dictionary, data.vocabulary, wanted, strayFirst)
        out.append("R\t").append(found.size).append('\n')
        for (text in found.keys.sorted()) out.append("r\t").append(text).append('\t').append(spelled(found.getValue(text))).append('\n')
    }

    private fun history(data: PinyinData, text: String, out: StringBuilder) {
        val user = UserModel(data.dictionary, data.vocabulary, data.wordIndex, null)
        val rows = HistoryLines.rows(user, data, text.split(BREAK))
        out.append("H\t").append(rows.size).append('\n')
        for (r in rows) {
            out.append("h\t").append(r.flags).append('\t').append(r.code.kind).append('\t').append(r.code.keys).append('\t')
                .append(r.words.list.joinToString(" ") { "${it.text}/${it.reading}" }).append('\t').append(r.how).append('\t').append(r.origin).append('\n')
        }
    }

    private fun spelled(syllables: IntArray) = syllables.joinToString("'") { Syllables.spelling(it) }

    fun inputs(data: PinyinData, random: Random): List<String> {
        val words = UserDump.dictionaryWords(data).filter { it.second.isNotEmpty() }
        val made = TextLines(random, words)
        return List(1200) { "L\t" + made.libime() } + List(60) { "P\t" + made.pack() } + List(80) { made.readings(it % 3 == 0) } + List(40) { made.history() }
    }

    private class TextLines(val random: Random, val words: List<Pair<String, IntArray>>) {
        private val odd = listOf("\"", "\\", " ", "\t", "\u000b", "\u000c", "　", "\u001c", " ", "\\n", "\\\"", "a", "lü", "'", "𠀀")
        private val costs = listOf(
            "0", "-1.5", "1e", "NaN", "Infinity", "-Infinity", "1f", "+2.5", ".5", "5.", "-0", "1e-7", "x", "-12.75D", "3e38", "1e39", "-1E-45", "",
            "0x1p-3", "-0x1.8P1f", "0X.8p0", "0x1p", "0x1.fffffeP+127", "-0x1p-150", "0x0.0000030p-126", "1.17549435E-38",
        )

        fun word() = words.random(random)

        fun reading(s: IntArray) = s.joinToString("'") { syllable(it) }

        // libime's spellings of ü, and a slip now and then
        private fun syllable(id: Int): String = when (random.nextInt(30)) {
            0 -> Syllables.spelling(id).replace('v', 'ü')
            1 -> if (Syllables.spelling(id) == "lve") "lue" else Syllables.spelling(id)
            2 -> Syllables.spelling(id) + "x"
            else -> Syllables.spelling(id)
        }

        fun text(t: String) = when (random.nextInt(8)) {
            0 -> "\"$t\""
            1 -> "\"${t}${odd.random(random)}\""
            2 -> t + odd.random(random)
            3 -> "\"" + t
            else -> t
        }

        fun libime(): String = when (random.nextInt(10)) {
            0 -> List(random.nextInt(1, 6)) { odd.random(random) }.joinToString("")
            1 -> word().let { (t, s) -> "${text(t)} ${reading(s)}" }
            2 -> word().let { (t, s) -> "${text(t)}\t${reading(s)}\t${costs.random(random)}\t${costs.random(random)}" }
            3 -> word().let { (t, _) -> "$t ${reading(word().second)} 0" }
            else -> word().let { (t, s) -> "${text(t)}${if (random.nextBoolean()) " " else " \t "}${reading(s)} ${costs.random(random)}" }
        }

        fun pack(): String {
            val heads = listOf(WordPack.HEADER, "﻿" + WordPack.HEADER, "# youmo words 2", "# libime", "", WordPack.HEADER + "  ")
            val head = if (random.nextInt(3) > 0) WordPack.HEADER else heads.random(random)
            val lines = ArrayList<String>().apply { add(head) }
            repeat(random.nextInt(8)) {
                lines += when (random.nextInt(12)) {
                    0 -> "# layer: " + listOf("2026q1", "a,b", "a b", "", "x".repeat(65), "x".repeat(64), "新词").random(random)
                    1 -> "# a comment"
                    2 -> "   "
                    3 -> word().let { (t, s) -> "$t ${reading(s)}" }
                    4 -> word().let { (t, s) -> "$t\t${reading(s)}\t${costs.random(random)}" + if (random.nextInt(6) == 0) " \t" else "" }
                    else -> word().let { (t, s) -> "$t\t${s.joinToString("'") { Syllables.spelling(it) }}\t-${random.nextInt(100)}.${random.nextInt(100)}" }
                }
            }
            return lines.joinToString("¶")
        }

        fun readings(stray: Boolean): String {
            val texts = List(random.nextInt(1, 30)) {
                when (random.nextInt(6)) {
                    0 -> word().first + word().first
                    1 -> word().first.let { it.substring(0, it.offsetByCodePoints(0, 1)) } + "儿"
                    2 -> "绿𠀀"
                    else -> word().first
                }
            }
            return (if (stray) "R1\t" else "R\t") + texts.joinToString(" ")
        }

        fun history(): String = "H\t" + List(random.nextInt(1, 12)) {
            when (random.nextInt(4)) {
                0 -> word().let { (t, s) -> "$t\t${s.joinToString(" ") { Syllables.spelling(it) }}" }
                1 -> "  "
                else -> word().first
            }
        }.joinToString("¶")
    }
}
