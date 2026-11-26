/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.junit.Assert.assertEquals
import org.junit.Test

class FunIntervalTest {

    private val interval = FunInterval(FunConfig())

    @Test
    fun `2 s at least, longer to keep ticks and part ends within the duty, back as part ends age out`() {
        assertEquals(2000L, interval.ms(0, 300.0))
        assertEquals(3002L, interval.ms(0, 1351.0))
        interval.partEnd(0, 3000)
        assertEquals(0.1, interval.share(1000), 1e-9)
        assertEquals(3002L, interval.ms(1000, 1051.0))
        assertEquals(2333L, interval.ms(31_000, 1050.0))
        assertEquals(0.0, interval.share(31_000), 0.0)
    }

    @Test
    fun `part ends past the duty leave ticks far apart, not undefined`() {
        interval.partEnd(0, 15_000)
        assertEquals(10_000.0, interval.ms(0, 100.0).toDouble(), 1.0)
    }
}
