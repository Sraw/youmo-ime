/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's golden files for the handwriting session (lib/engine-rs/parity/handwriting-session): the Kotlin
 * [HandwritingSessionDump]'s steps over the handwriting goldens' made-up `pinyin.data`, alone and under an InkOver,
 * the recognizer's readings made up, which `cargo test` holds the Rust port to. This test holds the Kotlin engine to
 * them; `-Pparity.record=true` writes them anew.
 */
class HandwritingSessionParityTest {

    @Test
    fun kotlinWritesAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "handwriting-session")
        val data = PinyinData.load(ByteBuffer.wrap(File(parity, PINYIN).readBytes()))
        if (System.getProperty("parity.record") == "true") record(dir, data)
        for (name in DUMPS) {
            val expected = File(dir, "$name.tsv").readText()
            val actual = StringBuilder().also { HandwritingSessionDump.run(data, GlideSessionParityTest.script(expected), it) }.toString()
            val (e, a) = expected.lines() to actual.lines()
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("$name line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    private fun record(dir: File, data: PinyinData) {
        dir.mkdirs()
        for (name in DUMPS) {
            val made = Made(Random(SEED + name.hashCode()), data)
            val lines = if (name == "alone") made.alone() else made.over()
            File(dir, "$name.tsv").bufferedWriter().use { HandwritingSessionDump.run(data, lines.asSequence(), it) }
        }
    }

    /**
     * Sentences of the data's words written a character at a time, the recognizer's readings made up around each
     * (the meant one mostly first, scores often tied, characters no data has among them); pieces rewritten, taken
     * back, read late; then what a user does next, and the settings in turn.
     */
    private class Made(private val random: Random, data: PinyinData) {
        private val spelled = StandInSession.spelled(data)
        private val words = spelled.values.flatten().distinct()
        private val chars = words.map { it.first }.filter { it.codePointCount(0, it.length) == 1 }.distinct()
        private val typable = spelled.keys.filter { it.length <= 8 }
        private val foreign =List(8) { Character.toString(0x9e00 + it) }
        private var piece = 0
        private var lastPiece = -1

        private fun score(s: Double) = s.toString().also { check(it.toDouble() == s) }

        private fun codePoints(text: String) = text.codePoints().toArray().map { Character.toString(it) }

        private fun distractor() = if (random.nextInt(12) == 0) foreign.random(random) else chars.random(random)

        /** A reading of one written character: [truth] among distractors, mostly first, scores falling, often tied. */
        private fun reading(truth: String?): String {
            val texts = LinkedHashSet<String>()
            val count = 1 + random.nextInt(8)
            while (texts.size < count - (if (truth != null) 1 else 0)) distractor().let { if (it != truth) texts += it }
            val list = texts.toMutableList()
            if (truth != null) list.add(if (random.nextInt(10) < 7) 0 else random.nextInt(list.size + 1), truth)
            var s = -(random.nextInt(20) * 0.05)
            return list.joinToString("\t") { t ->
                "${SessionDump.esc(t)}\t${score(s)}".also { s -= listOf(0.0, 0.25, 0.5, 1.5).random(random) }
            }
        }

        private fun sentence(): List<String> = List(1 + random.nextInt(3)) { words.random(random).first }.flatMap(::codePoints)

        /** A sentence written: each character a new piece, some rewritten, a late reading for an ended piece. */
        private fun write(out: MutableList<String>) {
            for (c in sentence()) {
                val p = piece++
                lastPiece = p
                if (random.nextInt(8) == 0) {
                    out += "?hold\t$p\t${reading(c)}"
                    out += "ink\t$p"
                } else {
                    out += "ink\t$p\t${reading(c)}"
                }
                if (random.nextInt(6) == 0) out += "ink\t$p\t${reading(c)}"
            }
            // mostly put in before the next
            if (random.nextInt(5) < 3) out += listOf("pick\t0", "select\t0", "select\t1", "key\t ", "raw").random(random)
        }

        // one draw picks the step: the ranges are its odds, which split up would no longer read as one table
        @Suppress("CyclomaticComplexMethod")
        private fun next(out: MutableList<String>) {
            when (random.nextInt(30)) {
                in 0..3 -> write(out)
                4, 5 -> out += "pick\t0"
                6, 7 -> out += "pick\t${random.nextInt(4)}"
                8 -> out += "select\t${random.nextInt(6)}"
                9 -> out += "bs"
                10 -> out += listOf("next", "prev").random(random)
                // a piece rewritten, emptied (taken back), or one long ended reread
                11 -> if (lastPiece >= 0) out += "ink\t${maxOf(0, lastPiece - random.nextInt(3))}\t${reading(chars.random(random))}"
                12 -> if (lastPiece >= 0) out += "ink\t${maxOf(0, lastPiece - random.nextInt(2))}\t-"
                13 -> out += "ink\t${maxOf(0, piece - 10 - random.nextInt(10))}\t${reading(chars.random(random))}"
                14 -> out += listOf("forget\t0", "forget\t1", "block\t0", "block\t1", "block\t0", "pin\t0", "unpin\t0").random(random)
                15 -> out += "raw"
                16 -> out += "key\t${listOf(" ", ",", "。", "a", "1").random(random).let(SessionDump::esc)}"
                17 -> out += "context\t${SessionDump.esc(sentence().joinToString(""))}\t${listOf("-", "h", "hs", "hc", "hn").random(random)}\t-"
                // the field's text with its last characters deleted, as the host tells it
                18, 19 -> out += "field\t${random.nextInt(4)}\t${listOf("-", "y", "s").random(random)}"
                20 -> out += listOf("reset", "drop", "cursor\t1", "lookup").random(random)
                21 -> out += "@undo"
                22 -> words.random(random).let { (w, p) -> out += "@unblock\t${SessionDump.esc(w)}\t${p.replace(' ', '\'')}" }
                23 -> out += "@at\t${1_765_000_000_000L + random.nextInt(1000) * 3_600_000L}"
                24 -> out += listOf("?cand\t0\t8", "?cand\t2\t3", "?offers\t0", "?offers\t1", "?why\t0", "?why\t1", "?reading\t0").random(random)
                25 -> out += listOf("?lookedup\t0", "?lookedup\t1", "?scope\t0", "?scope\t1", "?last", "?reread").random(random)
                26 -> out += listOf("?passedon", "?props", "?pieces", "?typed\t${SessionDump.esc(chars.random(random))}", "?reads\ta", "?ends\t,").random(random)
                27 -> write(out)
                else -> out += "select\t0"
            }
        }

        private fun run(out: MutableList<String>, steps: Int, over: Boolean) {
            repeat(steps) {
                if (over && random.nextInt(5) == 0) {
                    // typing over the pad: letters to the stand-in, ink while they wait
                    val typed = if (random.nextBoolean()) typable.random(random) else "abcdefghijklmnopqrstuvwxyz".random(random).toString()
                    for (k in typed) out += "key\t$k"
                    if (random.nextBoolean()) out += "ink\t${piece++}\t${reading(chars.random(random))}"
                    out += listOf("key\t ", "pick\t0", "bs", "?inking", "?end", "raw").random(random)
                } else {
                    next(out)
                }
                if (random.nextInt(10) == 0) out += "?cand\t0\t10"
            }
        }

        private fun settings(out: MutableList<String>, over: Boolean) {
            val every = listOf(
                listOf("@page\t3"), listOf("@decoder\toff"), listOf("@prediction\toff"), listOf("@user\toff"), listOf("@block\toff"),
                listOf("@held\t${chars.shuffled(random).take(6).joinToString(",") { SessionDump.esc(it) }}"),
                listOf("@coarse\t${words.shuffled(random).take(8).joinToString(",") { SessionDump.esc(it.first) }}"),
                listOf("@picker\t0"), listOf("@picker\t1"), listOf("@ended\t${piece + 3}"),
            )
            for (s in every) {
                out += s
                out += "@new"
                if (s[0].startsWith("@ended")) piece += 2
                run(out, 40, over)
                out += listOf("@page\t5", "@decoder\ton", "@prediction\ton", "@user\ton", "@block\ton", "@held\t-", "@coarse\t-", "@picker\t-", "@ended\t-1")
            }
            out += "@new"
            out += "@learning\toff"
            run(out, 30, over)
            out += "@learning\ton"
        }

        fun alone(): List<String> {
            val out = ArrayList<String>()
            out += "@new"
            run(out, 900, over = false)
            settings(out, over = false)
            return out
        }

        fun over(): List<String> {
            val out = ArrayList<String>()
            out += "@over\ton"
            out += "@predict\t${chars.shuffled(random).take(3).joinToString(",") { SessionDump.esc(it) }}"
            val keys = spelled.keys.filter { it.length in 2..6 }.shuffled(random).take(2)
            out += "@words\t${keys[0]}\t-"
            out += "@new"
            run(out, 600, over = true)
            settings(out, over = true)
            return out
        }
    }

    companion object {
        const val SEED = 20261204
        const val PINYIN = "handwriting/pinyin.data"
        val DUMPS = listOf("alone", "over")
    }
}
