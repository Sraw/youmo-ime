/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.editing

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class FieldWrittenTest {

    private val written = FieldWritten().apply { focus("chat") }

    @Test
    fun whatIsWrittenIsHeldTillAsManyCodePointsAreDeleted() {
        written.committed("好的😀")
        written.deleted()
        written.backspace(2, 2)
        assertEquals(true, written.holds())
        // at the start of the text: nothing before the cursor to take
        written.backspace(0, 0)
        assertEquals(true, written.holds())
        written.deleted(9)
        assertEquals(false, written.holds())
        written.committed("好")
        assertEquals("deletions past the start are not owed", true, written.holds())
    }

    @Test
    fun aPairCommittedHoldsWhatIsBeforeTheCursor() {
        written.committed("（）", cursor = 1)
        written.deleted()
        assertEquals(false, written.holds())
    }

    @Test
    fun whatTheFieldShowsIsWhatIsHeld() {
        written.committed("一二三")
        written.shown("一")
        written.deleted()
        assertEquals(false, written.holds())
    }

    @Test
    fun aSelectionTakenLeavesNothingKnown() {
        for (take in listOf({ written.cut() }, { written.backspace(0, 1) })) {
            written.committed("好的")
            take()
            assertEquals(false, written.holds())
        }
    }

    @Test
    fun eachFieldHasItsOwnAndOnlyTheLastFewAreKept() {
        val small = FieldWritten(apps = 2)
        for (field in listOf("a", "b", "c")) {
            small.focus(field)
            small.committed("1")
        }
        assertEquals(listOf(false, true, true), listOf("a", "b", "c").map { small.focus(it); small.holds() })
    }

    @Test
    fun aSensitiveFieldKeepsNothing() {
        written.focus(null)
        written.committed("secret")
        assertEquals(false, written.holds())
        written.focus("chat")
        assertEquals(false, written.holds())
    }

    @Test
    fun theFieldsOfOneViewAreToldApartByWhatTheySayOfThemselves() {
        val chat = FieldWritten.field("app", 1, type = 1, name = null, hint = "Message")
        assertEquals(chat, FieldWritten.field("app", 1, type = 1, name = null, hint = "Message"))
        assertNotEquals(chat, FieldWritten.field("app", 1, type = 1, name = null, hint = "Search"))
        assertNotEquals(chat, FieldWritten.field("app", 1, type = 1, name = "q", hint = "Message"))
    }
}
