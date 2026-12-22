/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.host.HostEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A held ⌫ reads the field for a sum once, after its last repeat; a single one at once (ToolbarUatTest's TB-25). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class BackspaceSumHostTest {

    private fun KeyboardHarness.offers(result: String) =
        KeyboardHarness.all(inputView).any { shown(it) && it is TextView && it.text.toString() == result }

    private fun KeyboardHarness.backspace() {
        emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_BackSpace, KeyStates.Virtual.states.toInt(), 0, false, 0))
    }

    private fun KeyboardHarness.held(text: String, presses: Int) {
        field.setText(text)
        field.setSelection(text.length)
        idle()
        repeat(presses) {
            if (it > 0) advance(50)
            backspace()
        }
    }

    @Uat("TB-25")
    @Test
    fun aHeldBackspaceOffersTheSumItStopsAt() = KeyboardHarness(im = KeyboardHarness.ENGLISH).use { h ->
        h.start()
        h.held("3+3456", 3)
        assertEquals("3+3", h.field.text.toString())
        assertFalse("not read at each repeat", h.offers("6"))
        h.advance(300)
        assertTrue(h.texts().toString(), h.offers("6"))
    }

    // the offer comes after the field's report of the deletion: the next deletion's is not one of a key typed before it
    @Uat("TB-25")
    @Test
    fun aSumDeletedPastGoes() = KeyboardHarness(im = KeyboardHarness.ENGLISH).use { h ->
        h.start()
        h.held("3+3456", 3)
        h.advance(300)
        assertTrue(h.texts().toString(), h.offers("6"))
        for (left in listOf("3+", "3", "")) {
            h.backspace()
            h.advance(300)
            assertEquals(left, h.field.text.toString())
            assertFalse("over '$left'", h.offers("6"))
        }
    }

    // an app busy tells once of all that came meanwhile, a place before the sum's end as a late report's is
    @Uat("TB-25")
    @Test
    fun aSumDeletedPastBeforeItsReportGoes() = KeyboardHarness(im = KeyboardHarness.ENGLISH).use { h ->
        h.start()
        h.selectionLags = true
        "3+3".forEach { h.emit(HostEvent.Commit("$it", -1)) }
        assertTrue(h.texts().toString(), h.offers("6"))
        h.backspace()
        h.selectionLags = false
        h.advance(300)
        assertEquals("3+", h.field.text.toString())
        assertFalse(h.offers("6"))
    }

    // three deletions told one by one: the first two are of places the sum's end is past
    @Uat("TB-25")
    @Test
    fun aSumIsOfferedOnceTheLastDeletionIsReported() = KeyboardHarness(im = KeyboardHarness.ENGLISH).use { h ->
        h.start()
        h.held("3+3456", 0)
        h.selectionLags = true
        repeat(3) {
            h.advance(1_000)
            h.backspace()
        }
        assertEquals("3+3", h.field.text.toString())
        for (at in listOf(5, 4)) {
            h.service.onUpdateSelection(at + 1, at + 1, at, at, -1, -1)
            h.idle()
            assertFalse("told $at", h.offers("6"))
        }
        h.service.onUpdateSelection(4, 4, 3, 3, -1, -1)
        h.idle()
        assertTrue(h.texts().toString(), h.offers("6"))
    }

    // 3 is passed as it is typed and again as the 4 goes: only the second is the sum's end
    @Uat("TB-25")
    @Test
    fun aSumsEndPassedOnTheWayIsNotTheLast() = KeyboardHarness(im = KeyboardHarness.ENGLISH).use { h ->
        h.start()
        h.selectionLags = true
        "3+34".forEach { h.emit(HostEvent.Commit("$it", -1)) }
        h.backspace()
        assertEquals("3+3", h.field.text.toString())
        var was = 0
        for (at in listOf(1, 2, 3, 4, 3)) {
            h.service.onUpdateSelection(was, was, at, at, -1, -1)
            h.idle()
            was = at
        }
        assertTrue(h.texts().toString(), h.offers("6"))
    }

    @Uat("TB-25")
    @Test
    fun aFieldLeftMeanwhileOffersNothingInTheNext() = KeyboardHarness(im = KeyboardHarness.ENGLISH).use { h ->
        h.start()
        h.held("3+3456", 3)
        h.start(prefill = {
            it.setText("5+5=")
            it.setSelection(4)
        })
        h.advance(300)
        assertFalse(h.offers("10"))
    }
}
