/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.guide.GuidePolicy.Entry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The lifecycle's events as MainActivity forwards them; MainActivityGuideTest runs the same on the activity. */
class GuideOpeningTest {

    private fun resumedOnce() = GuideOpening().also { it.resumed() }

    @Test
    fun whenItDecides() = assertRows(
        "an opening decides once, by how it came" to {
            val o = GuideOpening(Entry.KEYBOARD_ROUTE)
            assertEquals(Entry.KEYBOARD_ROUTE, o.resumed())
            assertNull(o.resumed())
        },
        "left and come back (Home, the recent apps): decided again, as the launcher's" to {
            val o = GuideOpening(Entry.PACK_GATE).also { it.resumed() }
            assertEquals("left", o.userLeft())
            o.restarted()
            assertEquals(Entry.LAUNCHER, o.resumed())
        },
        "back from a picker or the system's settings a page opened: nothing over that page" to {
            val o = resumedOnce()
            o.opened()
            assertEquals("page opened", o.userLeft())
            o.restarted()
            assertNull(o.resumed())
        },
        "a permission's dialog over it, paused not stopped: no leave" to {
            val o = resumedOnce()
            o.userLeft()
            assertNull(o.resumed())
            o.restarted()
            assertNull(o.resumed())
        },
        "a page that could not open is no page opened" to {
            val o = resumedOnce()
            o.opened()
            o.notOpened()
            assertEquals("left", o.userLeft())
            o.restarted()
            assertEquals(Entry.LAUNCHER, o.resumed())
        },
        "an intent to the open activity decides at the next resume, by its entry" to {
            val o = resumedOnce()
            o.newIntent(Entry.KEYBOARD_ROUTE)
            assertEquals(Entry.KEYBOARD_ROUTE, o.resumed())
        },
    )

    @Test
    fun aRotation() = assertRows(
        "the page in use keeps nothing to decide" to {
            assertFalse(resumedOnce().saved(reading = false))
            assertNull(GuideOpening(decide = false).resumed())
        },
        "an engine read the home page waited for is asked again by the new one" to {
            assertTrue(resumedOnce().saved(reading = true))
            assertEquals(Entry.LAUNCHER, GuideOpening(decide = true).resumed())
            assertNull(resumedOnce().paused(changingConfigurations = true))
        },
        "turned while away, or before its first resume: decided when back" to {
            assertTrue(resumedOnce().also { it.userLeft() }.saved(reading = false))
            assertTrue(GuideOpening().saved(reading = false))
        },
    )

    @Test
    fun theEnginesAnswer() = assertRows(
        "shown while in front" to { assertTrue(resumedOnce().answered(started = true, changingConfigurations = false)) },
        "dropped once a page was opened, though Android said no leave" to {
            val o = resumedOnce()
            o.opened()
            assertFalse(o.answered(started = true, changingConfigurations = false))
        },
        "dropped when stopped or being turned" to {
            assertFalse(resumedOnce().answered(started = false, changingConfigurations = false))
            assertFalse(resumedOnce().answered(started = true, changingConfigurations = true))
        },
        "a pause other than a rotation's drops the read" to {
            assertEquals("not resumed", resumedOnce().paused(changingConfigurations = false))
        },
    )
}
