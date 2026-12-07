/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.english.EnglishData
import org.fcitx.fcitx5.android.engine.english.EnglishDataBuilder
import org.fcitx.fcitx5.android.engine.english.EnglishText
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.pinyin.KeyBoxes
import org.fcitx.fcitx5.android.engine.pinyin.KeyNeighbours
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's English golden files (lib/engine-rs/parity/english): a small made-up `english.data` and the
 * Kotlin engine's suggestions, nine-key words and glides over it, which `cargo test` holds the Rust engine to. This
 * test holds the Kotlin engine to them, so a change to either fails here or there. `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/english, read by lib/engine-rs/core/tests/english_parity.rs; mutation cannot see it.
 */
class EnglishParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinReadsEnglishAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "english")
        if (System.getProperty("parity.record") == "true") record(dir)
        // the made-up data as its generator and the builders make it now: either changed and not recorded fails here
        val made = Made(Random(SEED))
        golden.checkBytes(DATA, File(dir, DATA).readBytes(), made.data())
        val data = EnglishData.load(ByteBuffer.wrap(File(dir, DATA).readBytes()))
        for (name in DUMPS) {
            val expected = File(dir, name).readText()
            // the script back: inputs and the settings between them
            val inputs = expected.lineSequence().filter { it.startsWith('#') || it.startsWith('@') }.map { if (it[0] == '#') it.substring(1) else it }
            golden.checkScript(name, inputs.toList(), scriptOf(made, name))
            val actual = StringBuilder().also { EnglishDump.run(data, inputs, it) }.toString()
            golden.check(name, expected.lines(), actual.lines())
        }
    }

    private fun record(dir: File) {
        val made = Made(Random(SEED))
        dir.mkdirs()
        File(dir, DATA).writeBytes(made.data())
        val data = EnglishData.load(ByteBuffer.wrap(File(dir, DATA).readBytes()))
        for (name in DUMPS) {
            val script = scriptOf(made, name)
            File(dir, name).bufferedWriter().use { EnglishDump.run(data, script.asSequence(), it) }
        }
    }

    // after the data, in DUMPS' order: the generator's draws go on from one to the next
    private fun scriptOf(made: Made, name: String): List<String> = when (name) {
        NINE -> made.nineKeys()
        GLIDE -> made.glides()
        else -> made.typed()
    }

    /** Words with every part reading looks at: capitals, apostrophes, words alike but for them, misspellings, non-ASCII, n-grams of each order. */
    private class Made(private val random: Random) {
        val words = ArrayList<String>()
        private val taps = java.util.Random(SEED.toLong())

        fun data(): ByteArray {
            val curated = CURATED.split(' ')
            val made = LinkedHashSet(curated)
            while (made.size < curated.size + WORDS) made += madeUp()
            // commonest first, as english-lm writes them; a few share a score, which the word's id breaks
            val probs = made.associateWith { -(1 + random.nextInt(60) / 10f) }
            words += made.sortedByDescending { probs.getValue(it) }
            val b = EnglishDataBuilder().unigram(EnglishDataBuilder.UNKNOWN, -7f, 0f).unigram(EnglishText.START, -99f, -0.5f)
            words.forEach { b.unigram(it, probs.getValue(it), -(random.nextFloat() * 1.5f)) }
            val heads = listOf(EnglishText.START) + words
            val bigrams = LinkedHashSet<Pair<String, String>>()
            repeat(BIGRAMS) { bigrams += heads[random.nextInt(minOf(heads.size, 120))] to words.random(random) }
            bigrams.forEach { (p, w) -> b.bigram(p, w, -(random.nextFloat() * 4), -(random.nextFloat() * 1.5f)) }
            val trigrams = LinkedHashSet<Triple<String, String, String>>()
            repeat(TRIGRAMS) { bigrams.random(random).let { (p2, p) -> trigrams += Triple(p2, p, words.random(random)) } }
            trigrams.forEach { (p2, p, w) -> b.trigram(p2, p, w, -(random.nextFloat() * 3)) }
            return b.build().toByteArray()
        }

        // letters as often as English has them, so words share their starts
        private fun madeUp(): String {
            val n = 1 + random.nextInt(9) + random.nextInt(4)
            val word = String(CharArray(n) { LETTERS[random.nextInt(LETTERS.length)] })
            return when (random.nextInt(12)) {
                0 -> word.replaceFirstChar(Char::uppercaseChar)
                1 -> if (n > 2) word.substring(0, n - 1) + "'" + word.last() else word
                else -> word
            }
        }

        /** Every key of some words and slips of others, with text before, taps and asks, under each setting the typed keys take. */
        fun typed(): List<String> {
            val out = ArrayList<String>()
            for (keys in RULES.split(' ')) out += listOf("$keys\t\t\tc", "$keys\t${BEFORE.random(random)}\t\tc n p2")
            out += prefixes(60)
            out += slipped(200)
            out += tapped(150)
            for (setting in TYPED_SETTINGS) {
                out += "@$setting"
                out += slipped(40)
                out += tapped(25)
            }
            out += listOf("@limit 10", "@exact off", "@costs -", "a".repeat(30), "\t\t\tp5 p0", "x\tThe \t\tc n p1")
            return out
        }

        private fun prefixes(n: Int): List<String> = List(n) { words.random(random) }.flatMap { w ->
            (1..w.length).map { k -> line(w.substring(0, k), asks = k == w.length) }
        }

        private fun slipped(n: Int): List<String> = List(n) { line(slip(words.random(random)), asks = true) }

        private fun tapped(n: Int): List<String> = List(n) {
            val w = slip(words.random(random))
            line(w, asks = random.nextBoolean(), touches = w.map { c -> if (c == '\'' || random.nextInt(8) == 0) "-" else tap(QWERTY, c.lowercaseChar()) })
        }

        private fun line(keys: String, asks: Boolean, touches: List<String>? = null): String {
            val ask = if (!asks) "" else listOf("c", "n", "p${random.nextInt(12)}", "c p3").random(random)
            return listOf(keys, before(), touches?.joinToString(" ").orEmpty(), ask).joinToString("\t").trimEnd('\t')
        }

        private fun before(): String = when (random.nextInt(6)) {
            0 -> ""
            1 -> BEFORE.random(random)
            2 -> "${words.random(random)} "
            3 -> "${words.random(random)} ${words.random(random)} "
            4 -> "Well. ${words.random(random)}, "
            else -> "${words.random(random)} ${words.random(random)}"
        }

        // a key beside, left out, doubled or swapped, as EnglishRun slips them
        private fun slip(word: String): String {
            if (word.length < 2 || random.nextInt(4) == 0) return word
            val i = random.nextInt(word.length)
            val c = word[i]
            val beside = KeyNeighbours.of(c.lowercaseChar()).ifEmpty { c.toString() }.let { it[random.nextInt(it.length)] }
            return when (random.nextInt(4)) {
                0 -> word.substring(0, i) + beside + word.substring(i + 1)
                1 -> word.removeRange(i, i + 1)
                2 -> word.substring(0, i + 1) + c + word.substring(i + 1)
                else -> if (i + 1 < word.length) word.substring(0, i) + word[i + 1] + c + word.substring(i + 2) else word + beside
            }
        }

        // a tap aimed at [c]'s key, at times on a neighbour's side of it, as a Touch's text
        private fun tap(board: Board, c: Char): String {
            val box = board.keys[c] ?: return "-"
            val x = box.cx + (taps.nextGaussian() * 0.35).toFloat() * KEY_W
            val y = box.cy + (taps.nextGaussian() * 0.35).toFloat() * KEY_W
            return checkNotNull(board.boxes.touch(c, x, y)).text()
        }

        /** The words as digits, a letter kept here and there, with taps, on two keyboards. */
        fun nineKeys(): List<String> {
            val out = ArrayList<String>()
            for (keys in listOf("nine", "nine:$CUSTOM_NINE")) {
                val letters = if (keys == "nine") NineKeyLetters.STANDARD else NineKeyLetters.of(CUSTOM_NINE.split(','))
                out += "@keys $keys"
                for (setting in NINE_SETTINGS) {
                    out += "@$setting"
                    out += List(40) { digits(words.random(random), letters) }.flatMap { (input, touches) ->
                        (1..input.length).map { k -> listOf(input.substring(0, k), before(), touches?.take(k)?.joinToString(" ").orEmpty()).joinToString("\t").trimEnd('\t') }
                    }
                }
            }
            return out
        }

        private fun digits(word: String, letters: NineKeyLetters): Pair<String, List<String>?> {
            val keyOf = { c: Char -> ('2'..'9').firstOrNull { c.lowercaseChar() in letters.letters(it) } }
            val input = word.map { c -> if (c == '\'' || random.nextInt(10) == 0) c else keyOf(c) ?: c }.joinToString("")
            if (random.nextInt(3) == 0) return input to null
            return input to input.map { d -> if (d in '2'..'9') tap(NINE_BOARD, d) else "-" }
        }

        /** Paths through the words' keys, wobbled, on QWERTY and the nine keys, under each weight setting. */
        fun glides(): List<String> {
            val out = ArrayList<String>()
            for ((glide, layout) in listOf("qwerty" to GlideLayout.QWERTY, "nine" to GlideLayout.nineKeys())) {
                out += "@glide $glide"
                for (setting in GLIDE_SETTINGS) {
                    out += "@$setting"
                    out += List(60) { "~" + path(words.random(random), layout).joinToString(",") + "\t" + before() }
                }
            }
            out += listOf("~", "~1.5,0.7", "~1.5,0.7,1.6", "~1.5,0.7,1.5,0.7", "@limit 0", "~1.5,0.7,4.5,0.7")
            return out
        }

        private fun path(word: String, layout: GlideLayout): List<Float> {
            val corners = word.lowercase().filter { it in layout }.map { c -> layout.centre(c).let { (x, y) -> x + wobble() to y + wobble() } }
            if (corners.isEmpty()) return listOf(0.5f, 0.7f)
            val out = arrayListOf(corners[0].first, corners[0].second)
            for ((a, b) in corners.zipWithNext()) {
                for (k in 1..PATH_STEPS) {
                    out += a.first + (b.first - a.first) * k / PATH_STEPS + wobble() / 8
                    out += a.second + (b.second - a.second) * k / PATH_STEPS + wobble() / 8
                }
            }
            return out
        }

        private fun wobble() = (taps.nextGaussian() * 0.25).toFloat()
    }

    private companion object {
        const val SEED = 20261202
        const val DATA = "fixture.data"
        const val NINE = "nine-keys.tsv"
        const val GLIDE = "glide.tsv"
        val DUMPS = listOf("typed.tsv", NINE, GLIDE)

        const val WORDS = 1400
        const val BIGRAMS = 1500
        const val TRIGRAMS = 600
        const val PATH_STEPS = 6
        const val KEY_W = 40f
        const val KEY_H = 56f

        const val LETTERS = "eeeeeeettttaaaooooiinnnsssshhrrrdddllcuummwffggyppbbvkjxqz"

        // the rules' own words: apostrophes and their look-alikes, capitals, doubled letters, misspellings the data has
        const val CURATED = "the I I'm I'll I'd ill id it it's its is in do don't done London US us well we'll were we're we " +
            "wed we'd hell he'll hello help held he her here see seen sea software soft so receive recieve definitely " +
            "definately then them there their they they're o'clock McDonald NASA café naïve apple letter too tool good " +
            "home gone goods hood Hood lets let's shed she'd shell she'll can't won't wont Will will Polish polish"

        // keys the corrections' rules decide: respellings, slips, names, look-alikes, a word's start
        const val RULES = "teh recieve RECIEVE dont Dont im ill Ill wont cant hel softwae londn Londn nasa its were lets i i'm " +
            "id well wel Hellp definately cafe naive whe ther thier shel sh'ell mcdonald us Us polihs Wil"

        val BEFORE = listOf("I fed ", "Hello ", "The cat ", "so ", "Done. ", "Mr. ", "call 911 ", "we're ", "it’s ", "(see ")

        val TYPED_SETTINGS = listOf(
            "exact on", "limit 3", "limit 1", "limit 30", "exact off", "legal -2", "legal 0", "correction 1.5", "start off",
            "costs completeFrom=1,completeLimit=2,complete=0.5", "costs limit=2,near=0.5,far=2.5,repeated=0.5", "costs -", "start on", "limit 10",
        )

        val NINE_SETTINGS = listOf("exact on", "limit 4", "limit 12", "exact off", "limit 10")

        val GLIDE_SETTINGS = listOf("limit 10", "weights near=1.4,ends=1.5", "limit 3", "weights shape=2,corner=0.5,turn=0.6", "weights -")

        const val CUSTOM_NINE = "ab,cde,fgh,ijk,lmn,opqr,stu,vwxyz"

        class Board(val keys: Map<Char, KeyBoxes.Box>) {
            val boxes = KeyBoxes(keys)
        }

        private fun rows(vararg rows: Triple<String, Float, Float>): Board = Board(
            buildMap {
                rows.forEachIndexed { r, (chars, offset, width) ->
                    chars.forEachIndexed { i, c ->
                        val left = (offset + i * width) * KEY_W
                        put(c, KeyBoxes.Box(left, r * KEY_H, left + width * KEY_W, (r + 1) * KEY_H))
                    }
                }
            },
        )

        val QWERTY = rows(Triple("qwertyuiop", 0f, 1f), Triple("asdfghjkl", 0.5f, 1f), Triple("zxcvbnm", 1.5f, 1f))
        val NINE_BOARD = rows(Triple("123", 1.6f, 2.2f), Triple("456", 1.6f, 2.2f), Triple("789", 1.6f, 2.2f))
    }
}
