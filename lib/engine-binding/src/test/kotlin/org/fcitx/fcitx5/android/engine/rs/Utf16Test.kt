/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.random.Random

/** [utf16Text] and [utf16Bytes] answer as the ByteBuffer views they replace, lone surrogates and all. */
class Utf16Test {

    private fun viewText(b: ByteArray) = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).asCharBuffer().toString()

    private fun viewBytes(s: String) = ByteBuffer.allocate(s.length * 2).order(ByteOrder.LITTLE_ENDIAN).also { b -> b.asCharBuffer().put(s) }.array()

    @Test
    fun answersAsTheViewsForAnyUnits() {
        val random = Random(7)
        val units = listOf('\u0000', 'a', 'ÿ', 'Ā', '你', '臺', '\uD83D', '\uDE00', '￿', 'ÿ', 'Ā')
        val texts = listOf("", "你好", "😀", "a\uD83D", "\uDE00b", "x\u0000y") +
            List(2_000) { String(CharArray(random.nextInt(0, 12)) { if (random.nextBoolean()) units.random(random) else random.nextInt(0, 0x10000).toChar() }) }
        for (t in texts) {
            val bytes = utf16Bytes(t)
            assertArrayEquals(t, viewBytes(t), bytes)
            assertEquals(viewText(bytes), utf16Text(bytes))
            assertEquals(t, utf16Text(bytes))
        }
    }

    // the view would drop the odd byte; a binding that sends one has a bug to see
    @Test
    fun anOddByteIsRefusedNotCut() {
        assertThrows(IllegalArgumentException::class.java) { utf16Text(byteArrayOf(0x60, 0x4f, 0x7d)) }
    }

    // this machine's JIT, not ART's: a page of 50 short words each way, written to the console
    @Test
    fun aPageOfWordsEachWay() {
        val words = List(50) { i -> "候选词$i" }.map(::utf16Bytes)
        var read = 0
        fun time(text: (ByteArray) -> String): Long {
            repeat(20_000) { for (w in words) read += text(w).length }
            val at = System.nanoTime()
            repeat(20_000) { for (w in words) read += text(w).length }
            return (System.nanoTime() - at) / 20_000
        }
        println("utf16 a page of 50: view ${time(::viewText)} ns, by hand ${time(::utf16Text)} ns")
        assertEquals(0, read % words.size)
    }
}
