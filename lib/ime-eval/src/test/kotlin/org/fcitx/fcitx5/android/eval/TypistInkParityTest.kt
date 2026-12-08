/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.InkHost
import org.fcitx.fcitx5.android.host.KeySyms
import org.junit.After
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer

/**
 * Ink written over the keys as the app sends it to the Kotlin host and engines ([InkHost]), typing (the nine keys too),
 * picks, deletions, quick input (which has the ink's key), other fields and input methods between: what the field holds,
 * the bar shows and the engine ended after each, and what was learned.
 * contract: read by lib/engine-rs/typist/src/ink_tests.rs, which types the same through the typist.
 */
class TypistInkParityTest : KeyParity(SEED) {
    private val host = InkHost(File(System.getProperty("parity.dir") ?: "../engine-rs/parity"))
    private val words = StandInSession.spelled(PinyinData.load(ByteBuffer.wrap(host.fixture)))
    private val texts = words.values.flatten().map { it.first }.distinct()
    private val chars = texts.filter { it.codePointCount(0, it.length) == 1 }
    private val pairs = words.entries.filter { (k, w) -> k.length <= 6 && w.any { ' ' in it.second } }.map { it.key }
    private val typable = words.keys.filter { it.length <= 6 }

    @Test
    fun kotlinHostTakesInkAsTheGoldenFilesSay() = check("typist-ink", ::step, ::run, cases = 6000)

    private val script = ArrayDeque<List<String>>()
    private var piece = 0
    private var left = 0

    private fun step(): List<String> {
        while (script.isEmpty()) {
            if (left-- <= 0) {
                left = 25
                script += listOf("new")
            }
            made()
        }
        return script.removeFirst()
    }

    // most fields are learned from
    private fun learning() = if (random.nextInt(8) > 0) "learn" else "private"

    private fun ink(p: Int, truth: String?, learning: String, step: String = "ink") {
        val read = LinkedHashSet<String>()
        if (truth != null && random.nextInt(10) < 8) read += truth
        repeat(1 + random.nextInt(5)) { read += pick(chars) }
        if (truth != null) read += truth
        var score = -random.nextInt(20) * 0.25
        script += listOf(step, "$p", learning) + read.flatMap { t -> listOf(t, "$score").also { score -= pick(listOf(0.0, 0.25, 1.5)) } }
    }

    private fun write() {
        val learning = learning()
        for (c in pick(texts).codePoints().toArray().map(Character::toString)) {
            val p = piece++
            // read at each stroke
            repeat(random.nextInt(3)) { ink(p, null, learning) }
            ink(p, c, learning)
        }
        if (random.nextInt(3) > 0) script += listOf(pick(listOf("space", "space", "pick", "at", "enter", "mark")), if (random.nextInt(4) > 0) "0" else "${random.nextInt(4)}", learning)
    }

    // characters put in together over and over, as a word is learned; typed ones too, put in by a first stroke
    private fun learned() {
        val word = List(2) { pick(chars) }
        val typed = pick(pairs)
        val learning = learning()
        repeat(2 + random.nextInt(2)) {
            for (c in word) script += listOf("ink", "${piece++}", learning, c, "-0.25", pick(chars - word), "-4.0")
            script += listOf("space", "0", learning)
            if (random.nextBoolean()) {
                for (k in typed) script += listOf("key", "$k", "learn")
                script += listOf("at", "${random.nextInt(4, 20)}", "learn")
                ink(piece++, pick(chars), learning)
                script += listOf("backspace", "0", learning)
            }
        }
        script += listOf("words")
    }

    // one draw picks the step: the ranges are its odds
    @Suppress("CyclomaticComplexMethod")
    private fun made() {
        when (random.nextInt(29)) {
            in 0..6 -> write()
            // all its strokes taken back, or an earlier piece's
            7, 8 -> script += listOf("ink", "${maxOf(0, piece - 1 - random.nextInt(2))}", learning())
            // rewritten, or a late reading of one long ended
            9 -> ink(maxOf(0, piece - 1 - random.nextInt(3)), pick(chars), learning())
            in 10..12 -> {
                val learning = learning()
                for (k in pick(typable)) script += listOf("key", "$k", learning)
                // a first stroke while letters wait
                if (random.nextBoolean()) ink(piece++, pick(chars), learning()) else script += listOf(pick(listOf("space", "pick", "backspace", "enter")), "0", learning)
            }
            in 13..15 -> repeat(1 + random.nextInt(3)) { script += listOf("backspace", "0", learning()) }
            16 -> script += listOf(pick(listOf("pick", "at")), "${random.nextInt(8)}", learning())
            17 -> script += listOf(pick(listOf("down", "up")), "0", learning())
            18 -> script += listOf("moved", "${random.nextInt(3)}", learning())
            19 -> script += listOf("field", "0", learning())
            20 -> script += listOf("im", pick(IMS), learning())
            21, 22 -> learned()
            23 -> script += listOf(pick(listOf("space", "mark", "enter")), "0", learning())
            24 -> {
                ink(piece++, pick(chars), learning(), "quick")
                if (random.nextInt(3) > 0) write()
            }
            25 -> {
                // none of a date's or time's, which the typist writes by the machine's clock
                val learning = learning()
                repeat(1 + random.nextInt(5)) { script += listOf("nine", "${"2346".random(random)}", learning) }
                if (random.nextBoolean()) ink(piece++, pick(chars), learning()) else script += listOf(pick(listOf("space", "pick", "backspace", "enter")), "0", learning)
            }
            26, 27 -> {
                // 笔画's and 五笔's own codes
                val learning = learning()
                val stroke = random.nextBoolean()
                script += listOf("im", if (stroke) InputMethodCatalog.STROKE else InputMethodCatalog.WUBI, learning)
                repeat(1 + random.nextInt(4)) { script += listOf("key", "${(if (stroke) "hspnz" else "abcdefghijklmnopqrstuvwxy").random(random)}", learning) }
                if (random.nextBoolean()) ink(piece++, pick(chars), learning()) else script += listOf(pick(listOf("space", "pick", "backspace", "enter")), "0", learning)
                repeat(random.nextInt(3)) { write() }
            }
            else -> script += listOf("words")
        }
    }

    @After
    fun close() = host.close()

    private fun run(f: List<String>): List<Any?> {
        if (f[0] == "words") return host.words
        if (f[0] == "new") {
            host.new()
        } else {
            val learning = f[2] == "learn"
            host.learning(learning)
            act(f, learning)
        }
        return listOf(host.field, host.preedit, host.ended, host.page.joinToString(" "))
    }

    // one branch a step: the steps are its odds' names
    @Suppress("CyclomaticComplexMethod")
    private fun act(f: List<String>, learning: Boolean) {
        when (f[0]) {
            "ink" -> host.ink(read(f))
            "quick" -> host.quickInput { host.ink(read(f)) }
            "key" -> host.key(f[1][0].code)
            "nine" -> host.nine(f[1][0])
            "space" -> host.key(KeySyms.SPACE)
            "mark" -> host.key(','.code)
            "enter" -> host.key(KeySyms.RETURN)
            "backspace" -> host.key(KeySyms.BACKSPACE)
            "down" -> host.key(KeySyms.PAGE_DOWN)
            "up" -> host.key(KeySyms.PAGE_UP)
            "pick" -> host.pick(f[1].toInt())
            "at" -> host.pickAt(f[1].toInt())
            "moved" -> host.moved(f[1].toInt(), learning)
            "field" -> host.newField(learning)
            "im" -> host.switch(f[1])
            else -> error(f[0])
        }
    }

    private fun read(f: List<String>) = Action.Ink(f[1].toInt(), f.drop(3).chunked(2).let { r -> InkReading(r.map { it[0] }, DoubleArray(r.size) { r[it][1].toDouble() }) })

    private companion object {
        const val SEED = 20_261_208
        val IMS = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH, InputMethodCatalog.STROKE, InputMethodCatalog.WUBI)
    }
}
