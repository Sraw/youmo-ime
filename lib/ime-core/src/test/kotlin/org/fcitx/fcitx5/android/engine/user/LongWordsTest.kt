/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LongWordsTest {

    // the syllable table only grows: past what packs, the sort must refuse, not order wrong
    @Test
    fun theFirstSyllablesPackBesideAnIndexTillTheyDoNot() {
        assertTrue(LongWords.packs(Int.SIZE_BITS - Integer.numberOfLeadingZeros(Syllables.count)))
        assertTrue(LongWords.packs(10))
        assertFalse(LongWords.packs(11))
    }

    // a cell dictionary's thousands of 中华人民共和国××法 share their first four syllables
    @Test
    fun manySharingTheirFirstSyllablesSortQuickly() {
        val n = 40_000
        val keys = object : LongWords.Keys {
            override fun length(index: Int) = 6 + index % 3

            override fun syllable(index: Int, at: Int) = when (at) {
                in 0 until 4 -> at + 1
                4 -> (index * 7919) % 401
                else -> (index * 31 + at) % 13
            }
        }
        val started = System.nanoTime()
        val words = LongWords.of(IntArray(n) { it }, keys)
        val ms = (System.nanoTime() - started) / 1_000_000
        assertTrue("$ms ms", ms < 1_000)
        assertTrue(words.order.sorted() == (0 until n).toList())
        for (k in 1 until n) {
            val a = words.order[k - 1]
            val b = words.order[k]
            val firstDiffers = (0 until minOf(keys.length(a), keys.length(b))).firstOrNull { keys.syllable(a, it) != keys.syllable(b, it) }
            val inOrder = if (firstDiffers != null) keys.syllable(a, firstDiffers) < keys.syllable(b, firstDiffers) else keys.length(a) <= keys.length(b)
            assertTrue("$k", inOrder)
        }
    }
}
