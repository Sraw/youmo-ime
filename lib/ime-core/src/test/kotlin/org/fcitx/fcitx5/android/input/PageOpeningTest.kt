/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.PageOpening.Companion.LATE_MS
import org.fcitx.fcitx5.android.input.PageOpening.Companion.OTHER_MS
import org.fcitx.fcitx5.android.input.PageOpening.Companion.OWN_MS
import org.fcitx.fcitx5.android.input.PageOpening.Outcome
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PageOpeningTest {

    private val opening = PageOpening()

    private fun look(now: Long, screenOn: Boolean = true, locked: Boolean = false) = opening.looked(now, screenOn, locked)

    @Test
    fun aPageThatNeverCameIsRefusedOnce() {
        opening.asked(T, own = true)
        assertEquals(T + OWN_MS, opening.dueAt)
        assertEquals(Outcome.WAIT, look(T + OWN_MS - 1))
        assertEquals(Outcome.REFUSED, look(T + OWN_MS))
        assertNull(opening.dueAt)
        assertEquals(Outcome.NONE, look(T + OWN_MS + 1))
    }

    @Test
    fun aPageThatCameOrAKeyboardThatWentIsNothing() {
        opening.asked(T, own = true)
        opening.over()
        assertNull(opening.dueAt)
        assertEquals(Outcome.NONE, look(T + OWN_MS))
    }

    @Test
    fun anotherAppsPageHasLongerToStart() {
        opening.asked(T, own = false)
        assertEquals(Outcome.WAIT, look(T + OWN_MS))
        assertEquals(Outcome.REFUSED, look(T + OTHER_MS))
    }

    @Test
    fun askedAgainTheEarlierLookStands() {
        opening.asked(T, own = true)
        opening.asked(T + 1000, own = true)
        assertEquals(T + OWN_MS, opening.dueAt)
        assertEquals(Outcome.REFUSED, look(T + OWN_MS))
        opening.asked(T, own = false)
        opening.asked(T + 1000, own = true)
        assertEquals(T + 1000 + OWN_MS, opening.dueAt)
    }

    @Test
    fun askedAgainAfterANoticeIsSaidAgain() {
        repeat(2) {
            opening.asked(T, own = true)
            assertEquals(Outcome.REFUSED, look(T + OWN_MS))
        }
    }

    @Test
    fun withTheScreenOffNothingIsSaidAndLockedSaysSo() {
        opening.asked(T, own = true)
        assertEquals(Outcome.NONE, look(T + OWN_MS, screenOn = false, locked = true))
        opening.asked(T, own = true)
        assertEquals(Outcome.LOCKED, look(T + OWN_MS, locked = true))
        assertNull(opening.dueAt)
    }

    @Test
    fun aPhoneTooBusyToLookInTimeIsGivenOneMoreWait() {
        opening.asked(T, own = true)
        val late = T + OWN_MS + LATE_MS + 1
        assertEquals(Outcome.WAIT, look(late))
        assertEquals(late + OWN_MS, opening.dueAt)
        assertEquals("once only", Outcome.REFUSED, look(late + OWN_MS + LATE_MS + 1))
        opening.asked(T, own = true)
        assertEquals("the next page anew", Outcome.WAIT, look(late))
        opening.over()
        assertEquals(Outcome.NONE, look(late + OWN_MS))
    }

    @Test
    fun anErrorIsRefusedAtOnceAndWaitedForNoMore() {
        opening.asked(T, own = true)
        assertEquals(Outcome.REFUSED, opening.failed(locked = false))
        assertNull(opening.dueAt)
        assertEquals(Outcome.LOCKED, opening.failed(locked = true))
    }

    @Test
    fun thePermissionIsNamedWhereThePhonesSettingsHaveIt() {
        listOf("Xiaomi", "vivo", "OPPO").forEach { assertTrue(it, PageOpening.hasPopUpPermission(it)) }
        listOf("Google", "samsung", "HUAWEI", "unknown", "").forEach { assertFalse(it, PageOpening.hasPopUpPermission(it)) }
    }

    private companion object {
        const val T = 10_000L
    }
}
