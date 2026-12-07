/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.data.CharLevels.Level
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.reading.Reading
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

/** A grid made from its arrays, as a binding hands them over. */
class RareGridTest {

    private val a = Syllables.id("a")
    private val e = Syllables.id("e")

    // 𠀀 reads a1 and e2, 㐀 a4
    private fun grid(
        levels: ByteArray = byteArrayOf(Level.EXT.ordinal.toByte(), Level.OUT.ordinal.toByte()),
        readingStart: IntArray = intArrayOf(0, 2, 3),
        unread: IntArray = intArrayOf(0, 0, 1, 2),
        syllables: IntArray = intArrayOf(a, e, a),
        tones: ByteArray = byteArrayOf(1, 2, 4),
    ) = RareGrid.of(intArrayOf(0x20000, 0x3400), levels, readingStart, syllables, tones, unread)

    @Test
    fun aGridMadeOfItsArraysReadsThem() {
        val g = grid()
        assertEquals(2, g.size)
        assertEquals(Level.EXT, g.level(0))
        assertEquals(listOf(Reading(a, 1), Reading(e, 2)), g.readings(0))
        assertEquals(listOf(Reading(a, 4)), g.readings(1))
        assertEquals(1, g.indexOf(0x3400))
        assertEquals(1, g.count(Level.OUT))
        assertArrayEquals(intArrayOf(0, 0, 1, 2), g.unread)
        assertEquals(listOf(1, 0), g.find("a", g.sorted()))
    }

    // a binding's slip is caught where it crosses, not as a wrong cell on the page
    @Test
    fun arraysThatDoNotFitAreRefused() {
        fun refused(make: () -> RareGrid): () -> Unit = { assertThrows(IllegalArgumentException::class.java) { make() } }
        assertRows(
            "a level short" to refused { grid(levels = byteArrayOf(0)) },
            "a level out of range" to refused { grid(levels = byteArrayOf(0, 9)) },
            "a start short" to refused { grid(readingStart = intArrayOf(0, 2)) },
            "a cell without a reading" to refused { grid(readingStart = intArrayOf(0, 3, 3)) },
            "the readings not all taken" to refused { grid(readingStart = intArrayOf(0, 1, 2)) },
            "a group's count missing" to refused { grid(unread = intArrayOf(0)) },
            "a syllable no id" to refused { grid(syllables = intArrayOf(a, -1, a)) },
            "a syllable past the last" to refused { grid(syllables = intArrayOf(a, Syllables.count, a)) },
            "a tone of none" to refused { grid(tones = byteArrayOf(1, 0, 4)) },
            "a tone past 轻声" to refused { grid(tones = byteArrayOf(1, 6, 4)) },
        )
    }
}
