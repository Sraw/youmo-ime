/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.SettleWaiters.Companion.NEVER
import org.junit.Assert.assertEquals
import org.junit.Test

class SettleWaitersTest {

    private var settled = false
    private val ran = mutableListOf<String>()
    private val w = SettleWaiters { settled }

    @Test
    fun settledAlreadyRunsAtOnce() {
        settled = true
        w.add(0, 100) { ran += "a" }
        assertEquals(listOf("a"), ran)
        assertEquals(NEVER, w.wakeAt)
    }

    @Test
    fun aSettleRunsEachOnceAndNoTimeOutIsLeft() {
        w.add(0, 300) { ran += "a" }
        w.add(10, 100) { ran += "b" }
        assertEquals(110, w.wakeAt)
        w.wake()
        assertEquals(emptyList<String>(), ran)
        settled = true
        w.wake()
        assertEquals(listOf("a", "b"), ran)
        assertEquals(NEVER, w.wakeAt)
        w.tick(1000)
        assertEquals(2, ran.size)
    }

    @Test
    fun timeOutsRunEarliestFirstThenInTheOrderAdded() {
        w.add(0, 300) { ran += "late" }
        w.add(0, 100) { ran += "b1" }
        w.add(50, 50) { ran += "b2" }
        w.tick(99)
        assertEquals(emptyList<String>(), ran)
        w.tick(100)
        assertEquals(listOf("b1", "b2"), ran)
        assertEquals(300, w.wakeAt)
        w.tick(400)
        assertEquals(listOf("b1", "b2", "late"), ran)
    }

    @Test
    fun oneAddedWhileWakingRunsAtOnceAsItIsSettled() {
        w.add(0, 100) {
            ran += "a"
            w.add(0, 100) { ran += "again" }
        }
        settled = true
        w.wake()
        assertEquals(listOf("a", "again"), ran)
    }

    @Test
    fun oneAddedByATimeOutDueAlreadyRunsInTheSameTick() {
        w.add(0, 100) {
            ran += "a"
            w.add(100, 0) { ran += "b" }
        }
        w.tick(100)
        assertEquals(listOf("a", "b"), ran)
    }

    @Test
    fun droppedNoneRun() {
        w.add(0, 100) { ran += "a" }
        w.drop()
        assertEquals(NEVER, w.wakeAt)
        settled = true
        w.wake()
        w.tick(1000)
        assertEquals(emptyList<String>(), ran)
    }
}
