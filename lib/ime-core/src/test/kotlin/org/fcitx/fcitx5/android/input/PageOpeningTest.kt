/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.PageOpening.Companion.COMES_UP_MS
import org.fcitx.fcitx5.android.input.PageOpening.Companion.LATE_MS
import org.fcitx.fcitx5.android.input.PageOpening.Look
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PageOpeningTest {

    private val opening = PageOpening()

    private fun look(now: Long, screenOn: Boolean = true, locked: Boolean = false) = opening.looked(now, screenOn, locked)

    @Test
    fun aPageThatNeverCameIsToldOnce() {
        opening.asked(T)
        assertEquals(T + COMES_UP_MS, opening.dueAt)
        assertEquals(Look.WAIT, look(T + COMES_UP_MS - 1))
        assertEquals(Look.NOT_OPENED, look(T + COMES_UP_MS))
        assertNull(opening.dueAt)
        assertEquals(Look.NONE, look(T + COMES_UP_MS + 1))
    }

    @Test
    fun aPageThatCameOrAKeyboardThatWentIsNothing() {
        opening.asked(T)
        opening.over()
        assertNull(opening.dueAt)
        assertEquals(Look.NONE, look(T + COMES_UP_MS))
    }

    @Test
    fun askedAgainTheEarlierLookStands() {
        opening.asked(T)
        opening.asked(T + 1000)
        assertEquals(T + COMES_UP_MS, opening.dueAt)
        assertEquals(Look.NOT_OPENED, look(T + COMES_UP_MS))
    }

    @Test
    fun askedAgainAfterANoticeIsToldAgain() {
        repeat(2) {
            opening.asked(T)
            assertEquals(Look.NOT_OPENED, look(T + COMES_UP_MS))
        }
    }

    @Test
    fun withTheScreenOffOrLockedMeanwhileNothingIsTold() {
        opening.asked(T)
        assertEquals(Look.NONE, look(T + COMES_UP_MS, screenOn = false))
        opening.asked(T)
        assertEquals(Look.NONE, look(T + COMES_UP_MS, locked = true))
        assertNull(opening.dueAt)
    }

    @Test
    fun aPhoneTooBusyToLookInTimeIsGivenOneMoreWait() {
        opening.asked(T)
        val late = T + COMES_UP_MS + LATE_MS + 1
        assertEquals(Look.WAIT, look(late))
        assertEquals(late + COMES_UP_MS, opening.dueAt)
        assertEquals("once only", Look.NOT_OPENED, look(late + COMES_UP_MS + LATE_MS + 1))
        opening.asked(T)
        assertEquals("the next page anew", Look.WAIT, look(late))
        opening.over()
        assertEquals(Look.NONE, look(late + COMES_UP_MS))
    }

    @Test
    fun thePermissionIsNamedWhereThePhonesSettingsHaveIt() {
        listOf("Xiaomi", "vivo", "OPPO").forEach { assertTrue(it, PageOpening.hasPopUpPermission(it)) }
        listOf("Google", "samsung", "HUAWEI", "OnePlus", "unknown", "").forEach { assertFalse(it, PageOpening.hasPopUpPermission(it)) }
    }

    private companion object {
        const val T = 10_000L
    }
}
