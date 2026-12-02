/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.user.DictionaryCompiler
import org.fcitx.fcitx5.android.engine.user.DictionaryFile
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.file.Files
import kotlin.random.Random

/**
 * The Rust engine's golden files for merged dictionaries (lib/engine-rs/parity/user/dict-N.src, .ymd and dict.tsv):
 * made-up libime sources over the words of `parity/fixture.data` ([DictionarySources]), the bytes
 * [DictionaryCompiler] makes of them, and what [DictionaryFile] reads in those bytes ([DictionaryDump]): the Rust
 * compiler is held to the bytes, its reader to the reading. `-Pparity.record=true` writes them anew.
 */
class UserDictionaryParityTest {

    @Test
    fun kotlinWritesDictionariesAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "user")
        val data = PinyinData.load(ByteBuffer.wrap(File(parity, UserParityTest.DATA).readBytes()))
        if (System.getProperty("parity.record") == "true") record(data, dir)
        val dump = StringBuilder()
        for (n in 0 until CASES) {
            val sources = DictionarySources.read(File(dir, "dict-$n.src").readLines())
            val made = DictionaryDump.compile(data, sources, dump)
            val expected = File(dir, "dict-$n.ymd").takeIf { it.exists() }?.readBytes()
            assertEquals("dict-$n.ymd: the same bytes", true, expected contentEquals made)
            if (made != null) DictionaryDump.read(made, dump, if (n == CASES - 1) BIG_EVERY else 1)
        }
        val (e, a) = File(dir, OUTPUT).readText().lines() to dump.toString().lines()
        val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
        assertEquals("$OUTPUT line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
    }

    private fun record(data: PinyinData, dir: File) {
        dir.mkdirs()
        val words = UserDump.dictionaryWords(data).filter { it.second.isNotEmpty() }
        val dump = StringBuilder()
        for (n in 0 until CASES) {
            val random = Random(UserParityTest.SEED + 100 + n)
            val sources = if (n == CASES - 1) DictionarySources.big(random) else DictionarySources(random, words).make(n)
            File(dir, "dict-$n.src").writeText(DictionarySources.write(sources))
            val made = DictionaryDump.compile(data, sources, dump)
            File(dir, "dict-$n.ymd").let { if (made != null) it.writeBytes(made) else it.delete() }
            if (made != null) DictionaryDump.read(made, dump, if (n == CASES - 1) BIG_EVERY else 1)
        }
        File(dir, OUTPUT).writeText(dump.toString())
    }

    companion object {
        const val CASES = 6
        const val OUTPUT = "dict.tsv"

        // the big case's places and nodes read: every 97th
        const val BIG_EVERY = 97
    }
}

/** Sources as one file: a `@@ name` line starts each. */
internal class DictionarySources(private val random: Random, private val words: List<Pair<String, IntArray>>) {

    fun make(n: Int): List<Pair<String, List<String>>> = List(1 + random.nextInt(4)) { s ->
        val kind = random.nextInt(6)
        "source $s${if (random.nextInt(5) == 0) "/x\\ty" else ""}" to List(if (n == 0) 0 else 20 + random.nextInt(400)) { line(kind) }
    }

    private fun weight(kind: Int): String = when (kind) {
        0 -> "-${random.nextInt(1, 90) / 10f}"
        1 -> "${random.nextInt(1, 1000) / 1000f}"
        2 -> "${random.nextInt(2, 50000)}"
        3 -> listOf("-1.5", "0.5", "3", "0").random(random)
        4 -> ""
        else -> listOf("0", "-2", "").random(random)
    }

    private fun line(kind: Int): String = when (random.nextInt(24)) {
        0 -> "# a comment"
        1 -> "  "
        2 -> listOf("x", "a b c d", "你 nii 1", "\"你\" ni NaN", "你 ni Infinity", "好 hao 1 2").random(random)
        3 -> long()
        4, 5, 6 -> joined(kind)
        else -> words.random(random).let { (t, s) -> "$t ${Syllables.apostrophed(s)} ${weight(kind)}".trimEnd() }
    }

    // past MAX_SYLLABLES now and then
    private fun long(): String {
        val parts = List(5 + random.nextInt(20)) { words.random(random) }
        return "${parts.joinToString("") { it.first }} ${parts.joinToString("'") { Syllables.apostrophed(it.second) }} -3"
    }

    private fun joined(kind: Int): String {
        val parts = List(2 + random.nextInt(3)) { words.random(random) }
        return "${parts.joinToString("") { it.first }} ${parts.joinToString("'") { Syllables.apostrophed(it.second) }} ${weight(kind)}".trimEnd()
    }

    companion object {
        private const val MARK = "@@ "

        fun write(sources: List<Pair<String, List<String>>>): String = buildString {
            for ((name, lines) in sources) {
                append(MARK).append(name).append('\n')
                lines.forEach { append(it).append('\n') }
            }
        }

        fun read(lines: List<String>): List<Pair<String, List<String>>> {
            val out = ArrayList<Pair<String, ArrayList<String>>>()
            for (line in lines) if (line.startsWith(MARK)) out += line.substring(MARK.length) to ArrayList() else out.last().second += line
            return out
        }

        // past a reading's cap and the score book's: a linear code
        fun big(random: Random): List<Pair<String, List<String>>> {
            fun line(c: Int, syllable: String) = "${c.toChar()} $syllable -${random.nextInt(1, 200_000_000) / 10_000_000f}"
            val ni = (0x4E00 until 0x4E00 + 16_500).map { line(it, "ni") }
            val more = listOf("hao", "a", "ma", "de").flatMap { syllable -> (0x4E00 until 0x4E00 + 14_000).map { line(it, syllable) } }
            return listOf("ni" to ni, "more" to more)
        }
    }
}

/** What the compiler makes of sources, and what the reader reads in its bytes, as lines. */
internal object DictionaryDump {

    fun compile(data: PinyinData, sources: List<Pair<String, List<String>>>, out: StringBuilder): ByteArray? {
        val work = Files.createTempDirectory("dict-parity").toFile()
        try {
            val dest = File(work, "merged.ymd")
            val result = try {
                DictionaryCompiler.compile(
                    sources.map { it.second.asSequence() }, dest, stamp = "parity\nstamp", base = "base\r1",
                    inBase = DictionaryCompiler.inBase(data), names = sources.map { it.first },
                )
            } catch (e: IOException) {
                out.append("!\t").append(e.message).append('\n')
                return null
            }
            out.append("=\t").append(result.words).append('\t').append(result.inBase).append('\t').append(result.unread).append('\n')
            out.append("S\t").append(DictionaryCompiler.sourceWords(dest).entries.joinToString("\t") { "${it.key}=${it.value}" }).append('\n')
            return dest.readBytes()
        } finally {
            work.deleteRecursively()
        }
    }

    fun read(bytes: ByteArray, out: StringBuilder, every: Int) {
        val f = DictionaryFile.of(ByteBuffer.wrap(bytes))
        out.append("F\t").append(f.size).append('\t').append(f.trieWords).append('\t').append(f.nodes).append('\t')
            .append(f.stamp).append('\t').append(f.base).append('\n')
        for (p in 0 until f.size step every) {
            val text = f.text(p)
            val s = f.syllables(p)
            out.append("w\t").append(text).append('\t').append(Syllables.apostrophed(s)).append('\t')
                .append("%08x".format(f.score(p).toRawBits())).append('\t').append(f.find(text, s)).append('\t')
                .append(f.placesOf(text).joinToString(",")).append('\n')
        }
        for (node in 0 until f.nodes step every) {
            out.append("n\t").append(f.nodeSyllable(node)).append('\t').append(f.firstChild(node)).append('\t').append(f.childCount(node))
                .append('\t').append(f.wordCount(node)).append('\n')
        }
    }
}
