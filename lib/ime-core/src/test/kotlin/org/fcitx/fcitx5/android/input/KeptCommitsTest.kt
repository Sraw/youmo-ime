/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.KeptCommits.Companion.NEVER
import org.fcitx.fcitx5.android.input.editing.CommitCheck.Companion.WAIT_MS
import org.fcitx.fcitx5.android.input.editing.EditingSession
import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class KeptCommitsTest {

    private var now = 0L
    private var started = true
    private var shownTimes = 0
    private val e = FakeEditor("说：")
    private val s = EditingSession(e).also { it.selection.resetTo(2); it.commits.on = true }
    private val k = KeptCommits(s, started = { started }) { shownTimes++ }

    init {
        s.commits.clock = { now }
        s.commits.changed = k::changed
    }

    private fun at(ms: Long) {
        now = ms
        k.tick(ms)
    }

    private fun report() = s.onCursorUpdate(e.selectionStart, e.selectionEnd, e.composingStart, e.composingEnd)

    @Test
    fun aDroppedCommitIsJudgedAtItsTimeAndShown() {
        e.dropsWrites = true
        now = 100
        s.commitText("好")
        assertEquals(100 + WAIT_MS, k.wakeAt)
        at(99 + WAIT_MS)
        assertNull(k.shown)
        at(100 + WAIT_MS)
        assertEquals("好", k.shown)
        assertEquals(1, shownTimes)
        assertEquals(NEVER, k.wakeAt)
    }

    @Test
    fun aLaterCommitsWaitIsTimedAgainWhenTheFirstTimerComes() {
        e.dropsWrites = true
        s.commitText("你")
        report()
        now = WAIT_MS - 5
        s.commitText("好")
        // the timer still set for the first
        assertEquals(WAIT_MS, k.wakeAt)
        at(WAIT_MS)
        assertNull(k.shown)
        assertEquals(2 * WAIT_MS - 5, k.wakeAt)
        at(2 * WAIT_MS - 5)
        assertEquals("好", k.shown)
    }

    @Test
    fun theShownEndIsCutWholeCharsWithAnEllipsis() {
        e.dropsWrites = true
        // 26 code units: the cut at 24 from the end falls inside the first emoji
        s.commitText("一" + "😀".repeat(12) + "二")
        at(WAIT_MS)
        assertEquals("…" + "😀".repeat(11) + "二", k.shown)
    }

    @Test
    fun aWriteAskedWhileACommitWaitsGoesInOnceItsWaitEnds() {
        e.dropsWrites = true
        s.commitText("你")
        at(WAIT_MS)
        e.dropsWrites = false
        now = 1000
        s.commitText("好")
        k.write()
        assertEquals("说：好", e.text)
        now = 1200
        report()
        assertEquals(1200L, k.wakeAt)
        at(1200)
        assertEquals("说：好你", e.text)
        assertNull(k.shown)
    }

    // the judge's own write is the next message, not this one: what the editor already said runs first
    @Test
    fun aWriteTheJudgeAsksForGoesInOnTheNextTick() {
        e.dropsWrites = true
        s.commitText("你")
        at(WAIT_MS)
        e.dropsWrites = false
        now = 1000
        s.commitText("好")
        k.write()
        assertEquals("说：好", e.text)
        at(1000 + WAIT_MS)
        assertEquals("说：好", e.text)
        assertEquals(true, k.wakeAt <= now)
        at(now)
        assertEquals("说：好你", e.text)
    }

    @Test
    fun writtenFirstBeforeACommitAndNotAgainAtItsTime() {
        e.dropsWrites = true
        s.commitText("你")
        at(WAIT_MS)
        e.dropsWrites = false
        now = 1000
        s.commitText("好")
        k.write()
        report()
        k.writeBeforeCommit()
        assertEquals("说：好你", e.text)
        s.commitText("吗")
        at(1000)
        assertEquals("说：好你吗", e.text)
    }

    @Test
    fun nothingWrittenUnstartedNorOverAComposition() {
        e.dropsWrites = true
        s.commitText("你")
        at(WAIT_MS)
        e.dropsWrites = false
        started = false
        k.write()
        assertEquals("说：", e.text)
        started = true
        s.composing.update(2, 3)
        k.write()
        assertEquals("说：", e.text)
        assertEquals(false, s.commits.toWrite)
        assertEquals("你", k.shown)
    }

    @Test
    fun cancelledNothingIsJudged() {
        e.dropsWrites = true
        s.commitText("你")
        k.cancel()
        assertEquals(NEVER, k.wakeAt)
        at(10 * WAIT_MS)
        assertNull(k.shown)
    }
}
