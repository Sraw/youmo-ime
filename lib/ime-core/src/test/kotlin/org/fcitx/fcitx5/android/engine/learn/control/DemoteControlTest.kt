/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn.control

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.FakeClock
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.learn.row
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** 往后排 as the user's act: the chip takes it back, a clear keeps it till 全部清空, and a pin's undo brings it back with the pin gone. */
class DemoteControlTest {
    private val dir = MemoryFiles()
    private val clock = FakeClock()
    private val shi = Code(Kinds.FULL, "shi")
    private val demoted = mapOf(shi to setOf(Words.of("是", "shi")))

    private fun open() = LearnLog(dir.file(LearnLog.FILE), clock, compactAt = 1L shl 30).also { it.open() }

    private fun control(log: LearnLog) = LearningControl({ log }, clock).also { it.attach(log) }

    private fun replayed() = LearnLog.replay(dir.file(LearnLog.FILE).read())

    @Test
    fun theChipTakesADemotionBack() {
        val log = open()
        val control = control(log)
        assertTrue(control.undo(control.undoable { log.demote(shi, "是", "shi", on = true) }))
        assertTrue(log.state.demoted.isEmpty())
        log.demote(shi, "是", "shi", on = true)
        assertTrue(control.undo(control.undoable { log.demote(shi, "是", "shi", on = false) }))
        assertEquals(demoted, log.state.demoted)
        assertEquals(demoted, replayed().demoted)
    }

    @Test
    fun aPinsUndoDemotesTheWordAgain() {
        val log = open()
        val control = control(log)
        log.demote(shi, "是", "shi", on = true)
        val token = control.undoable { log.pin(shi, "是", "shi", on = true) }
        assertTrue(log.state.demoted.isEmpty())
        assertTrue(control.undo(token))
        assertTrue(log.state.pins.isEmpty())
        assertEquals(demoted, log.state.demoted)
    }

    // the user's act stays; a pick cleared with its span no longer lifts it
    @Test
    @Uat("WD-70")
    fun clearingRecentKeepsItAndUndoesThePickThatLiftedIt() {
        val log = open()
        clock.minutes(-120)
        log.demote(shi, "是", "shi", on = true)
        clock.minutes(120)
        log.record(listOf(row("shi", "是", "shi")))
        assertTrue(log.state.demoted.isEmpty())
        control(log).clearRecent(LearningOp.Span.TEN_MINUTES)
        assertEquals(demoted, log.state.demoted)
        assertEquals(demoted, replayed().demoted)
    }

    @Test
    @Uat("WD-70")
    fun clearingWhatWasLearnedKeepsItTillAllIsCleared() {
        val log = open()
        log.demote(shi, "是", "shi", on = true)
        assertTrue(control(log).clearLearned(all = false))
        assertEquals(demoted, log.state.demoted)
        assertEquals(demoted, replayed().demoted)
        assertTrue(control(log).clearLearned(all = true))
        assertTrue(log.state.demoted.isEmpty())
    }
}
