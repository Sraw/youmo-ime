/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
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
            // the script back: inputs and the settings between them
            val inputs = expected.lineSequence().filter { it.startsWith('#') || it.startsWith('@') }.map { if (it[0] == '#') it.substring(1) else it }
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
            val script = when (name) {
                FEATURES -> made.features()
                SHUANGPIN -> made.shuangpin()
                else -> made.inputs(typos)
            }
            File(dir, name).bufferedWriter().use { DecodeDump.run(data, script.asSequence(), typos, it) }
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

        /** A script of the rest of a decode: building on the last key, fuzzy pairs, slips and touches, Latin letters, coarse words, whole-input scores, tones, user words and contexts. */
        fun features(): List<String> {
            val out = ArrayList<String>()
            val multi = words.filter { it.second.size > 1 }
            fun spelt(n: Int) = List(n) { multi.random(random).second }.flatten()
            fun context() = "${random.nextInt(1, modelled.size)},${random.nextInt(1, modelled.size)}"
            // typing on, backspaces, and another ending; every few keys in a new context
            out += "@incremental on"
            repeat(10) {
                val s = spelt(2 + random.nextInt(3)).joinToString("")
                val t = s.substring(0, s.length / 2) + spelt(1 + random.nextInt(2)).joinToString("")
                val ctx = if (random.nextBoolean()) "" else context()
                (1..s.length).forEach { out += s.substring(0, it) + "\t" + ctx }
                (s.length - 1 downTo s.length / 2).forEach { out += s.substring(0, it) + "\t" + ctx }
                (s.length / 2 + 1..t.length).forEach { out += t.substring(0, it) }
            }
            // jumps: a whole input after a short one and back, as a paste or a cleared input gives them
            repeat(6) {
                val s = spelt(3 + random.nextInt(3)).joinToString("")
                out += s.substring(0, 1 + random.nextInt(3))
                out += s
                out += s.substring(0, s.length / 2)
                out += s + spelt(1).joinToString("")
            }
            out += "@incremental off"
            out += "@fuzzy ${Fuzzy.entries.joinToString(",")}"
            repeat(30) {
                out += spelt(1 + random.nextInt(3)).joinToString("") {
                    it.replace("zh", "z").replace("ang", "an").replace("eng", "en").replace("ing", "in").replace("n", "l")
                }
            }
            out += "@incremental on"
            repeat(3) { spelt(3).joinToString("").let { s -> (1..s.length).forEach { out += s.substring(0, it) } } }
            out += "@incremental off"
            out += "@fuzzy -"
            out += "@neighbours on"
            repeat(30) {
                val s = spelt(1 + random.nextInt(3)).joinToString("")
                val i = random.nextInt(s.length)
                val slipped = NEIGHBOURS[s[i]]?.random(random)?.let { s.substring(0, i) + it + s.substring(i + 1) } ?: s
                out += slipped
                out += slipped + "\t\t" + slipped.map { touch(it) }.joinToString(" ")
            }
            out += "@incremental on"
            repeat(3) {
                val s = spelt(2).joinToString("")
                val touches = s.map { touch(it) }
                (1..s.length).forEach { out += s.substring(0, it) + "\t\t" + touches.take(it).joinToString(" ") }
            }
            out += "@incremental off"
            out += "@neighbours off"
            out += "@latin on"
            out += listOf("ab", "nihaoab", "abni", "a", "ba", "abab")
            out += "@latin off"
            out += "@coarse ${words.shuffled(random).take(40).map { it.first }.distinct().joinToString(",")}"
            repeat(20) { out += spelt(1 + random.nextInt(2)).joinToString("") }
            out += "@coarse -"
            out += "@whole on"
            repeat(20) {
                val reading = spelt(1 + random.nextInt(2))
                out += reading.joinToString("")
                out += reading.joinToString("") { it.take(1) }
            }
            out += "@whole off"
            out += "@tones on"
            repeat(20) { out += spelt(1 + random.nextInt(2)).joinToString("") { it + (1 + random.nextInt(5)) } }
            out += "@incremental on"
            spelt(3).joinToString("") { it + (1 + random.nextInt(5)) }.let { s -> (1..s.length).forEach { out += s.substring(0, it) } }
            out += "@incremental off"
            out += "@tones off"
            var nextChar = 0x9000
            fun text(n: Int) = String(CharArray(n) { (nextChar++).toChar() })
            val readings = List(12) { spelt(1) }
            readings.forEachIndexed { i, r ->
                val flags = listOf("-", "c", "b", "s", "m", "mc", "-", "s", "m", "-", "c", "-")[i]
                out += "@user ${text(r.size)} ${r.joinToString("'")} ${random.nextInt(0, 5)}.5 $flags"
            }
            repeat(5) { out += "@count ${random.nextInt(1, modelled.size)} 2.0" }
            out += "@chosen ${random.nextInt(1, modelled.size)}"
            out += "@block ${random.nextInt(1, modelled.size)}"
            readings.forEach { r ->
                out += r.joinToString("")
                out += r.joinToString("") { it.take(1) } + "\t" + context()
            }
            out += "@incremental on"
            readings.take(4).forEach { r -> r.joinToString("").let { s -> (1..s.length).forEach { out += s.substring(0, it) } } }
            out += "@incremental off"
            out += "@user -"
            // asks of the same decode, as the session makes them
            repeat(10) {
                val s = spelt(1 + random.nextInt(3)).joinToString("")
                out += "$s\t\t\tw80 m16 a0,${1 + random.nextInt(s.length)} s${1 + random.nextInt(s.length)}"
            }
            return out
        }

        /** Each 双拼 scheme: typing on, whole readings, initials alone, half typed, random keys, slips, fuzzy pairs, Latin letters. */
        fun shuangpin(): List<String> {
            val out = ArrayList<String>()
            val schemes = listOf(
                "ZIRANMA" to ShuangpinScheme.ZIRANMA, "MICROSOFT" to ShuangpinScheme.MICROSOFT, "XIAOHE" to ShuangpinScheme.XIAOHE,
                "SHOUDAO" to ShuangpinScheme.SHOUDAO, "LUAN17" to ShuangpinScheme.LUAN17,
            )
            for ((name, scheme) in schemes) {
                fun code(s: String) = scheme.encode(Syllables.id(s))
                val typed = words.filter { w -> w.second.size > 1 && w.second.all { code(it) != null } }
                fun spelt(n: Int) = List(n) { typed.random(random).second }.flatten()
                fun keys(reading: List<String>) = reading.joinToString("") { code(it)!! }
                val keys = ('a'..'z').toList() + ';'
                out += "@shuangpin $name"
                out += "@incremental on"
                repeat(3) {
                    val s = keys(spelt(2 + random.nextInt(2)))
                    (1..s.length).forEach { out += s.substring(0, it) }
                    (s.length - 1 downTo s.length / 2).forEach { out += s.substring(0, it) }
                }
                out += "@incremental off"
                repeat(25) {
                    val reading = spelt(1 + random.nextInt(3))
                    val k = keys(reading)
                    out += k
                    out += reading.joinToString("") { code(it)!!.take(1) }
                    out += k.dropLast(1)
                    out += k.substring(0, 2) + reading.drop(1).joinToString("") { code(it)!!.take(1) }
                }
                repeat(25) { out += String(CharArray(1 + random.nextInt(6)) { keys.random(random) }) }
                out += listOf("jv", "qv", "a", "e", "o", "aa", "ee", "oo", ";", "y;", "AB", "niAB", "Ua", "ni'hao")
                out += "@abbreviations off"
                repeat(6) { spelt(2).let { r -> out += code(r[0])!!.take(1) + keys(r.drop(1)) } }
                out += "@abbreviations on"
                out += "@neighbours on"
                repeat(12) {
                    val s = keys(spelt(1 + random.nextInt(2)))
                    val i = random.nextInt(s.length)
                    val slipped = NEIGHBOURS[s[i]]?.random(random)?.let { s.substring(0, i) + it + s.substring(i + 1) } ?: s
                    out += slipped
                    out += slipped + "\t\t" + slipped.map { touch(it) }.joinToString(" ")
                }
                out += "@neighbours off"
                out += "@fuzzy ${Fuzzy.entries.joinToString(",")}"
                repeat(8) { out += keys(spelt(1 + random.nextInt(2))) }
                out += "@fuzzy -"
                out += "@latin on"
                out += listOf("ab", "abab", "ni" + "ab")
                out += "@latin off"
                repeat(3) {
                    val s = keys(spelt(2))
                    out += "$s\t\t\tw40 m8 a0,${1 + random.nextInt(s.length)} s${1 + random.nextInt(s.length)}"
                }
            }
            out += "@shuangpin -"
            return out
        }

        private fun touch(c: Char): String {
            fun place() = random.nextInt(-50, 51) / 100f
            val near = NEIGHBOURS[c].orEmpty().toList().joinToString("") { "|$it,${random.nextInt(-1, 2)}.0,${random.nextInt(-1, 2)}.0,1.0,1.0" }
            return "${place()},${place()},36.0,48.0$near"
        }
    }

    private companion object {
        const val SEED = 20261202
        const val DATA = "fixture.data"
        const val FEATURES = "features.tsv"
        const val SHUANGPIN = "shuangpin.tsv"
        val DUMPS = listOf("typos.tsv" to true, "no-typos.tsv" to false, FEATURES to true, SHUANGPIN to true)

        // each key's neighbours on a QWERTY layout, as KeyNeighbours has them
        val NEIGHBOURS: Map<Char, String> = listOf("qwertyuiop", "asdfghjkl", "zxcvbnm").let { rows ->
            val offset = floatArrayOf(0f, 0.5f, 1.5f)
            rows.flatMapIndexed { r, row ->
                row.mapIndexed { i, c ->
                    val x = offset[r] + i
                    c to rows.flatMapIndexed { r2, row2 ->
                        row2.filterIndexed { j, d -> d != c && kotlin.math.abs(r2 - r) <= 1 && kotlin.math.abs(offset[r2] + j - x) <= 1f }.toList()
                    }.joinToString("")
                }
            }.toMap()
        }
    }
}
