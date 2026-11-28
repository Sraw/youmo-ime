/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.junit.Assert.assertEquals
import org.junit.Test

class FunCoresTest {

    private val freqs = longArrayOf(1_800_000, 1_800_000, 1_800_000, 1_800_000, 2_400_000, 2_400_000, 2_400_000, 3_000_000)

    @Test
    fun `the fastest allowed cores, ties to the higher number`() {
        assertEquals(0xE0L, FunCores.pick(freqs, 0xFF))
        assertEquals(0x70L, FunCores.pick(freqs, 0x7F))
        assertEquals(0x0CL, FunCores.pick(freqs, 0x0F, n = 2))
    }

    @Test
    fun `nothing allowed or nothing known, not bound`() {
        assertEquals(0L, FunCores.pick(freqs, 0))
        assertEquals(0L, FunCores.pick(LongArray(8), 0xFF))
        assertEquals(0L, FunCores.pick(longArrayOf(), -1))
    }
}
