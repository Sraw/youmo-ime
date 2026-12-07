/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The engine a host has when none could be made: the doors needing no data answer, the rest throw what the host's latches
 * catch. Every door against the table is NoDataDoorsTest's (engine-binding); here the exception's type and cause, and
 * ime-core's own coverage floor.
 */
class EngineUnavailableTest {

    private val cause = UnsatisfiedLinkError("no libyoumo_engine_ffi.so")
    private val none = EngineUnavailable(cause)

    @Test
    fun theDoorsThatNeedNoDataAnswerAsNothingThere() {
        none.settings = EngineSettings(pageSize = 7)
        assertEquals("held for nothing, but held", 7, none.settings.pageSize)
        none.useHabits = false
        assertFalse(none.useHabits)
        assertEquals(BackupResult(), none.learning(null, BackupOp.SetAuto(true)))
        assertEquals(LearningResult.Done(), none.learning(null, LearningOp.UseHabits(true)))
        assertTrue(none.useHabits)
        assertSame("done nothing, which the pages say why of", LearningResult.Unavailable, none.learning(null, LearningOp.ClearLearned(all = false)))
        assertSame(LearningResult.Unavailable, none.learning(null, LearningOp.Overview))
        assertFalse(none.context("pinyin", "你好"))
        assertEquals(HandwritingSession.NO_PIECE, none.inkEnded)
        assertNull(none.tableKeyboard("wbx"))
        assertEquals(emptySet<Char>(), none.tableKeys("wbx"))
        assertFalse(none.withheld("臺"))
        assertArrayEquals(BooleanArray(2), none.withheldOf(listOf("臺", "你")))
        none.voiceSaid("你好", null, hinted = false)
        none.voiceEditsEnd()
        none.voiceStretches(listOf("你好"))
        none.reload()
        val reply = none.voicePutIn("你好")
        assertFalse(reply.open)
        assertNull(reply.ask)
        assertNull(none.voiceConfirm("a", "b"))
        none.close()
        assertTrue(none.awaitWrites(0))
    }

    // an IOException, as a pack's: the host's latches (Unloadable) lock the input method and say why by its type
    @Test
    fun theOthersThrowWhatTheHostsLatchesCatch() {
        val thrown = assertThrows(EngineUnavailableException::class.java) { none.onEvent("pinyin", 1, 'n'.code) }
        assertSame(cause, thrown.cause)
        assertThrows(EngineUnavailableException::class.java) { none.userWords() }
        assertThrows(EngineUnavailableException::class.java) { none.addWord("你好", "ni hao") }
        assertThrows(EngineUnavailableException::class.java) { none.make("pinyin") }
        assertFalse(none.broken)
    }
}
