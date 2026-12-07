/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class UatRustTest {
    private val script = listOf("@at\t1", "e\tim\t0\t97\t1", "?cand\tim\t0\t2", "@settings")

    private val kotlin = listOf("@at\t1", "e\tim\t0\t97\t1", "=\ta", "c\t啊", "?cand\tim\t0\t2", "Q\t啊\t\t", "Q\t阿\t\t", "@settings")

    @Test
    fun theKeptAnswersAreHeldToTheReplays() = assertRows(
        "kept answer held, the ask's not kept so not held" to {
            val live = listOf("@at\t1", "e\tim\t0\t97\t1", "~kept", "=\ta", "c\t啊", "?cand\tim\t0\t2", "@settings")
            assertNull(UatRust.seenDiff(script, live, kotlin))
        },
        "kept answer the replay gives otherwise" to {
            val live = listOf("@at\t1", "e\tim\t0\t97\t1", "~kept", "=\ta", "c\t阿", "?cand\tim\t0\t2", "@settings")
            assertEquals("line 2", UatRust.seenDiff(script, live, kotlin))
        },
        "replay cut short before a kept answer" to {
            val live = listOf("@at\t1", "e\tim\t0\t97\t1", "?cand\tim\t0\t2", "~kept", "Q\t啊\t\t", "@settings")
            assertEquals("line 3 not replayed", UatRust.seenDiff(script, live, kotlin.take(4)))
        },
        // a case stopped on the device saw no later lines; the report counts it under "stopped"
        "live cut short: the lines it never reached hold nothing" to {
            val live = listOf("@at\t1", "e\tim\t0\t97\t1", "~kept", "=\ta", "c\t啊")
            assertNull(UatRust.seenDiff(script, live, listOf("@at\t1", "e\tim\t0\t97\t1", "=\ta", "c\t啊")))
        },
    )

    @Test
    fun theFirstLineTheEnginesPartAtIsGivenWithBoth() {
        assertNull(UatRust.firstDiff(kotlin, kotlin))
        assertEquals(Triple(3, "c\t啊", "c\t阿"), UatRust.firstDiff(kotlin, kotlin.take(3) + "c\t阿" + kotlin.drop(4)))
        assertEquals(Triple(7, "@settings", "<end>"), UatRust.firstDiff(kotlin, kotlin.dropLast(1)))
    }
}
