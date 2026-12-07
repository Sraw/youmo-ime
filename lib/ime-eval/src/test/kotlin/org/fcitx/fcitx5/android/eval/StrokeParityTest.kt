/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.phrase.CharInfoBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.stroke.StrokeShape
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.util.Locale
import kotlin.random.Random

/**
 * The Rust engine's golden files for 笔画 (lib/engine-rs/parity/stroke): a small made-up `pinyin.data`,
 * `stroke.data` and `charinfo.data`, and the Kotlin engine's lists over them ([StrokeDump]), which `cargo test`
 * holds the Rust port to. This test holds the Kotlin engine to them. `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/stroke, read by lib/engine-rs/core/tests/stroke_parity.rs; mutation cannot see it.
 */
class StrokeParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinListsAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "stroke")
        if (System.getProperty("parity.record") == "true") record(dir)
        // the made-up data as its generator and the builders make it now: either changed and not recorded fails here
        val made = Made(Random(SEED))
        golden.checkBytes(STROKES, File(dir, STROKES).readBytes(), made.strokes())
        golden.checkBytes(CHAR_INFO, File(dir, CHAR_INFO).readBytes(), made.charInfo())
        golden.checkBytes(PINYIN, File(dir, PINYIN).readBytes(), made.data())
        val scripts = scriptsOf(made)
        for (name in DUMPS) {
            val expected = File(dir, name).readText()
            // the script back: inputs and the settings between them
            val script = expected.lineSequence().filter { it.startsWith('#') || it.startsWith('@') }.map { if (it[0] == '#') it.substring(1) else it }
            golden.checkScript(name, script.toList(), scripts.getValue(name))
            val actual = StringBuilder().also { dump(dir).run(script, it) }.toString()
            golden.check(name, expected.lines(), actual.lines())
        }
    }

    private fun dump(dir: File) = StrokeDump(
        PinyinData.load(ByteBuffer.wrap(File(dir, PINYIN).readBytes())),
        CodeTable.load(ByteBuffer.wrap(File(dir, STROKES).readBytes())),
        CharInfo.load(ByteBuffer.wrap(File(dir, CHAR_INFO).readBytes())),
    )

    private fun record(dir: File) {
        val made = Made(Random(SEED))
        dir.mkdirs()
        File(dir, STROKES).writeBytes(made.strokes())
        File(dir, CHAR_INFO).writeBytes(made.charInfo())
        File(dir, PINYIN).writeBytes(made.data())
        val scripts = scriptsOf(made)
        for (name in DUMPS) File(dir, name).bufferedWriter().use { dump(dir).run(scripts.getValue(name).asSequence(), it) }
    }

    // after the files: the generator's draws go on from them
    private fun scriptsOf(made: Made) = mapOf(SESSION to made.session(), WORDS to made.words(), LOOKUP to made.lookup(), FILTER to made.filter(), INDEX to made.index())

    /**
     * Characters by made-up strokes, most starting with 横 so one stroke finds more than the index sorts; some with a
     * second order, some with a mainland order of their own (held back) or none; scores in steps, so ties are many.
     */
    private class Made(private val random: Random) {
        private val chars = List(CHARS) { Character.toString(0x4e00 + it) }
        private val orders = LinkedHashMap<String, List<String>>()
        private val mainland = HashMap<String, String>()
        private val modelled = ArrayList<String>()
        private val words = ArrayList<String>()

        init {
            for (c in chars.dropLast(NO_STROKES)) {
                val first = order()
                orders[c] = if (random.nextInt(4) == 0) listOf(first, other(first)) else listOf(first)
            }
            for ((c, o) in orders) {
                // the rest none: the table's order only
                val r = random.nextInt(20)
                when {
                    r <= 10 -> mainland[c] = o[0]
                    r <= 13 -> mainland[c] = o.last()
                    r <= 16 -> mainland[c] = other(o[0])
                }
            }
        }

        // short ones too: a character of just the strokes typed is lifted
        private fun order(): String {
            val n = if (random.nextInt(8) == 0) 1 + random.nextInt(3) else 2 + random.nextInt(14)
            val first = if (random.nextInt(4) == 0) Strokes.KEYS.random(random) else 'h'
            return first + String(CharArray(n - 1) { Strokes.KEYS.random(random) })
        }

        private fun other(o: String): String {
            val at = random.nextInt(o.length)
            val c = Strokes.KEYS.filter { it != o[at] }.random(random)
            return o.substring(0, at) + c + o.substring(at + 1)
        }

        fun strokes(): ByteArray {
            val text = StringBuilder("---\nname: made\n...\n")
            for ((c, o) in orders) o.forEach { text.append("$c\t$it\n") }
            // a line twice, as rime-stroke has a few
            orders.entries.take(DOUBLED).forEach { (c, o) -> text.append("$c\t${o[0]}\n") }
            return Strokes.read(text.toString().reader().buffered(), "made").build().toByteArray()
        }

        fun charInfo(): ByteArray {
            val b = CharInfoBuilder().radicals(sequenceOf("1; 2F00; 4E00"), "radicals")
            b.unihan(chars.asSequence().map { "U+%X\tkRSUnicode\t1.0".format(Locale.ROOT, it.codePointAt(0)) }, "unihan")
            // a stroke's shape any of its kind's, so every shape is read
            val shapes = StrokeShape.entries.filter { it.code.isNotEmpty() }.groupBy { it.kind }
            val lines = mainland.entries.sortedBy { it.key }.map { (c, keys) -> "$c\t" + keys.map { k -> shapes.getValue(Strokes.KEYS.indexOf(k) + 1).random(random).code }.joinToString(" ") }
            return b.orders(lines.asSequence(), "orders").build().toByteArray()
        }

        fun data(): ByteArray {
            val b = PinyinDataBuilder().unigram("<unk>", -8f, 0f)
            val syllables = listOf("a", "ba", "de", "hao", "ni", "shi", "wo", "zhong")
            fun reading(n: Int) = IntArray(n) { Syllables.id(syllables.random(random)) }
            for (c in chars) {
                // some only in the dictionary: no score, so after every scored one
                if (random.nextInt(12) != 0) b.unigram(c, -(1 + random.nextInt(40) * 0.125f), -(random.nextInt(8) * 0.125f)).also { modelled += c }
                b.entry(c, reading(1))
            }
            // the likelier characters make most words
            fun char() = chars[if (random.nextBoolean()) random.nextInt(FREQUENT) else random.nextInt(CHARS)]
            repeat(WORD_COUNT) {
                val n = listOf(2, 2, 2, 2, 3, 3, 4, 4, 5).random(random)
                val w = String(CharArray(n) { char()[0] })
                if (w in words) return@repeat
                words += w
                if (random.nextInt(7) != 0) b.unigram(w, -(2 + random.nextInt(48) * 0.125f), -(random.nextInt(8) * 0.125f)).also { modelled += w }
                b.entry(w, reading(n))
            }
            val pairs = LinkedHashSet<Pair<String, String>>()
            repeat(BIGRAMS) { pairs += modelled.random(random) to modelled.random(random) }
            pairs.forEach { (p, w) -> b.bigram(p, w, -(random.nextInt(24) * 0.125f), -(random.nextInt(8) * 0.125f)) }
            val triples = LinkedHashSet<Triple<String, String, String>>()
            repeat(TRIGRAMS) { pairs.random(random).let { (p2, p) -> triples += Triple(p2, p, modelled.random(random)) } }
            triples.forEach { (p2, p, w) -> b.trigram(p2, p, w, -(random.nextInt(16) * 0.125f)) }
            return b.build().toByteArray()
        }

        // a character's strokes as a user types them: the mainland's order, else the table's
        private fun typed(c: String) = mainland[c] ?: orders[c]?.first()

        private fun prefixes(o: String) = (1..o.length).map { o.substring(0, it) }

        private fun contexts() = listOf("-", "-", modelled.random(random), modelled.random(random) + modelled.random(random), "ab", words.random(random) + "x")

        // with a stroke or a few as `*`; never the first, which a session commits as itself
        private fun wild(p: String, n: Int) = p.toCharArray().also { a -> repeat(n) { if (a.size > 1) a[1 + random.nextInt(a.size - 1)] = '*' } }.concatToString()

        fun session(): List<String> {
            val out = ArrayList<String>()
            for ((i, before) in contexts().withIndex()) {
                out += listOf("@before $before", "@keys ${if (i % 2 == 0) "letters" else "screen"}", "@mainland ${if (i == 3) "off" else "on"}", "@limit ${if (i == 1) 3 else 12}")
                repeat(12) { typed(orders.keys.random(random))?.let { out += prefixes(it) } }
                repeat(12) { out += wild(typed(orders.keys.random(random))!!, 1 + random.nextInt(5)) }
                out += listOf("h", "hh", "s", "z", "h*", "h**", "h***", "h****", "hz*")
            }
            return out
        }

        // 分词: k strokes of each character, typed key by key; parts starting with `*`
        fun words(): List<String> {
            val out = ArrayList<String>()
            for ((i, before) in contexts().withIndex()) {
                out += listOf("@before $before", "@keys ${if (i % 2 == 0) "screen" else "letters"}", "@mainland ${if (i == 2) "off" else "on"}", "@limit ${if (i == 4) 4 else 10}")
                repeat(10) {
                    val w = words.random(random).take(4)
                    val k = 1 + random.nextInt(3)
                    val p = w.mapNotNull { typed(it.toString())?.take(k) }.joinToString("'")
                    (1..p.length).map { p.substring(0, it) }.filter { "''" !in it }.forEach { out += it }
                }
                repeat(8) { out += words.random(random).take(4).mapNotNull { typed(it.toString())?.take(2) }.joinToString("'").let { wild(it, 1 + random.nextInt(3)) } }
                out += listOf("h'", "h'h", "h'*", "h'*z", "hs'h'p'z", "h'h'h'h", "z'z")
            }
            return out
        }

        fun lookup(): List<String> {
            val out = mutableListOf("@mode lookup", "@limit 8")
            repeat(60) { orders.values.random(random).first().let { o -> (1..minOf(o.length, 6)).forEach { out += o.substring(0, it) } } }
            out += listOf("@limit 30", "h", "s", "p", "n", "z", "hh", "hz")
            return out
        }

        // another input method's list: characters, words, marks and emoji after them, Latin, digits, 〇
        fun filter(): List<String> {
            val out = mutableListOf("@mode filter")
            val others = listOf("，", "。", "😀", "★", "ok", "Hi", "2", "〇", "丂丂", "龠")
            fun list(n: Int) = List(n) { if (random.nextInt(5) == 0) others.random(random) else if (random.nextBoolean()) chars.random(random) else words.random(random) }.joinToString(" ")
            for ((i, lookAhead) in listOf(2000, 2000, 40, 33, 32, 1, 0).withIndex()) {
                out += listOf("@look-ahead $lookAhead", "@singles ${listOf(2, 0, 1, 5, 3, 2, 2)[i]}", "@mainland ${if (i == 1) "off" else "on"}", "@limit ${if (i == 4) 3 else 12}")
                repeat(90) {
                    val drawn = typed(chars.random(random))?.take(1 + random.nextInt(4)) ?: "h"
                    out += "$drawn\t${list(5 + random.nextInt(120))}"
                }
            }
            return out
        }

        fun index(): List<String> {
            val out = mutableListOf("@mode index", "@limit 10")
            for ((i, whole) in listOf(3, 1, 5).withIndex()) {
                out += listOf("@whole $whole", "@mainland ${if (i == 1) "off" else "on"}")
                repeat(25) { typed(orders.keys.random(random))?.let { o -> out += o.take(1 + random.nextInt(o.length)) } }
                repeat(15) { out += wild(typed(orders.keys.random(random))!!, random.nextInt(6)) }
                out += listOf("h", "*h", "**", "****z", "hx", "hhh")
            }
            for (most in listOf(40000, 50, 5000, 7)) {
                out += "@most $most"
                repeat(20) { out += words.random(random).take(4).mapNotNull { typed(it.toString())?.take(1 + random.nextInt(2)) }.joinToString("'") }
                out += listOf("h'h", "h''", "'h", "*'h", "h'*'z", "h'h'h'h'h", "h", "x'h")
            }
            return out
        }
    }

    private companion object {
        const val SEED = 20261202
        const val CHARS = 4400
        const val FREQUENT = 400
        const val NO_STROKES = 200
        const val DOUBLED = 5
        const val WORD_COUNT = 3000
        const val BIGRAMS = 3000
        const val TRIGRAMS = 1000

        const val PINYIN = "pinyin.data"
        const val STROKES = "stroke.data"
        const val CHAR_INFO = "charinfo.data"

        const val SESSION = "session.tsv"
        const val WORDS = "words.tsv"
        const val LOOKUP = "lookup.tsv"
        const val FILTER = "filter.tsv"
        const val INDEX = "index.tsv"
        val DUMPS = listOf(SESSION, WORDS, LOOKUP, FILTER, INDEX)
    }
}
