/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test

/** The developer page's count of the Rust engine's panics, wherever and in whichever engine they happen. */
class RustPanicsTest {

    // a step: made (an engine made), or the engine made last's total seen; then the new ones counted each time
    private class Row(val why: String, val steps: List<Int?>, val counted: List<Int>)

    @Test
    fun eachPanicIsCountedOnceAcrossTheEnginesMade() = assertRows(
        listOf(
            Row("one at a time", listOf(MADE, 1, 2, 3), listOf(1, 1, 1)),
            // an engine tells its own total: a new one starts from none
            Row("across restarts", listOf(MADE, 1, MADE, 1, MADE, 1), listOf(1, 1, 1)),
            // those on the engine's own threads are in its total: read at the next door's or before the next engine
            Row("the same total again adds nothing", listOf(MADE, 2, 2), listOf(2)),
            Row("an engine's own threads' then a door's", listOf(MADE, 2, 2, 3), listOf(2, 1)),
            Row("none before any is seen", listOf(MADE, 0), emptyList()),
        ),
        { it.why },
    ) { row ->
        val counted = ArrayList<Int>()
        val panics = RustPanics { counted += it }
        for (step in row.steps) if (step == MADE) panics.made() else panics.seen(step!!)
        assertEquals("counted", row.counted, counted)
    }

    private companion object {
        val MADE: Int? = null
    }
}
