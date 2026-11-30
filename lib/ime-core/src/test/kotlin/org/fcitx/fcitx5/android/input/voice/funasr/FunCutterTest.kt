/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.Uat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class FunCutterTest {

    // windows of 32 ms at 16 kHz
    private val w = 512L

    private val perMs = FunConfig().sampleRate / 1000L
    private val parts = ArrayList<FunPart>()
    private val ended = ArrayList<FunBlock>()
    private val cutter = FunCutter(FunConfig(), { parts += it }, { ended += it })

    private fun feed(windows: Int, prob: Float) = repeat(windows) { cutter.window(w.toInt(), prob) }
    private fun speech(windows: Int) = feed(windows, 0.9f)
    private fun silence(windows: Int) = feed(windows, 0.05f)

    @Test
    fun `a segment starts after a quarter second of speech, 0_5 s early, and ends 0_3 s into a 0_6 s pause`() {
        silence(31)
        speech(7)
        assertNull(cutter.open)
        silence(3)
        speech(63)
        val part = cutter.open!!
        assertEquals(41 * w - 8000, part.from)
        silence(18)
        assertTrue(parts.isEmpty())
        silence(1)
        assertEquals((41 + 63) * w + 4800, parts.single().to)
        assertNull(cutter.open)
        assertFalse(cutter.blocks.single().ended)
    }

    @Test
    fun `once speech began, odds down to 0_2 are speech, as soft speech in a room wavers under 0_35`() {
        // under 0.35 alone, nothing begins
        feed(20, 0.25f)
        assertNull(cutter.speechFrom)
        // seven windows at 0.37, the eighth at 0.29: a quarter second all the same, as soft speech in a room was at one phase
        feed(7, 0.37f)
        assertNull(cutter.open)
        feed(1, 0.29f)
        assertEquals(20 * w - 8000, cutter.open!!.from)
        // and the segment goes on through the band, its floor itself included, its pause beginning just under it
        val floor = FunConfig().holdThreshold
        feed(4, 0.25f)
        feed(1, floor)
        feed(1, Math.nextDown(floor))
        feed(17, 0.1f)
        assertTrue(parts.isEmpty())
        feed(1, 0.1f)
        assertEquals((20 + 8 + 5) * w + 4800, parts.single().to)
    }

    @Test
    fun `noise held between 0_2 and 0_35 after speech never pauses its segment, so only the 8 s part cut ends text`() {
        speech(10)
        feed(300, 0.25f)
        assertEquals(1, parts.size)
        assertTrue(parts.single().to - parts.single().from <= FunConfig().partMs * perMs)
        assertTrue(cutter.open != null)
        assertTrue(ended.isEmpty())
    }

    @Test
    fun `a part longer than 8 s is cut at its quietest window of the 3 s before`() {
        speech(100)
        feed(1, 0.51f) // window 100: quieter, but too early
        speech(99)
        feed(1, 0.55f) // window 200
        speech(48)
        assertTrue(parts.isEmpty())
        speech(1) // the part reaches 8 s
        assertEquals(201 * w, parts.single().to)
        assertEquals(201 * w, cutter.open!!.from)
        assertSame(cutter.blocks.single(), cutter.open!!.block)
    }

    @Test
    fun `a pause in speech under 1_2 s keeps the block, one of 1_2 s ends it where its last segment ended`() {
        speech(50)
        silence(30) // 0.96 s
        speech(50)
        assertEquals(1, cutter.blocks.size)
        assertEquals(80 * w - 8000, cutter.open!!.from)
        silence(37)
        assertTrue(ended.isEmpty())
        silence(1)
        assertEquals(130 * w + 4800, ended.single().to)
        speech(50)
        assertEquals(2, cutter.blocks.size)
        assertEquals(2, ended.single().parts.size)
    }

    @Test
    fun `the lead stops where the segment before ended, in a block and across its 20 s split`() {
        speech(50)
        silence(20) // 0.64 s: the lead would reach 50 * w + 2240
        speech(8)
        assertEquals(50 * w + 4800, cutter.open!!.from)

        val blocks = ArrayList<FunBlock>()
        val split = FunCutter(FunConfig(), {}, { blocks += it })
        fun odds(windows: Int, prob: Float) = repeat(windows) { split.window(w.toInt(), prob) }
        odds(220, 0.9f)
        odds(25, 0.05f)
        odds(210, 0.9f)
        odds(20, 0.05f)
        odds(151, 0.9f) // 626 windows: past 20 s
        val first = blocks.single()
        assertEquals(455 * w + 4800, first.to)
        assertEquals(first.to, split.blocks[1].from)
        assertEquals(first.to, split.open!!.from)
    }

    @Test
    fun `speech begun before the 1_2 s mark holds the block open till it is a segment or not`() {
        speech(50)
        silence(36) // 1.152 s
        speech(5) // starts before 1.2 s, reaches past it
        assertTrue(ended.isEmpty())
        speech(3)
        assertEquals(1, cutter.blocks.size)
        assertEquals(2, cutter.blocks.single().parts.size)
    }

    @Test
    fun `the segment that takes a block past 20 s starts the next block, the block ending before it`() {
        speech(220)
        silence(25)
        // under 8 s with its lead, so no part is cut
        speech(210)
        silence(25)
        speech(145)
        assertEquals(1, cutter.blocks.size)
        speech(1) // 626 windows: past 20 s
        val first = ended.single()
        assertEquals(455 * w + 4800, first.to)
        assertEquals(2, first.parts.size)
        val next = cutter.blocks[1]
        assertEquals(480 * w - 8000, next.from)
        assertSame(next, cutter.open!!.block)
        assertEquals(listOf(cutter.open), next.parts)
    }

    @Test
    fun `a lone segment past 20 s is split where its parts were cut`() {
        speech(626)
        val first = ended.single()
        assertEquals(500 * w, first.to)
        assertEquals(listOf(0L, 250 * w), first.parts.map { it.from })
        assertEquals(500 * w, cutter.blocks[1].from)
        speech(74)
        cutter.end()
        assertEquals(700 * w, ended[1].to)
        assertEquals(listOf(250 * w, 500 * w, 700 * w), parts.map { it.to })
    }

    @Test
    fun `at the release what is under way ends, speech too short for a segment included`() {
        silence(20)
        speech(5)
        cutter.end()
        assertEquals(25 * w, parts.single().to)
        assertEquals(20 * w - 8000, parts.single().from)
        assertEquals(25 * w, ended.single().to)
        val quiet = FunCutter(FunConfig(), { error("no part") }, { error("no block") })
        quiet.window(512, 0.1f)
        quiet.end()
        assertTrue(quiet.blocks.isEmpty())
    }

    @Test
    fun `three minutes of talk with short breaths only end in blocks of 20 s at most, as the runtime takes 60 s at most`() {
        repeat(30) { i ->
            speech(150 + 37 * (i % 4))
            silence(10 + 5 * (i % 3)) // under 0.6 s: one segment throughout
        }
        cutter.end()
        assertTrue(ended.size >= 9)
        assertEquals(cutter.blocks, ended)
        for (b in ended) assertTrue("${b.from}..${b.to}", b.to - b.from <= FunConfig().blockMs * perMs)
    }

    // contract: resources/voice/cut-golden.tsv is written by cut_golden.py from silero v6.3 on real audio
    @Test
    @Uat("VO-77")
    fun `a sentence in a car's rumble is cut once silero gets it high-passed, the rumble alone is not`() {
        val odds = javaClass.getResourceAsStream("/voice/cut-golden.tsv")!!.bufferedReader().readLines().associate { line ->
            val f = line.split('\t')
            "${f[0]} ${f[1]}" to f.drop(2).map { it.toFloat() }
        }
        fun blocks(key: String): List<FunBlock> {
            val ended = ArrayList<FunBlock>()
            val c = FunCutter(FunConfig(), {}, { ended += it })
            for (p in odds.getValue(key)) c.window(w.toInt(), p)
            c.end()
            return ended
        }
        // unfiltered, the enhanced voice heard nothing: 「没有听清」 right after the release
        assertTrue(blocks("car-speech raw").isEmpty())
        val heard = blocks("car-speech highpass")
        assertTrue(heard.isNotEmpty())
        // every window silero is sure of is in a block but 「党和人民」's onset: 3 windows over the threshold, then under it
        // for 40, too short to begin one (v5 the same)
        val onset = 17..19
        odds.getValue("car-speech highpass").forEachIndexed { i, p ->
            if (p >= 0.5f && i !in onset) assertTrue("window $i", heard.any { it.from <= i * w && (i + 1) * w <= it.to })
        }
        assertTrue(blocks("car-only raw").isEmpty())
        assertTrue(blocks("car-only highpass").isEmpty())
    }
}
