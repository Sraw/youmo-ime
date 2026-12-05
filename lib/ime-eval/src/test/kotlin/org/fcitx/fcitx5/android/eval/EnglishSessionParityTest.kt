/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.english.EnglishData
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.pinyin.KeyBoxes
import org.fcitx.fcitx5.android.engine.pinyin.KeyNeighbours
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's English session golden files (lib/engine-rs/parity/english-session): scripts over the made-up
 * `english.data` of parity/english and the Kotlin session's every snapshot and answer, which `cargo test` holds the
 * Rust session to. This test holds the Kotlin session to them. `-Pparity.record=true` writes them anew.
 */
class EnglishSessionParityTest {

    @Test
    fun kotlinEnglishSessionsAnswerAsTheGoldenFilesSay() {
        val root = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(root, "english-session")
        val data = EnglishData.load(ByteBuffer.wrap(File(root, "english/fixture.data").readBytes()))
        if (System.getProperty("parity.record") == "true") record(dir, data)
        for (name in SCRIPTS) {
            val expected = File(dir, name).readText()
            // the script back: settings, questions and actions
            val script = expected.lineSequence().filter { it.isNotEmpty() && it[0] in "@?>" }.map { if (it[0] == '>') it.substring(1) else it }
            val actual = StringBuilder().also { EnglishSessionDump.run(data, script, it) }.toString()
            // the first line that differs, not the whole file
            val (e, a) = expected.lines() to actual.lines()
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("$name line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    private fun record(dir: File, data: EnglishData) {
        dir.mkdirs()
        val made = Made(data, Random(SEED))
        for (name in SCRIPTS) {
            val script = when (name) {
                CURATED -> made.curated()
                TYPING -> made.typing()
                NINE -> made.nineKeys()
                GLIDE -> made.glides()
                else -> made.learning()
            }
            File(dir, name).bufferedWriter().use { EnglishSessionDump.run(data, script.asSequence(), it) }
        }
    }

    /** Scripts over the fixture's words, its look-alikes and misspellings, with every key, pick and learning act. */
    private class Made(data: EnglishData, private val random: Random) {
        private val taps = java.util.Random(SEED.toLong())
        private val words: List<String> = (0 until data.vocabulary.size).map(data::word).filter { w -> w.isNotEmpty() && w[0] != '<' && w.all { it.isLetter() || it == '\'' } }
        private val asciiWords = words.filter { w -> w.all { it in 'a'..'z' || it in 'A'..'Z' || it == '\'' } }
        private val out = ArrayList<String>()

        private fun word() = if (random.nextInt(4) == 0) RULES.random(random) else asciiWords.random(random)

        private fun add(vararg lines: String) { out += lines }

        private fun take(): List<String> = ArrayList(out).also { out.clear() }

        // a key; a space or a control as its escape, so no line ends in white space
        private fun key(c: Char, touch: String? = null, caps: Boolean = false) {
            val t = if (c <= ' ') "\\u%04x".format(c.code) else c.toString()
            add(if (touch == null && !caps) "key\t$t" else "key\t$t\t0\t-\t${touch ?: "-"}\t${if (caps) 1 else 0}")
        }

        private fun type(text: String) = text.forEach { key(it) }

        // shifted first, all capitals, or as written; at times each tap placed
        private fun typeWord(w: String, slip: Boolean = random.nextInt(3) == 0) {
            val typed = if (slip) slip(w) else w
            val caps = random.nextInt(12) == 0
            val shown = when {
                caps -> typed.uppercase()
                random.nextInt(6) == 0 -> typed.replaceFirstChar(Char::uppercaseChar)
                else -> typed
            }
            val placed = random.nextInt(3) == 0
            for (c in shown) key(c, if (placed && c != '\'' && c != '-') tap(QWERTY, c.lowercaseChar()) else null, caps)
        }

        private fun slip(word: String): String {
            if (word.length < 2) return word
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

        private fun tap(board: Board, c: Char): String {
            val box = board.keys[c] ?: return "-"
            val x = box.cx + (taps.nextGaussian() * 0.35).toFloat() * KEY_W
            val y = box.cy + (taps.nextGaussian() * 0.35).toFloat() * KEY_W
            return board.boxes.touch(c, x, y)?.text() ?: "-"
        }

        private fun context() {
            val before = when (random.nextInt(7)) {
                0 -> ""
                1 -> BEFORE.random(random)
                2 -> "${asciiWords.random(random)} "
                3 -> "Well. ${asciiWords.random(random)}, "
                4 -> "${asciiWords.random(random)} ${asciiWords.random(random)}"
                5 -> "x".repeat(70) + " ${asciiWords.random(random)} "
                else -> "mail me@ex"
            }
            val flags = listOf("-", "-", "c", "h", "s", "n", "hs", "y", "x").random(random)
            add("context\t${SessionDump.esc(before)}\t$flags\t-")
        }

        private fun ask() {
            when (random.nextInt(14)) {
                0, 1 -> add("?cand\t0\t20")
                2 -> add("?offers\t${random.nextInt(6)}")
                3 -> add("?reread")
                4 -> add("?props")
                5 -> add("?reads\t${"a'-.1Z ".random(random).let { if (it == ' ') "\\u0020" else it.toString() }}")
                6 -> add("?ends\t${"a'-.?Q".random(random)}")
                7 -> add("?typed\t${listOf("\\u0008", "\\u0008", "hi ", "9", "e\\u0301", "\\ud83d\\ude00", "\\r", "go.").random(random)}")
                8 -> add("?passedon")
                9 -> add("?handback")
                10 -> add("?user\t${asciiWords.random(random)}")
                11 -> add("?words")
                12 -> add("?blocked")
                else -> add("?cand\t3\t4")
            }
        }

        /** One step of a typist: words ended by space or a mark, slips taken back, picks, pages, the cursor. */
        private fun step() {
            when (random.nextInt(40)) {
                in 0..13 -> {
                    typeWord(word())
                    endWord()
                }
                in 14..17 -> repeat(1 + random.nextInt(3)) { add("bs") }
                18, 19 -> key(" .,!?;:)]}\"'(/@-1".random(random))
                20 -> {
                    add("next")
                    if (random.nextBoolean()) add("prev")
                    add("select\t${random.nextInt(5)}")
                }
                21 -> { add("cursor\t${random.nextInt(5)}"); key("aeiost'".random(random)) }
                22 -> context()
                23 -> add(listOf("reset", "drop", "step\t1", "lookup", "pin\t0", "stroke\ta", "ink\t0", "shown\t1", "syllable\t0\t1", "letter\ta\t0\t0").random(random))
                24 -> add("forget\t${random.nextInt(4)}")
                25 -> add("block\t${random.nextInt(4)}")
                26 -> add("unpin\t${random.nextInt(5)}")
                27 -> add("pick\t${random.nextInt(10)}")
                28 -> { type(word()); key(' '); add("bs"); add("bs") }
                29 -> { key(' '); key(' ') }
                else -> ask()
            }
        }

        private fun endWord() {
            when (random.nextInt(10)) {
                in 0..3 -> key(' ')
                4 -> key(".,!?;:".random(random))
                5 -> add("pick\t${random.nextInt(4)}")
                6 -> add("select\t${random.nextInt(6)}")
                7 -> add("raw")
            }
        }

        private fun walk(sessions: Int, steps: Int, settings: List<List<String>>) {
            repeat(sessions) {
                settings.random(random).forEach { add(it) }
                add("@new")
                if (random.nextInt(3) == 0) context()
                repeat(steps) { step() }
            }
        }

        /** The rules one at a time: corrections and taking them back, the session's own space, addresses, quotes. */
        fun curated(): List<String> {
            add("@new", "?props")
            for (w in RULES) {
                add("reset")
                type(w)
                add("?cand\t0\t20")
                key(' ')
                add("bs", "bs")
                type(" ")
            }
            // the session's space moved by punctuation, a second space a full stop, quotes and brackets
            for (s in listOf("hello .", "hello  ", "hello ,", "hello )", "the \"good\" ", "(see \"good\" ", "it's ' ", "dogs' . ", "so :/", "http: //", "teh, ", "teh. ", "teh! ")) {
                add("context\t\t-\t-")
                type(s)
            }
            // addresses: no space after their dots, no correction of their words
            for (s in listOf("me@qq.cn ", "www.teh.com ", "https://teh.example.org ", "see www. teh ", "mail me@ex. teh")) {
                add("context\t\t-\t-")
                type(s)
                add("?cand\t0\t10")
            }
            // a correction recalled from the context, picked back or passed by
            for (pick in listOf("pick\t0", "select\t0", "pick\t1", "bs")) {
                add("context\t\t-\t-")
                type("teh ")
                add("context\tteh ${"\t"}-\t-")
                add("context\tthe \t-\t-", pick)
            }
            add("context\tthe \tn\t-", "pick\t0")
            // what the app typed, and Backspaces with nothing typed
            for (t in listOf("hi ", "\\u0008", "e\\u0301", "\\ud83d\\ude00", "\\r", "go")) {
                add("context\tso \t-\t-", "?typed\t$t", "bs", "bs")
                type("x ")
            }
            add("reset", "?typed\tteh", "bs", "bs", "bs")
            // capitals: Shift, Caps Lock, names, I
            for (s in listOf("Teh ", "TEH ", "i ", "i'm ", "I' ", "Londn ", "london ", "McDonald ", "nasa ", "NASA ")) {
                add("context\tThe cat \t-\t-")
                type(s)
                add("context\t\t-\t-")
                type(s)
            }
            // pages and picks
            add("context\t\t-\t-")
            type("th")
            add("next", "next", "next", "prev", "select\t2", "select\t9", "pick\t40")
            type("wel")
            add("cursor\t1", "cursor\t-3", "cursor\t9")
            type("e")
            add("cursor\t0", "bs", "cursor\t2", "bs", "raw")
            // learning off, no data, no blocks, a short page
            for (settings in listOf(listOf("@learning\toff"), listOf("@data\toff", "@new"), listOf("@data\ton", "@block\toff", "@page\t2", "@new"), listOf("@user\toff", "@new"))) {
                settings.forEach { add(it) }
                type("teh ")
                add("bs", "?props")
                type("hel")
                add("?offers\t1", "block\t1", "forget\t1")
                key(' ')
            }
            return take()
        }

        fun typing(): List<String> {
            walk(30, 70, TYPING_SETTINGS)
            return take()
        }

        /** Digits for words, a letter pinned here and there, taps, on two keyboards. */
        fun nineKeys(): List<String> {
            for (keys in listOf("nine", "nine:$CUSTOM_NINE")) {
                val letters = if (keys == "nine") NineKeyLetters.STANDARD else NineKeyLetters.of(CUSTOM_NINE.split(','))
                add("@keys\t$keys", "@new", "?props")
                repeat(120) {
                    if (random.nextInt(4) == 0) context()
                    val w = word()
                    for (c in w) {
                        val digit = ('2'..'9').firstOrNull { c.lowercaseChar() in letters.letters(it) }
                        val d = if (digit == null || random.nextInt(12) == 0) c else digit
                        val touch = if (d in '2'..'9' && random.nextBoolean()) tap(NINE_BOARD, d) else "-"
                        add("ninekey\t$d\t${if (c.isUpperCase()) 1 else 0}\t$touch")
                    }
                    if (random.nextInt(3) == 0) add("?props")
                    endDigits()
                }
                add("ninekey\t1\t0\t-", "ninekey\t0\t0\t-", "ninekey\t*\t0\t-")
            }
            add("@keys\tnine", "@phrases\t${SessionDump.esc(PHRASES)}", "@new")
            for (w in listOf("43556", "4", "79", "4663", "2")) {
                w.forEach { add("ninekey\t$it\t0\t-") }
                add("?cand\t0\t20", "?offers\t1", "unpin\t1", "?cand\t0\t20", "select\t0")
            }
            return take()
        }

        private fun endDigits() {
            when (random.nextInt(9)) {
                0, 1 -> key(' ')
                2 -> add("select\t${random.nextInt(4)}")
                3 -> add("pick\t${random.nextInt(4)}")
                4 -> { add("bs"); key(' ') }
                5 -> { add("next", "select\t0") }
                6 -> { key('.'); key(' ') }
                7 -> { add("cursor\t0", "raw") }
                else -> ask()
            }
        }

        private val glideKeys = ('a'..'z').joinToString(";") { c -> GlideLayout.QWERTY.centre(c).let { (x, y) -> "$c:$x,$y" } }

        /** Paths through words' keys, Shift and Caps Lock, picked again, taken back and blocked. */
        fun glides(): List<String> {
            add("@new")
            repeat(150) {
                if (random.nextInt(5) == 0) context()
                if (random.nextInt(4) == 0) typeWord(word(), slip = false)
                val shift = random.nextInt(5) == 0
                val caps = !shift && random.nextInt(10) == 0
                val readings = if (random.nextInt(5) == 0) "\tab|ab|-1.5|a" else ""
                add("glide\t${path(word()).joinToString(",")}\t$glideKeys\t${if (shift) 1 else 0}\t${if (caps) 1 else 0}$readings")
                when (random.nextInt(12)) {
                    0, 1 -> add("bs")
                    2, 3 -> add("pick\t${random.nextInt(4)}")
                    4 -> add("select\t${random.nextInt(4)}")
                    5 -> add("block\t${random.nextInt(3)}")
                    6 -> key(' ')
                    7 -> key(".,!?".random(random))
                    8 -> add("drop", "bs")
                    9 -> add("next", "prev", "pick\t1")
                    else -> ask()
                }
            }
            add("glide\t-", "glide\t0.5,0.7\t$glideKeys\t0\t0", "@data\toff", "@new", "glide\t0.5,0.7\t$glideKeys\t0\t0")
            return take()
        }

        private fun path(word: String): List<Float> {
            val layout = GlideLayout.QWERTY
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

        /** The user's words: learned by typing, added, forgotten, blocked and let go, over days, with undo. */
        fun learning(): List<String> {
            add("@new")
            val own = listOf("zorp", "Blick", "frobnicate", "teh", "wont", "zorpy", "quux's")
            var day = 0L
            repeat(40) {
                when (random.nextInt(10)) {
                    0 -> add("@add\t${own.random(random)}")
                    1 -> add("@restore\t${own.random(random)},${own.random(random)}")
                    2 -> add("@forget\t${own.random(random)}")
                    3 -> add("@blockwords\t${listOf(own.random(random), asciiWords.random(random)).joinToString(",")}")
                    4 -> add("@unblock\t${own.random(random)}")
                    5 -> { day += 1 + random.nextInt(20); add("@at\t${1_765_000_000_000L + day * 86_400_000L}") }
                    6 -> add("@clearblocks")
                    7 -> { add("@learning\t${listOf("on", "off").random(random)}") }
                    8 -> add("@new")
                    else -> add("@coarse\t${listOf(own.random(random), asciiWords.random(random)).joinToString(",")}", "@new")
                }
                repeat(20) {
                    when (random.nextInt(8)) {
                        0, 1 -> { typeWord(own.random(random), slip = false); key(' ') }
                        2 -> { type(own.random(random).take(3)); add("?cand\t0\t20") }
                        else -> step()
                    }
                }
                add("?words", "?blocked")
            }
            return take()
        }
    }

    private companion object {
        const val SEED = 20261202
        const val CURATED = "curated.tsv"
        const val TYPING = "typing.tsv"
        const val NINE = "nine-keys.tsv"
        const val GLIDE = "glide.tsv"
        const val LEARNING = "learning.tsv"
        val SCRIPTS = listOf(CURATED, TYPING, NINE, GLIDE, LEARNING)

        const val PATH_STEPS = 6
        const val KEY_W = 40f
        const val KEY_H = 56f

        val RULES = listOf(
            "teh", "recieve", "RECIEVE", "dont", "Dont", "im", "ill", "Ill", "wont", "cant", "hel", "softwae", "londn", "nasa", "its",
            "were", "lets", "i", "i'm", "id", "well", "wel", "Hellp", "definately", "cafe", "naive", "thier", "shel", "mcdonald", "us",
            "Us", "polihs", "Wil", "well-known", "o'clock", "they're",
        )

        val BEFORE = listOf("I fed ", "Hello ", "The cat ", "so ", "Done. ", "Mr. ", "call 911 ", "we're ", "it’s ", "(see ", "\"", "https:", "www.")

        const val PHRASES = "hello,1=Hello there\nin,2=index\ngood,1=good morning\nrq,1=#\$year-\$month_mm-\$day_dd\na,-1=off\n"

        val TYPING_SETTINGS = listOf(
            listOf(), listOf(), listOf(),
            listOf("@page\t3"), listOf("@page\t5"),
            listOf("@coarse\twell,good,the"), listOf("@coarse\t-"),
            listOf("@phrases\t${SessionDump.esc(PHRASES)}", "@now\t2026,3,4,5,6,7"), listOf("@phrases\t"),
            listOf("@correction\t1.5"), listOf("@correction\t3"),
            listOf("@block\toff"), listOf("@block\ton"),
            listOf("@user\toff"), listOf("@user\ton"),
        )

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
