/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Build
import org.fcitx.fcitx5.android.input.voice.funasr.FunPace
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** FunHints (the voice crate's rules) over fake sessions, and the system's on Android 10–11 (testDebugUnitTestAt29 runs it at 29). */
@RunWith(RobolectricTestRunner::class)
class FunHintsTest {

    private class Fake(val tids: IntArray, target: Long, private val level: Int) : FunHintSession {
        val log = mutableListOf("open ${tids.joinToString(",")} $target")
        var throwOn: String? = null

        private fun did(what: String) {
            if (throwOn != null && what.startsWith(throwOn!!)) throw SecurityException(what)
            log += what
        }

        override fun target(ns: Long) = did("target $ns")
        override fun report(ns: Long) = did("report $ns")
        override fun threads(tids: IntArray) = (level >= 34).also { if (it) did("threads ${tids.joinToString(",")}") }
        override fun efficient(on: Boolean) = (level >= 35).also { if (it) did("efficient $on") }
        override fun close() = did("close")
    }

    private class Phone(val level: Int = 31, var given: Boolean = true) {
        var tid = 7
        var pool = intArrayOf(8, 9)
        var tidsAsked = 0
        val sessions = mutableListOf<Fake>()
        val hints = FunHints({ tidsAsked++; intArrayOf(tid) + pool }, { tid }) { tids, ns ->
            if (given) Fake(tids, ns, level).also { sessions += it } else null
        }
        val draft get() = sessions[sessions.size - 2]
        val fast get() = sessions.last()

        fun call(pace: FunPace, draftMs: Long, ms: Long): Boolean = hints.before(pace, draftMs).also { hints.after(ms) }
    }

    @Test
    fun theTwoSessionsAreOverTheCallerAndItsPoolTicksTheirTargetTheRestTight() {
        val p = Phone()
        assertTrue(p.call(FunPace.DRAFT, 800, 300))
        assertTrue(p.call(FunPace.FAST, 0, 450))
        assertTrue(p.call(FunPace.DRAFT, 800, 900))
        assertTrue(p.call(FunPace.DRAFT, 880, 400))
        assertEquals(2, p.sessions.size)
        assertEquals(1, p.tidsAsked)
        assertEquals(listOf("open 7,8,9 800000000", "report 300000000", "report 900000000", "target 880000000", "report 400000000"), p.draft.log)
        assertEquals(listOf("open 7,8,9 $FAST_TARGET_NS", "report 450000000"), p.fast.log)
    }

    @Test
    fun aCallCutShortIsNotReported() {
        val p = Phone()
        assertTrue(p.call(FunPace.DRAFT, 800, -1))
        assertEquals(listOf("open 7,8,9 800000000"), p.draft.log)
        assertEquals(listOf("open 7,8,9 $FAST_TARGET_NS"), p.fast.log)
    }

    @Test
    fun aHotPhonesCallClosesBothUnreportedAndTheNextToldMakesThemAgainOnTheSameThreads() {
        val p = Phone()
        p.call(FunPace.FAST, 0, 400)
        assertFalse(p.call(FunPace.NONE, 0, 500))
        assertEquals("close", p.sessions[0].log.last())
        assertEquals(listOf("open 7,8,9 $FAST_TARGET_NS", "report 400000000", "close"), p.fast.log)
        assertFalse(p.call(FunPace.NONE, 0, 500))
        assertTrue(p.call(FunPace.DRAFT, 800, 300))
        assertEquals(4, p.sessions.size)
        assertEquals(1, p.tidsAsked)
        assertEquals(listOf("open 7,8,9 800000000", "report 300000000"), p.draft.log)
    }

    @Test
    fun fromApi35TicksLeanToPowerTillOneIsLateAndNothingElseDoes() {
        val p = Phone(level = 35)
        p.call(FunPace.DRAFT, 800, 300)
        p.call(FunPace.FAST, 0, 450)
        p.call(FunPace.DRAFT, 800, 900)
        p.call(FunPace.DRAFT, 800, 300)
        p.call(FunPace.FAST, 0, 450)
        assertEquals(
            listOf(
                "open 7,8,9 800000000", "efficient true", "report 300000000", "efficient false",
                "efficient true", "report 900000000", "efficient false", "report 300000000",
            ),
            p.draft.log,
        )
    }

    @Test
    fun anotherRecognizerThreadMovesTheSessionsFromApi34ElseMakesThemAnew() {
        val moved = Phone(level = 34)
        moved.call(FunPace.DRAFT, 800, 300)
        moved.tid = 11
        moved.call(FunPace.DRAFT, 800, 300)
        assertEquals(2, moved.sessions.size)
        assertEquals("threads 11,8,9", moved.draft.log[2])

        val made = Phone(level = 31)
        made.call(FunPace.DRAFT, 800, 300)
        made.tid = 11
        made.call(FunPace.DRAFT, 800, 300)
        assertEquals(4, made.sessions.size)
        assertEquals("close", made.sessions[0].log.last())
        assertEquals("open 11,8,9 800000000", made.draft.log.first())
    }

    @Test
    fun noSessionGivenUnknownThreadsOrAFailureAndNothingIsToldAgain() {
        val none = Phone(given = false)
        assertFalse(none.call(FunPace.DRAFT, 800, 300))
        assertFalse(none.call(FunPace.FAST, 0, 300))
        assertEquals(1, none.tidsAsked)

        val noIds = FunHints({ intArrayOf() }, { 7 }) { _, _ -> error("not asked") }
        assertFalse(noIds.before(FunPace.DRAFT, 800))

        // the model closed under it: the threads unread, the call goes on untold
        val closed = FunHints({ error("closed") }, { 7 }) { _, _ -> error("not asked") }
        assertFalse(closed.before(FunPace.DRAFT, 800))
        closed.after(300)

        val failing = Phone()
        failing.call(FunPace.DRAFT, 800, 300)
        failing.draft.throwOn = "report"
        assertTrue(failing.hints.before(FunPace.DRAFT, 800))
        failing.hints.after(300)
        assertEquals("close", failing.fast.log.last())
        assertFalse(failing.call(FunPace.FAST, 0, 300))
        assertEquals(2, failing.sessions.size)
    }

    @Test
    fun aSessionFailingToCloseStillHasTheOtherClosed() {
        val p = Phone()
        p.call(FunPace.DRAFT, 800, 300)
        val draft = p.draft
        val fast = p.fast
        draft.throwOn = "close"
        p.hints.close()
        assertEquals("close", fast.log.last())
    }

    @Test
    fun closedWithTheModelBothGoAndNoneIsMadeAgain() {
        val p = Phone()
        p.call(FunPace.DRAFT, 800, 300)
        p.hints.close()
        assertEquals("close", p.draft.log.last())
        assertEquals("close", p.fast.log.last())
        assertFalse(p.call(FunPace.DRAFT, 800, 300))
        assertEquals(2, p.sessions.size)
    }

    @Test
    fun belowApi31TheSystemIsNeverAsked() {
        // PerformanceHintManager is not there to touch at 29 and 30
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) assertNull(FunHints.session(intArrayOf(android.os.Process.myTid()), 1))
    }

    private companion object {
        // the crate's FAST_TARGET_NS
        const val FAST_TARGET_NS = 100_000_000L
    }
}
