/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.junit.Assert.assertArrayEquals
import org.junit.Test

class FunReleaseTest {

    private fun plan(vararg costs: Double, last: Boolean = true) = FunRelease.plan(costs.toList(), last, 2000)

    @Test
    fun `the last block first, what is left does not fit an 8 s block`() {
        // three 8 s blocks at 172 ms a second
        assertArrayEquals(booleanArrayOf(false, false, true), plan(1376.0, 1376.0, 1376.0))
    }

    @Test
    fun `a last block past the budget takes its parts, the rest from the newest back as fit`() {
        assertArrayEquals(booleanArrayOf(true, true, false), plan(500.0, 600.0, 2500.0))
        assertArrayEquals(booleanArrayOf(true, false, true), plan(300.0, 1900.0, 1000.0))
    }

    @Test
    fun `the talk's last block already done, newest first`() {
        assertArrayEquals(booleanArrayOf(false, true), plan(1500.0, 1500.0, last = false))
        assertArrayEquals(booleanArrayOf(), plan())
    }
}
