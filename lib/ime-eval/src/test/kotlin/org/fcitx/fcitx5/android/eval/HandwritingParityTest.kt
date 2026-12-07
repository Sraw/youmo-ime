/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's golden files for handwriting (lib/engine-rs/parity/handwriting): a small made-up `pinyin.data`
 * and, over it, the Kotlin decoder's sentences for made-up recognizer readings and the recognizers' inputs for
 * made-up ink ([HandwritingDump]), which `cargo test` holds the Rust port to. This test holds the Kotlin engine to
 * them. `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/handwriting, read by lib/engine-rs/core/tests/handwriting_parity.rs; mutation cannot see it.
 */
class HandwritingParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinReadsAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "handwriting")
        if (System.getProperty("parity.record") == "true") record(dir)
        // the made-up data as its generator and the builders make it now: either changed and not recorded fails here
        val made = Made(Random(SEED))
        golden.checkBytes(PINYIN, File(dir, PINYIN).readBytes(), made.data())
        val data = PinyinData.load(ByteBuffer.wrap(File(dir, PINYIN).readBytes()))
        val scripts = scriptsOf(made, data)
        for (name in DUMPS) {
            val expected = File(dir, name).readText()
            // the script back: inputs and the settings between them
            val script = expected.lineSequence().filter { it.startsWith('#') || it.startsWith('@') }.map { if (it[0] == '#') it.substring(1) else it }
            golden.checkScript(name, script.toList(), scripts.getValue(name))
            val actual = StringBuilder().also { HandwritingDump(data).run(script, it) }.toString()
            golden.check(name, expected.lines(), actual.lines())
        }
    }

    private fun record(dir: File) {
        val made = Made(Random(SEED))
        dir.mkdirs()
        File(dir, PINYIN).writeBytes(made.data())
        val data = PinyinData.load(ByteBuffer.wrap(File(dir, PINYIN).readBytes()))
        val scripts = scriptsOf(made, data)
        for (name in DUMPS) File(dir, name).bufferedWriter().use { HandwritingDump(data).run(scripts.getValue(name).asSequence(), it) }
    }

    // after the data: the generator's draws go on from it
    private fun scriptsOf(made: Made, data: PinyinData) =
        mapOf(DECODE to made.decodes(data.vocabulary.size), USER to made.user(data.vocabulary.size), INK to made.ink())

    /**
     * Characters at one to three readings, the likelier not always the first; words of two to nine characters over
     * the frequent ones, a few at a reading their characters lack, some twice at two readings, some with their prefix
     * a word too; characters the model alone has, and some no data has. Readings come with distractors, the meant
     * one mostly first, scores often tied.
     */
    private class Made(private val random: Random) {
        private val syllables = listOf(
            "a", "ai", "an", "ba", "bei", "dan", "de", "gao", "guo", "hang", "hao", "hua", "jia", "ni", "ren", "shan",
            "shi", "tan", "tian", "wo", "xing", "yi", "yin", "zhong",
        ).map(Syllables::id)

        // a few outside the BMP
        private val chars = List(CHARS) { Character.toString(0x4e00 + it) } + List(WIDE) { Character.toString(0x20000 + it) }
        private val modelOnly = List(MODEL_ONLY) { Character.toString(0x5e00 + it) }
        private val foreign = List(FOREIGN) { Character.toString(0x9e00 + it) }
        private val readings = LinkedHashMap<String, List<Int>>()
        val words = ArrayList<Pair<String, IntArray>>()
        private val modelled = ArrayList<String>()

        private val polyWords = ArrayList<Pair<String, List<IntArray>>>()

        private fun frequent() = chars[if (random.nextBoolean()) random.nextInt(FREQUENT) else random.nextInt(chars.size)]

        // two to three characters, one a polyphone: the text and two readings that differ there, each walkable
        private fun polyphoneWord(): Triple<String, IntArray, IntArray> {
            val polyphones = readings.filter { it.value.size > 1 }.keys.toList()
            val cs = List(2 + random.nextInt(2)) { frequent() }.toMutableList()
            val at = random.nextInt(cs.size)
            cs[at] = polyphones.random(random)
            val a = IntArray(cs.size) { readings.getValue(cs[it])[0] }
            val b = a.copyOf().also { it[at] = readings.getValue(cs[at])[1] }
            return Triple(cs.joinToString(""), a, b)
        }

        private fun char(b: PinyinDataBuilder, c: String) {
            val r = random.nextInt(20)
            val n = if (r < 14) 1 else if (r < 19) 2 else 3
            readings[c] = syllables.shuffled(random).take(n)
            if (random.nextInt(10) != 0) b.unigram(c, -(1 + random.nextInt(32) * 0.125f), -(random.nextInt(8) * 0.125f)).also { modelled += c }
            // the likeliest reading not always the first by id
            readings.getValue(c).forEach { s -> b.entry(c, intArrayOf(s), weight = listOf(0f, 0f, -1f, -0.5f, 0.5f).random(random)) }
        }

        fun data(): ByteArray {
            val b = PinyinDataBuilder().unigram("<unk>", -7f, 0f)
            for (c in chars) char(b, c)
            modelOnly.forEach { b.unigram(it, -5f, 0f) }
            val entries = HashSet<String>()
            fun add(text: String, reading: IntArray) {
                if (!entries.add(text + reading.contentToString())) return
                if (text !in modelled && random.nextInt(7) != 0) b.unigram(text, -(2 + random.nextInt(40) * 0.125f), -(random.nextInt(8) * 0.125f)).also { modelled += text }
                b.entry(text, reading, weight = listOf(0f, 0f, -0.5f, 0.25f).random(random))
                words += text to reading
            }
            repeat(WORD_COUNT) {
                val n = listOf(2, 2, 2, 2, 3, 3, 3, 4, 4, 5, 6, 8, 9).random(random)
                val cs = List(n) { frequent() }
                fun reading() = IntArray(n) { i -> if (random.nextInt(15) == 0) syllables.random(random) else readings.getValue(cs[i]).let { if (random.nextInt(4) == 0) it.random(random) else it[0] } }
                val text = cs.joinToString("")
                val r = reading()
                add(text, r)
                if (random.nextInt(10) == 0) add(text, reading())
                if (n > 2 && random.nextInt(4) == 0) add(text.dropLast(cs.last().length), r.copyOf(n - 1))
            }
            // words at two readings their characters both have: which one a sentence takes is the reading's weight's
            repeat(POLY_WORDS) {
                val (text, a, b2) = polyphoneWord()
                add(text, a)
                add(text, b2)
                polyWords += text to listOf(a, b2)
            }
            val pairs = LinkedHashSet<Pair<String, String>>()
            repeat(BIGRAMS) { pairs += modelled.random(random) to modelled.random(random) }
            pairs.forEach { (p, w) -> b.bigram(p, w, -(random.nextInt(24) * 0.125f), -(random.nextInt(8) * 0.125f)) }
            val triples = LinkedHashSet<Triple<String, String, String>>()
            repeat(TRIGRAMS) { pairs.random(random).let { (p2, p) -> triples += Triple(p2, p, modelled.random(random)) } }
            triples.forEach { (p2, p, w) -> b.trigram(p2, p, w, -(random.nextInt(16) * 0.125f)) }
            return b.build().toByteArray()
        }

        private fun codePoints(text: String) = text.codePoints().toArray().map { Character.toString(it) }

        private fun distractor(): String {
            val r = random.nextInt(20)
            return when {
                r < 14 -> frequent()
                r < 16 -> foreign.random(random)
                r < 18 -> modelOnly.random(random)
                else -> chars[CHARS + random.nextInt(WIDE)]
            }
        }

        private fun score(s: Double) = s.toString().also { check(it.toDouble() == s) }

        /** One written character's readings: [truth] among distractors, mostly first, scores falling, often tied. */
        fun position(truth: String?, count: Int = 1 + random.nextInt(15)): String {
            val texts = LinkedHashSet<String>()
            while (texts.size < count - (if (truth != null) 1 else 0)) distractor().let { if (it != truth) texts += it }
            val list = texts.toMutableList()
            if (truth != null) list.add(if (random.nextInt(10) < 6) 0 else random.nextInt(list.size + 1), truth)
            var s = -(random.nextInt(20) * 0.05)
            return list.joinToString(",") { t ->
                "$t/${score(s)}".also {
                    s -= when (random.nextInt(4)) {
                        0 -> 0.0
                        1 -> 0.25
                        else -> random.nextDouble() * 2
                    }
                }
            }
        }

        fun sentence(): List<String> = List(1 + random.nextInt(4)) { words.random(random).first }.flatMap(::codePoints)

        private fun context(size: Int) = if (random.nextBoolean()) "" else "\t${random.nextInt(-1, size)},${random.nextInt(-1, size)}"

        /** Every character of a sentence written in turn, the last rewritten, taken back, one in the middle changed, all again, in another context. */
        fun writing(out: MutableList<String>, chars: List<String>, ctx: String, size: Int) {
            for (i in chars.indices) {
                out += ((0 until i).map { "=$it" } + position(chars[i])).joinToString(" ") + ctx
                if (random.nextInt(4) == 0) out += ((0 until i).map { "=$it" } + position(chars[i])).joinToString(" ") + ctx
            }
            val n = chars.size
            if (n > 1) out += (0 until n - 1).joinToString(" ") { "=$it" } + ctx
            if (n > 2) {
                val m = random.nextInt(n - 1)
                out += (0 until n - 1).joinToString(" ") { if (it == m) position(chars[it]) else "=$it" } + ctx
            }
            out += (0 until maxOf(1, n - 1)).joinToString(" ") { "=$it" } + ctx
            out += (0 until maxOf(1, n - 1)).joinToString(" ") { "=$it" } + context(size).ifEmpty { "\t-1,0" }
        }

        fun decodes(size: Int): List<String> {
            val out = ArrayList<String>()
            repeat(60) { out += sentence().joinToString(" ") { position(it) } + context(size) }
            repeat(14) { writing(out, sentence(), context(size), size) }
            // long ones past a word's longest, kept from the middle
            repeat(4) { writing(out, sentence() + sentence() + sentence(), context(size), size) }
            out += listOf("_", "_ _", position(null))
            for (setting in listOf("@ink 0", "@ink 2.5", "@alternatives 1", "@alternatives 3", "@beam 1", "@beam 2", "@new")) {
                out += setting
                repeat(8) { out += sentence().joinToString(" ") { position(it) } + context(size) }
                writing(out, sentence(), context(size), size)
            }
            out += listOf("@ink 1.0", "@alternatives 12", "@beam 16")
            // held characters: some readings, and whole positions held, between and at the ends
            val held = List(30) { frequent() }.distinct()
            out += "@held ${held.joinToString(",")}"
            repeat(25) {
                val s = sentence()
                out += s.joinToString(" ") { if (random.nextInt(4) == 0) held.shuffled(random).take(1 + random.nextInt(3)).joinToString(",") { t -> "$t/-0.5" } else position(it) } + context(size)
            }
            repeat(4) { writing(out, sentence().map { if (random.nextInt(3) == 0) held.random(random) else it }, context(size), size) }
            out += held.take(2).joinToString(" ") { "$it/0.0" }
            out += "@held -"
            for (c in chars.shuffled(random).take(40) + modelOnly.take(3) + foreign.take(3)) out += "?$c"
            return out
        }

        fun user(size: Int): List<String> {
            val out = ArrayList<String>()
            val polyphones = readings.filter { it.value.size > 1 }.keys.toList()
            val multi = words.filter { it.first.length > 1 }
            val dictionary = words.map { (t, r) -> t + r.contentToString() }.toHashSet()
            // the meant reading mostly within the first few
            fun near(c: String) = position(c, 1 + random.nextInt(6))
            fun written(texts: List<String>) = (texts + sentence().take(2)).shuffled(random).flatMap(::codePoints).joinToString(" ") { near(it) }
            // the dictionary's words read the user's way, or counted; a polyphone alone at the user's reading
            out += "@user on"
            for (c in polyphones.shuffled(random).take(12)) out += listOf("?$c", "@reading $c ${readings.getValue(c).last()}", "?$c")
            for ((t, rs) in polyWords.take(20)) out += "@reading $t ${rs[random.nextInt(2)].joinToString("'")}"
            repeat(15) { multi.random(random).let { (t, r) -> out += "@reading $t ${(if (random.nextBoolean()) r else IntArray(r.size) { syllables.random(random) }).joinToString("'")}" } }
            repeat(10) { out += "@count ${multi.random(random).first} ${random.nextInt(0, 6)}.5" }
            repeat(30) { out += written(polyWords.take(24).shuffled(random).take(1 + random.nextInt(2)).map { it.first }) + context(size) }
            repeat(15) { out += sentence().joinToString(" ") { position(it) } + context(size) }
            // the user's own: new texts, flagged every way
            val own = ArrayList<String>()
            repeat(24) { i ->
                val n = 2 + random.nextInt(4)
                val cs = List(n) { frequent() }
                val text = cs.joinToString("")
                val reading = cs.map { readings.getValue(it).random(random) }
                val flags = listOf("r", "-", "rb", "s", "rs", "m", "mr", "r", "-", "mr", "r", "m")[i % 12]
                out += "@user $text ${reading.joinToString("'")} ${random.nextInt(0, 4)}.${if (random.nextBoolean()) 5 else 0} $flags"
                own += text
            }
            // twice at two readings, the user's or merged: the more typed of their readings wins, whichever is found first
            repeat(15) { i ->
                val (t, a, b) = polyphoneWord()
                val counts = listOf("1.5", "3.5", "0.0").shuffled(random)
                val (fa, fb) = listOf("r" to "r", "mr" to "mr", "r" to "-", "mr" to "m", "r" to "mr")[i % 5]
                out += "@user $t ${a.joinToString("'")} ${counts[0]} $fa"
                out += "@user $t ${b.joinToString("'")} ${counts[1]} $fb"
                own += t
            }
            // a dictionary word's text at another reading its characters have: the user's while their choice
            val others = multi.filter { (t, r) ->
                t.length == t.codePointCount(0, t.length) && t.indices.all { r[it] in readings.getValue(t[it].toString()) } &&
                    t.indices.any { readings.getValue(t[it].toString()).size > 1 }
            }.shuffled(random).take(20)
            others.forEachIndexed { i, (t, r) ->
                val at = t.indices.first { readings.getValue(t[it].toString()).size > 1 }
                val other = r.copyOf().also { it[at] = readings.getValue(t[at].toString()).first { s -> s != r[at] } }
                if (t + other.contentToString() !in dictionary) {
                    out += "@user $t ${other.joinToString("'")} ${random.nextInt(0, 3)}.5 ${listOf("r", "m", "mr", "-", "rs")[i % 5]}"
                    own += t
                }
            }
            fun ownSentence() = (List(1 + random.nextInt(2)) { own.random(random) } + sentence().take(2)).shuffled(random).flatMap(::codePoints)
            repeat(40) { out += written(List(1 + random.nextInt(2)) { own.random(random) }) + context(size) }
            repeat(20) { out += ownSentence().joinToString(" ") { position(it) } + context(size) }
            repeat(6) { writing(out, ownSentence(), context(size), size) }
            // blocks, of characters, the user's words and the dictionary's: the search kept still finds them, until forgotten
            repeat(9) { i ->
                val w = multi.random(random).first
                val s = (ownSentence() + codePoints(w)).shuffled(random)
                out += s.joinToString(" ") { near(it) }
                out += "@block ${listOf(s.random(random), own.random(random), w)[i % 3]}"
                out += s.indices.joinToString(" ") { "=$it" }
                out += "@forget"
                out += s.indices.joinToString(" ") { "=$it" }
                out += "?${s[0]}"
            }
            out += "@block -"
            blockedPositions(out, multi, ::near)
            // coarse words, the user's (merged too) among them; counted ones are the user's
            out += "@coarse ${(multi.shuffled(random).take(30).map { it.first } + own.shuffled(random).take(12) + chars.take(20)).distinct().joinToString(",")}"
            repeat(25) { out += ownSentence().joinToString(" ") { position(it) } + context(size) }
            out += "@user off"
            repeat(15) { out += ownSentence().joinToString(" ") { position(it) } + context(size) }
            out += "@coarse -"
            out += "@user on"
            out += "@user -"
            repeat(10) { out += ownSentence().joinToString(" ") { position(it) } + context(size) }
            return out
        }

        private fun blockedPositions(out: MutableList<String>, multi: List<Pair<String, IntArray>>, near: (String) -> String) {
            // every reading of a position blocked: its best still stands, alone and in words
            val narrow = multi.filter { it.first.length == it.first.codePointCount(0, it.first.length) }
            repeat(8) {
                val w = narrow.random(random).first
                val at = random.nextInt(w.length)
                val all = listOf(w[at].toString()) + List(2) { frequent() }.filter { it != w[at].toString() }.distinct()
                out += w.indices.joinToString(" ") { k -> if (k == at) all.withIndex().joinToString(",") { (j, c) -> "$c/-$j.0" } else near(w[k].toString()) }
                out += "@forget"
                all.forEach { out += "@block $it" }
                out += w.indices.joinToString(" ") { "=$it" }
                out += "@forget"
                out += w.indices.joinToString(" ") { "=$it" }
                out += "@block -"
            }
            // a dictionary word blocked, written alone
            val walkable = narrow.filter { (t, r) -> t.indices.all { r[it] in readings.getValue(t[it].toString()) } }
            repeat(8) {
                val w = walkable.random(random).first
                out += w.indices.joinToString(" ") { k -> position(w[k].toString(), 1 + random.nextInt(3)) }
                out += "@block $w"
                out += "@forget"
                out += w.indices.joinToString(" ") { "=$it" }
                out += "@block -"
            }
        }

        private fun f(v: Float) = v.toString().also { check(it.toFloat() == v) }

        private fun stroke(points: Int, scale: Float, offset: Float): String =
            List(points) { "${f(offset + random.nextFloat() * scale)},${f(offset + random.nextFloat() * scale)}" }.joinToString(",")

        fun ink(): List<String> {
            val out = ArrayList<String>()
            repeat(150) {
                val scale = listOf(400f, 400f, 60f, 3f, 20000f).random(random)
                val offset = listOf(0f, 0f, -150f, 1e6f).random(random)
                out += "~ink " + List(1 + random.nextInt(10)) { stroke(1 + random.nextInt(30), scale, offset) }.joinToString(";")
            }
            // a point, a dot twice, straight lines, a stroke of nothing among others, ink that is none
            out += listOf(
                "~ink 5,5", "~ink 5,5,5,5", "~ink 3.5,7;3.5,7", "~ink 0,0,100,0", "~ink 0,0,0,250.5", "~ink 1,1,2,2,3,3", "~ink 10,10,20,20;;30,5",
                "~ink 0,0,1e-4,0", "~ink 1,2,3", "~ink ;", "~ink 1,2;3", "~ink 7,7,7,7,7,7,8,8",
            )
            repeat(40) {
                val (w, h) = (3 + random.nextInt(18)) to (3 + random.nextInt(18))
                val density = listOf(2, 3, 5).random(random)
                out += "~thin $w $h ${String(CharArray(w * h) { if (random.nextInt(density) != 0) '1' else '0' })}"
            }
            for ((size, o) in listOf(16 to 8, 12 to 4, 20 to 5, 8 to 8, 16 to 8)) {
                repeat(3) { out += "~planes $size $o ${String(CharArray(size * size) { if (random.nextInt(3) == 0) '1' else '0' })}" }
            }
            out += "~planes 8 4 ${"0".repeat(64)}"
            for (step in listOf(0.04, 0.5, 1.0, 3.0)) {
                repeat(8) { out += "~resample $step ${stroke(1 + random.nextInt(12), listOf(1f, 10f, 100f).random(random), 0f)}" }
            }
            out += listOf("~resample 0.04", "~resample 0.04 1,1", "~resample 0.04 1,1,1,1", "~resample 0.5 0,0,1,1,1,1,2,2", "~resample 0.04 0,0,1e-7,0", "~resample 0.25 0,0,0,0,1,0")
            fun d() = listOf(
                (random.nextFloat() - 0.5f).toDouble(), (random.nextFloat() * 1000 - 500).toDouble(), random.nextGaussian(), 0.0, -0.0, 1.0, -1.0,
                1e-310, 1e300, -1e300, 2.0, 0.5, 1e-20, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, (random.nextInt(-8, 9) * 0.125),
            ).let { if (random.nextInt(3) == 0) it.random(random) else it[random.nextInt(3)] }
            repeat(400) { out += "~atan2 ${d()} ${d()}" }
            repeat(300) { out += "~hypot ${d()} ${d()}" }
            return out
        }

        private fun Random.nextGaussian() = (nextDouble() + nextDouble() + nextDouble() - 1.5) * 4
    }

    private companion object {
        const val SEED = 20261202
        const val CHARS = 600
        const val WIDE = 6
        const val MODEL_ONLY = 6
        const val FOREIGN = 10
        const val FREQUENT = 120
        const val WORD_COUNT = 1500
        const val POLY_WORDS = 40
        const val BIGRAMS = 2500
        const val TRIGRAMS = 800

        const val PINYIN = "pinyin.data"
        const val DECODE = "decode.tsv"
        const val USER = "user.tsv"
        const val INK = "ink.tsv"
        val DUMPS = listOf(DECODE, USER, INK)
    }
}
