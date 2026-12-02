/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's golden files (lib/engine-rs/parity): a small made-up `pinyin.data` and the Kotlin decoder's
 * candidates for inputs over it, which `cargo test` holds the Rust decoder to. This test holds the Kotlin decoder
 * to them, so a change to either engine's decoding fails here or there. `-Pparity.record=true` writes them anew.
 */
class RustParityTest {

    @Test
    fun kotlinDecodesAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        if (System.getProperty("parity.record") == "true") record(dir)
        val data = PinyinData.load(ByteBuffer.wrap(File(dir, DATA).readBytes()))
        for ((name, typos) in DUMPS) {
            val expected = File(dir, name).readText()
            val inputs = expected.lineSequence().filter { it.startsWith('#') }.map { it.substring(1) }
            val actual = StringBuilder().also { DecodeDump.run(data, inputs, typos, it) }.toString()
            // the first line that differs, not the whole file
            val (e, a) = expected.lines() to actual.lines()
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("$name line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    private fun record(dir: File) {
        val made = Made(Random(SEED))
        dir.mkdirs()
        File(dir, DATA).writeBytes(made.data())
        val data = PinyinData.load(ByteBuffer.wrap(File(dir, DATA).readBytes()))
        for ((name, typos) in DUMPS) {
            File(dir, name).bufferedWriter().use { DecodeDump.run(data, made.inputs(typos).asSequence(), typos, it) }
        }
    }

    /** Words over a few syllables, with every part decoding reads: n-grams of each order, words the model lacks, polyphones, non-BMP text. */
    private class Made(private val random: Random) {
        private val syllables = listOf(
            "a", "ai", "an", "ang", "ba", "bu", "chang", "chu", "da", "de", "er", "ge", "guo", "hao", "he", "jia", "jian",
            "jiang", "jie", "ju", "jue", "lai", "le", "lve", "m", "ma", "men", "n", "ng", "ni", "nv", "o", "ou", "qu",
            "ren", "shang", "shi", "shuo", "ta", "wo", "xi", "xian", "xiang", "yi", "you", "zai", "zhang", "zhong", "zi",
        )
        private var nextChar = 0x4e00
        private val chars = syllables.associateWith { s ->
            // shi past the 16 words per reading a later syllable keeps; one with a character outside the BMP
            val n = when (s) { "shi" -> 24; "de" -> 18; "o", "ng", "m" -> 1; else -> 1 + random.nextInt(6) }
            List(n) { if (s == "zi" && it == 0) Character.toString(0x2070e) else Character.toString(nextChar++) }
        }
        val words = ArrayList<Pair<String, List<String>>>()
        private val modelled = ArrayList<String>()

        fun data(): ByteArray {
            val b = PinyinDataBuilder().unigram("<unk>", -7f, 0f)
            val texts = HashSet<String>()
            val entries = HashSet<Pair<String, List<String>>>()
            fun add(text: String, reading: List<String>, inModel: Boolean) {
                if (!entries.add(text to reading)) return
                if (texts.add(text) && inModel) {
                    b.unigram(text, -(1 + random.nextFloat() * 6), -(random.nextFloat() * 1.5f))
                    modelled += text
                }
                b.entry(text, reading.map(Syllables::id).toIntArray())
                words += text to reading
            }
            for ((s, cs) in chars) cs.forEach { add(it, listOf(s), true) }
            repeat(400) {
                val reading = List(2 + random.nextInt(3)) { syllables.random(random) }
                // one in ten only in the dictionary: the model scores it as <unk>
                add(reading.joinToString("") { chars.getValue(it).random(random) }, reading, random.nextInt(10) != 0)
            }
            // a word at a second reading
            words.take(30).filter { it.second.size == 1 }.forEach { (text, _) -> add(text, listOf(syllables.random(random)), true) }
            add("ＡＢ", listOf("A", "B"), true)
            val bigrams = LinkedHashSet<Pair<String, String>>()
            repeat(600) { bigrams += modelled.random(random) to modelled.random(random) }
            bigrams.forEach { (p, w) -> b.bigram(p, w, -(random.nextFloat() * 4), -(random.nextFloat() * 1.5f)) }
            val trigrams = LinkedHashSet<Triple<String, String, String>>()
            repeat(300) { bigrams.random(random).let { (p2, p) -> trigrams += Triple(p2, p, modelled.random(random)) } }
            trigrams.forEach { (p2, p, w) -> b.trigram(p2, p, w, -(random.nextFloat() * 3)) }
            return b.build().toByteArray()
        }

        fun inputs(typos: Boolean): List<String> {
            val out = LinkedHashSet<String>()
            val multi = words.filter { it.second.size > 1 }
            fun spelt(n: Int) = List(n) { multi.random(random).second }.flatten()
            // every key of a few sentences, as typing gives them
            repeat(if (typos) 12 else 4) { spelt(1 + random.nextInt(3)).joinToString("").let { s -> (1..s.length).forEach { out += s.substring(0, it) } } }
            repeat(if (typos) 120 else 40) {
                val reading = spelt(1 + random.nextInt(4))
                out += reading.joinToString("")
                out += reading.joinToString("'")
                // 简拼, half typed, and typed with slips the typo option reads
                out += reading.joinToString("") { it.take(if (it.startsWith("zh") || it.startsWith("ch") || it.startsWith("sh")) 2 else 1) }
                out += reading.joinToString("") { it.take(1 + random.nextInt(it.length)) }
                out += reading.joinToString("") { it.replace("ang", "agn").replace("ong", "on") }
            }
            out += listOf("'", "''nihao", "ni''", "i", "u1", "ni2hao", "AB", "xian", "xi'an", "lve", "lue", "zhagn", "zhon", "jv", "ng", "nmng")
            return out.toList()
        }
    }

    private companion object {
        const val SEED = 20261202
        const val DATA = "fixture.data"
        val DUMPS = listOf("typos.tsv" to true, "no-typos.tsv" to false)
    }
}
