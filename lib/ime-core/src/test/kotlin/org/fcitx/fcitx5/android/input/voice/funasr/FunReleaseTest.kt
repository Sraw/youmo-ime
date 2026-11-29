/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertArrayEquals
import org.junit.Test

class FunReleaseTest {

    private fun plan(vararg costs: Double, last: Boolean = true) = FunRelease.plan(costs.toList(), last, 2000)

    @Test
    fun `the blocks the release plan recognizes whole within the budget`() = assertRows(
        "the last block first, what is left does not fit an 8 s block (three at 172 ms a second)" to {
            assertArrayEquals(booleanArrayOf(false, false, true), plan(1376.0, 1376.0, 1376.0))
        },
        "a last block past the budget takes its parts, the rest from the newest back as fit" to {
            assertArrayEquals(booleanArrayOf(true, true, false), plan(500.0, 600.0, 2500.0))
            assertArrayEquals(booleanArrayOf(true, false, true), plan(300.0, 1900.0, 1000.0))
        },
        "the talk's last block already done, newest first" to {
            assertArrayEquals(booleanArrayOf(false, true), plan(1500.0, 1500.0, last = false))
            assertArrayEquals(booleanArrayOf(), plan())
        },
    )

    private fun seams(costs: List<Double>, seamCosts: List<Double?>, chosen: List<Boolean>) =
        FunRelease.seams(costs, seamCosts, chosen.toBooleanArray(), 2000)

    @Test
    fun `seams from the newest back with what the plan left, never putting out a block chosen`() {
        // 900 ms left: the last's 900 more fits, then nothing for the first's 100
        assertArrayEquals(booleanArrayOf(false, true), seams(listOf(500.0, 600.0), listOf(600.0, 1500.0), listOf(true, true)))
        assertArrayEquals(booleanArrayOf(true, false), seams(listOf(500.0, 600.0), listOf(600.0, 1600.0), listOf(true, true)))
        // one not chosen is not recognized at all; one with no end to take stays alone
        assertArrayEquals(booleanArrayOf(false, false), seams(listOf(1500.0, 600.0), listOf(1600.0, null), listOf(false, true)))
    }
}
