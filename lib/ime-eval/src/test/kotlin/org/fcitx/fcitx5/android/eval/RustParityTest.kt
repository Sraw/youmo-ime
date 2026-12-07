/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.KeyBoxes
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.reading.Zhuyin
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's golden files (lib/engine-rs/parity): a small made-up `pinyin.data` and the Kotlin decoder's
 * candidates for inputs over it, which `cargo test` holds the Rust decoder to. This test holds the Kotlin decoder
 * to them, so a change to either engine's decoding fails here or there. `-Pparity.record=true` writes them anew.
 * contract: the lib/engine-rs/parity .tsv files and fixture.data, read by lib/engine-rs/core/tests/parity.rs; mutation cannot see it.
 */
class RustParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinDecodesAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        if (System.getProperty("parity.record") == "true") record(dir)
        // the made-up data as its generator and the builders make it now: either changed and not recorded fails here
        val made = Made(Random(SEED))
        golden.checkBytes(DATA, File(dir, DATA).readBytes(), made.data())
        val data = PinyinData.load(ByteBuffer.wrap(File(dir, DATA).readBytes()))
        for ((name, typos) in DUMPS) {
            val expected = File(dir, name).readText()
            // the script back: inputs and the settings between them
            val inputs = expected.lineSequence().filter { it.startsWith('#') || it.startsWith('@') }.map { if (it[0] == '#') it.substring(1) else it }
            golden.checkScript(name, inputs.toList(), scriptOf(made, name, typos))
            val actual = StringBuilder().also { DecodeDump.run(data, inputs, typos, it) }.toString()
            golden.check(name, expected.lines(), actual.lines())
        }
    }

    private fun record(dir: File) {
        val made = Made(Random(SEED))
        dir.mkdirs()
        File(dir, DATA).writeBytes(made.data())
        val data = PinyinData.load(ByteBuffer.wrap(File(dir, DATA).readBytes()))
        for ((name, typos) in DUMPS) {
            val script = scriptOf(made, name, typos)
            File(dir, name).bufferedWriter().use { DecodeDump.run(data, script.asSequence(), typos, it) }
        }
    }

    // after the data, in DUMPS' order: the generator's draws go on from one to the next
    private fun scriptOf(made: Made, name: String, typos: Boolean): List<String> = when (name) {
        FEATURES -> made.features()
        SHUANGPIN -> made.shuangpin()
        KEYED -> made.keyed()
        GROUPED_SHUANGPIN -> made.groupedShuangpin()
        else -> made.inputs(typos)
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
            // layers for LayerPrior, by each text's first character: no random draw, so the rest stays as it was
            val b = PinyinDataBuilder().layers(listOf("base", "new", "pop")).unigram("<unk>", -7f, 0f)
            val texts = HashSet<String>()
            val entries = HashSet<Pair<String, List<String>>>()
            fun add(text: String, reading: List<String>, inModel: Boolean) {
                if (!entries.add(text to reading)) return
                if (texts.add(text) && inModel) {
                    b.unigram(text, -(1 + random.nextFloat() * 6), -(random.nextFloat() * 1.5f))
                    modelled += text
                }
                b.entry(text, reading.map(Syllables::id).toIntArray(), layer = text.codePointAt(0) % 3)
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
            typingFeatures(out, ::spelt, ::context)
            otherFeatures(out, ::spelt, ::context)
            return out
        }

        private fun typingFeatures(out: MutableList<String>, spelt: (Int) -> List<String>, context: () -> String) {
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
        }

        private fun otherFeatures(out: MutableList<String>, spelt: (Int) -> List<String>, context: () -> String) {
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
            // word layers' priors (a lift past 0 held there), under whole-input scores, typing on and user words
            out += "@prior new=0.6,pop=-0.4"
            repeat(15) { out += spelt(1 + random.nextInt(3)).joinToString("") + "\t" + context() }
            out += "@whole on"
            repeat(8) { spelt(1 + random.nextInt(2)).let { r -> out += r.joinToString(""); out += r.joinToString("") { it.take(1) } } }
            out += "@whole off"
            out += "@prior base=-0.3,new=2.5"
            out += "@incremental on"
            repeat(2) { spelt(3).joinToString("").let { s -> (1..s.length).forEach { out += s.substring(0, it) } } }
            out += "@incremental off"
            readings.take(4).forEachIndexed { i, r -> out += "@user ${text(r.size)} ${r.joinToString("'")} ${i + 1}.5 -" }
            readings.take(4).forEach { r -> out += r.joinToString("") }
            out += "@user -"
            out += "@prior -"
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
            val boards = listOf(TouchBoxes.QWERTY, TouchBoxes.QWERTY_SEMICOLON, TouchBoxes.QWERTY)
            for ((i, name) in listOf("XIAOHE", "MICROSOFT", "ZIRANMA").withIndex()) {
                unpaired(out, i, name, schemes.toMap().getValue(name), boards[i], { it }, if (name == "XIAOHE") listOf("xorm") else emptyList())
            }
            out += "@shuangpin -"
            return out
        }

        /**
         * 简拼 off and the unpaired slips under each pair of switches: words with a key slipped where the pair as typed
         * reads nothing, random pairs, each key tapped mid-key, a fifth or nearly half off, or with no place. Its own
         * random ([n]th), so the scripts before and after keep theirs.
         */
        fun unpaired(out: MutableList<String>, n: Int, name: String, scheme: ShuangpinScheme, board: KeyBoxes, key: (Char) -> Char, more: List<String>) {
            val random = Random(SEED + 100 + n)
            fun code(s: String) = scheme.encode(Syllables.id(s))?.map(key)?.joinToString("")
            val pairs = (0 until Syllables.count).mapNotNull { code(Syllables.spelling(it)) }.toSet()
            val typed = words.filter { w -> w.second.all { code(it) != null } }
            fun touch(c: Char): String {
                if (random.nextInt(8) == 0) return "-"
                val dx = listOf(0f, 0.2f, -0.2f, 0.45f, -0.45f).random(random)
                return board.touch(c, 0f, 0f)?.copy(dx = dx, dy = listOf(0f, 0.2f, -0.3f).random(random))?.text() ?: "-"
            }
            val inputs = ArrayList<String>(more.map { it.map(key).joinToString("") })
            repeat(14) {
                val k = typed.random(random).second.joinToString("") { code(it)!! }
                val at = random.nextInt(k.length)
                val pair = at - at % 2
                val slipped = board.touch(k[at], 0f, 0f)?.near.orEmpty().map { it.char }.filter { d ->
                    (k.substring(0, at) + d + k.substring(at + 1)).substring(pair, pair + 2) !in pairs
                }
                if (slipped.isNotEmpty()) inputs += k.substring(0, at) + slipped.random(random) + k.substring(at + 1)
            }
            val keys = pairs.flatMap { it.toList() }.distinct().sorted()
            repeat(4) { inputs += String(CharArray(2) { keys.random(random) }) }
            val lines = inputs.map { s -> s + "\t\t" + s.map(::touch).joinToString(" ") }
            out += "@shuangpin $name"
            out += "@neighbours on"
            for (alone in listOf("on", "off")) for (slips in listOf("off", "on")) {
                out += "@initialsalone $alone"
                out += "@unpairedslips $slips"
                out += lines
            }
            out += "@initialsalone on"
            out += "@unpairedslips off"
            out += "@neighbours off"
        }

        /**
         * Each grouped keyboard (nine keys, as set, 14, 18, one of the user's, 注音九键, 大千): typing on, whole readings,
         * initials, separators, tones, letters typed as themselves, bar-chosen syllables and initials, 拆字, random
         * keys, tap places, slips, fuzzy pairs, Latin words.
         */
        fun keyed(): List<String> {
            val out = ArrayList<String>()
            val boards = listOf(
                "nine" to NineKeyLetters.STANDARD,
                "nine:ab,cdef,ghi,jkl,mnop,qrs,tuvw,xyz" to NineKeyLetters.of(listOf("ab", "cdef", "ghi", "jkl", "mnop", "qrs", "tuvw", "xyz")),
                "g14" to NineKeyLetters.G14,
                "g18" to NineKeyLetters.G18,
                // rows, a letter on two keys, one on none
                "custom:qwe,rty,uio,p_as,dfg,hjk,l_zx,cbn,m,ai" to NineKeyLetters.custom(listOf("qwe", "rty", "uio", "p as", "dfg", "hjk", "l zx", "cbn", "m", "ai")),
                "zhuyin" to ZhuyinKeys.NINE,
                "dachen" to ZhuyinKeys.DACHEN,
            )
            for ((name, board) in boards) KeyedCases(name, board).let {
                it.typing(out)
                it.rest(out)
            }
            out += "@keys -"
            return out
        }

        private inner class KeyedCases(val name: String, val board: NineKeyLetters) {
            val zhuyin = board == ZhuyinKeys.NINE || board == ZhuyinKeys.DACHEN
            val codes = board.codes.toList()
            fun keys(reading: List<String>): String? {
                val parts = reading.map { if (zhuyin) Zhuyin.of(it) else it }
                if (parts.any { it == null }) return null
                val keys = parts.joinToString("").map { board.keysOf(it).firstOrNull() }
                return if (keys.any { it == null }) null else keys.joinToString("")
            }
            fun spelt(reading: List<String>) = reading.joinToString("") { if (zhuyin) Zhuyin.of(it)!! else it }
            fun fixed(c: Char) = if (zhuyin) ZhuyinKeys.symbolCode(c) else c.uppercaseChar()
            val typed = words.filter { w -> w.second.size > 1 && keys(w.second) != null }
            fun pick(n: Int) = List(n) { typed.random(random).second }.flatten()
            fun place() = if (name.startsWith("custom")) {
                NineKeyLetters.place(random.nextInt(0, 101) / 100f, random.nextInt(0, 101) / 100f).toString()
            } else {
                (random.nextInt(0, 101) / 100f).toString()
            }
            fun taps(s: String) = s.map { if (random.nextInt(5) == 0) "n" else place() }.joinToString(",")
            fun touch(c: Char): String {
                if (random.nextInt(6) == 0) return "-"
                fun at() = random.nextInt(-50, 51) / 100f
                val near = codes.filter { it != c }.shuffled(random).take(2 + random.nextInt(2))
                    .joinToString("") { "|$it,${random.nextInt(-1, 2)}.0,${random.nextInt(-1, 2)}.0,1.0,1.0" }
                return "${at()},${at()},36.0,48.0$near"
            }
            fun slipped(s: String): String {
                val i = random.nextInt(s.length)
                return s.substring(0, i) + codes.random(random) + s.substring(i + 1)
            }

            fun typing(out: MutableList<String>) {
                out += "@keys $name"
                if (zhuyin) out += "@tones on"
                out += "@incremental on"
                repeat(3) {
                    val s = keys(pick(2 + random.nextInt(2)))!!
                    (1..s.length).forEach { out += s.substring(0, it) }
                    (s.length - 1 downTo s.length / 2).forEach { out += s.substring(0, it) }
                }
                out += "@incremental off"
                repeat(25) {
                    val reading = pick(1 + random.nextInt(3))
                    val k = keys(reading)!!
                    out += k
                    out += reading.joinToString("") { keys(listOf(it))!!.take(1) }
                    out += k.dropLast(1)
                    out += reading.joinToString("'") { keys(listOf(it))!! }
                    if (zhuyin) out += reading.joinToString("") { keys(listOf(it))!! + (1 + random.nextInt(5)) }
                    val i = random.nextInt(k.length)
                    out += k.substring(0, i) + fixed(spelt(reading)[i]) + k.substring(i + 1)
                    if (reading.size > 1) {
                        val rest = keys(reading.drop(1))!!
                        out += reading[0] + "'" + rest
                        initialOf(reading[0]).takeIf { it.length == 1 }?.let { out += "$it'$rest" }
                    }
                }
                repeat(25) { out += String(CharArray(1 + random.nextInt(6)) { codes.random(random) }) }
                out += listOf("'", "a'", "zh'", "m'", "ni'")
                out += NineKeyLetters.CHAIZI + keys(pick(1))!!
                out += "@abbreviations off"
                // an initial whose keys also type a syllable (zh as zi): read only with 简拼 on
                val abbreviated = ArrayList<String>()
                repeat(6) { pick(2).let { r -> abbreviated += keys(r.take(1))!!.take(1) + keys(r.drop(1))!! } }
                if (!zhuyin) for (init in listOf("zh", "ch", "sh")) {
                    val k = init.map { board.keysOf(it).firstOrNull() }
                    if (k.none { it == null }) abbreviated += k.joinToString("") + keys(pick(1))!!
                }
                out += abbreviated
                out += "@abbreviations on"
                out += abbreviated
                if (board.isGrouped) repeat(12) { keys(pick(1 + random.nextInt(3)))!!.let { s -> out += "$s\t\t\t\t${taps(s)}" } }
            }

            fun rest(out: MutableList<String>) {
                out += "@neighbours on"
                repeat(12) {
                    val s = slipped(keys(pick(1 + random.nextInt(2)))!!)
                    val touches = s.map { touch(it) }.joinToString(" ")
                    out += s
                    out += "$s\t\t$touches"
                    if (board.isGrouped) out += "$s\t\t$touches\t\t${taps(s)}"
                }
                out += "@neighbours off"
                out += "@fuzzy ${Fuzzy.entries.joinToString(",")}"
                repeat(8) {
                    val reading = pick(1 + random.nextInt(2))
                    val k = keys(reading)!!
                    out += k
                    val i = random.nextInt(k.length)
                    out += k.substring(0, i) + fixed(spelt(reading)[i]) + k.substring(i + 1)
                    if (reading.size > 1) out += reading[0] + "'" + keys(reading.drop(1))!!
                }
                out += listOf("z'", "c'", "l'")
                out += "@fuzzy -"
                if (!zhuyin) {
                    out += "@latin on"
                    val ab = "${board.keysOf('a').first()}${board.keysOf('b').first()}"
                    out += listOf(ab, "A" + ab.drop(1), ab.take(1) + "B", ab + ab, keys(listOf("ni"))!! + ab)
                    out += "@latin off"
                }
                repeat(3) {
                    val s = keys(pick(2))!!
                    out += "$s\t\t\tw40 m8 a0,${1 + random.nextInt(s.length)} s${1 + random.nextInt(s.length)}"
                }
                if (zhuyin) out += "@tones off"
            }
        }

        /**
         * 双拼 on grouped keys (the 18 keys, the nine keys' 双拼) under three schemes: typing on, whole readings, a
         * first key alone, half typed, random keys, bar-chosen syllables and initials (one binding the next key),
         * 拆字, abbreviations, slips, fuzzy pairs, Latin words.
         */
        fun groupedShuangpin(): List<String> {
            val out = ArrayList<String>()
            val boards = listOf("g18" to NineKeyLetters.G18, "ninesp" to NineKeyLetters.NINE_SP)
            val schemes = listOf("ZIRANMA" to ShuangpinScheme.ZIRANMA, "XIAOHE" to ShuangpinScheme.XIAOHE, "MICROSOFT" to ShuangpinScheme.MICROSOFT)
            for ((board, letters) in boards) for ((name, scheme) in schemes) GroupedCases(board, letters, name, scheme).let {
                it.typing(out)
                it.rest(out)
            }
            for ((b, boxes) in listOf(TouchBoxes.G18, TouchBoxes.NINE_SP).withIndex()) {
                val (board, letters) = boards[b]
                out += "@keys $board"
                for ((i, scheme) in schemes.withIndex()) unpaired(out, 3 + 3 * b + i, scheme.first, scheme.second, boxes, letters::key, emptyList())
            }
            out += "@keys -"
            out += "@shuangpin -"
            return out
        }

        private inner class GroupedCases(val board: String, val letters: NineKeyLetters, val name: String, val scheme: ShuangpinScheme) {
            val codes = letters.codes.toList()
            fun code(s: String): String? = scheme.encode(Syllables.id(s))?.map { letters.key(it) }?.takeIf { it.all(letters::isCode) }?.joinToString("")
            val typed = words.filter { w -> w.second.size > 1 && w.second.all { code(it) != null } }
            fun pick(n: Int) = List(n) { typed.random(random).second }.flatten()
            fun keys(reading: List<String>) = reading.joinToString("") { code(it)!! }
            fun touch(c: Char): String {
                if (random.nextInt(6) == 0) return "-"
                fun at() = random.nextInt(-50, 51) / 100f
                val near = codes.filter { it != c }.shuffled(random).take(2 + random.nextInt(2))
                    .joinToString("") { "|$it,${random.nextInt(-1, 2)}.0,${random.nextInt(-1, 2)}.0,1.0,1.0" }
                return "${at()},${at()},36.0,48.0$near"
            }

            fun typing(out: MutableList<String>) {
                out += "@shuangpin $name"
                out += "@keys $board"
                out += "@incremental on"
                repeat(3) {
                    val s = keys(pick(2 + random.nextInt(2)))
                    (1..s.length).forEach { out += s.substring(0, it) }
                    (s.length - 1 downTo s.length / 2).forEach { out += s.substring(0, it) }
                }
                out += "@incremental off"
                repeat(25) {
                    val reading = pick(1 + random.nextInt(3))
                    val k = keys(reading)
                    out += k
                    out += reading.joinToString("") { code(it)!!.take(1) }
                    out += k.dropLast(1)
                    out += k.substring(0, 2) + reading.drop(1).joinToString("") { code(it)!!.take(1) }
                    if (reading.size > 1) {
                        val rest = keys(reading.drop(1))
                        out += reading[0] + "'" + rest
                        initialOf(reading[0]).takeIf { it.isNotEmpty() }?.let { init ->
                            out += "$init'" + code(reading[0])!!.drop(1) + rest
                            out += "$init'"
                            out += "$init'$rest"
                        }
                    }
                }
                repeat(25) { out += String(CharArray(1 + random.nextInt(6)) { codes.random(random) }) }
                out += listOf("'", "a'", "zh'", "m'", "ni'", "e'", NineKeyLetters.CHAIZI + keys(pick(1)))
                // a lone key, a vowel's among them, before a syllable
                for (c in codes) out += "$c" + keys(pick(1))
                out += "@abbreviations off"
                val abbreviated = ArrayList<String>()
                repeat(6) { pick(2).let { r -> abbreviated += code(r[0])!!.take(1) + keys(r.drop(1)) } }
                out += abbreviated
                out += "@abbreviations on"
                out += abbreviated
            }

            fun rest(out: MutableList<String>) {
                out += "@neighbours on"
                repeat(12) {
                    val s = keys(pick(1 + random.nextInt(2)))
                    val i = random.nextInt(s.length)
                    val slipped = s.substring(0, i) + codes.random(random) + s.substring(i + 1)
                    out += slipped
                    out += slipped + "\t\t" + slipped.map { touch(it) }.joinToString(" ")
                }
                out += "@neighbours off"
                out += "@fuzzy ${Fuzzy.entries.joinToString(",")}"
                repeat(8) {
                    val reading = pick(1 + random.nextInt(2))
                    out += keys(reading)
                    if (reading.size > 1) out += reading[0] + "'" + keys(reading.drop(1))
                    initialOf(reading[0]).takeIf { it.isNotEmpty() }?.let { out += "$it'" + code(reading[0])!!.drop(1) }
                }
                out += listOf("z'", "c'", "l'", "n'")
                out += "@fuzzy -"
                out += "@latin on"
                val ab = "${letters.key('a')}${letters.key('b')}"
                out += listOf(ab, ab + ab, keys(listOf("ni")) + ab)
                out += "@latin off"
                repeat(3) {
                    val s = keys(pick(2))
                    out += "$s\t\t\tw40 m8 a0,${1 + random.nextInt(s.length)} s${1 + random.nextInt(s.length)}"
                }
            }
        }

        // a syllable's initial (zh, ch, sh or a consonant), as the bar takes it
        private fun initialOf(s: String): String = when {
            s.length > 1 && s[1] == 'h' && s[0] in "zcs" -> s.take(2)
            s[0] in "bpmfdtnlgkhjqxrzcsyw" -> s.take(1)
            else -> ""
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
        const val KEYED = "keyed.tsv"
        const val GROUPED_SHUANGPIN = "grouped-shuangpin.tsv"
        val DUMPS = listOf(
            "typos.tsv" to true, "no-typos.tsv" to false, FEATURES to true, SHUANGPIN to true, KEYED to true, GROUPED_SHUANGPIN to true,
        )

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
