/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class UatRustTest {
    private val script = listOf("@at\t1", "e\tim\t0\t97\t1", "?cand\tim\t0\t2", "@settings")

    private val kotlin = listOf("@at\t1", "e\tim\t0\t97\t1", "=\ta", "c\t啊", "?cand\tim\t0\t2", "Q\t啊\t\t", "Q\t阿\t\t", "@settings")

    @Test
    fun theKeptAnswersAreHeldToTheReplaysAndTheRestLeftAlone() {
        // the event's answer kept, the ask's not
        val live = listOf("@at\t1", "e\tim\t0\t97\t1", "~kept", "=\ta", "c\t啊", "?cand\tim\t0\t2", "@settings")
        assertNull(UatRust.seenDiff(script, live, kotlin))
    }

    @Test
    fun aKeptAnswerTheReplayGivesOtherwiseIsFound() {
        val live = listOf("@at\t1", "e\tim\t0\t97\t1", "~kept", "=\ta", "c\t阿", "?cand\tim\t0\t2", "@settings")
        assertEquals("line 2", UatRust.seenDiff(script, live, kotlin))
    }

    @Test
    fun aReplayCutShortIsFound() {
        val live = listOf("@at\t1", "e\tim\t0\t97\t1", "?cand\tim\t0\t2", "~kept", "Q\t啊\t\t", "@settings")
        assertEquals("line 3 not replayed", UatRust.seenDiff(script, live, kotlin.take(4)))
    }

    @Test
    fun theFirstLineTheEnginesPartAtIsGivenWithBoth() {
        assertNull(UatRust.firstDiff(kotlin, kotlin))
        assertEquals(Triple(3, "c\t啊", "c\t阿"), UatRust.firstDiff(kotlin, kotlin.take(3) + "c\t阿" + kotlin.drop(4)))
        assertEquals(Triple(7, "@settings", "<end>"), UatRust.firstDiff(kotlin, kotlin.dropLast(1)))
    }
}
