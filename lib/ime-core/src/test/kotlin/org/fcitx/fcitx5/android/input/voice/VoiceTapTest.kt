/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.voice.VoiceTap.Act
import org.fcitx.fcitx5.android.input.voice.VoiceTap.Press
import org.fcitx.fcitx5.android.input.voice.VoiceTap.State
import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceTapTest {

    // [press] on a talk in [state]: what it does, and the state after
    private fun on(state: State, press: Press): Pair<Act, State> {
        val tap = VoiceTap()
        when (state) {
            State.LISTENING -> {}
            State.STOPPING -> tap.press(Press.QUIET)
            State.OVER -> tap.ended()
        }
        assertEquals(state, tap.state)
        return tap.press(press) to tap.state
    }

    // tapped: what shows typed at once, the talk saying when it is over; a minute's quiet still waits for the rest
    @Test
    @Uat("VO-78")
    fun whileListeningATapTypesWhatShowsTheQuietStops() {
        for (press in listOf(Press.MIC, Press.MASK, Press.OUTSIDE)) {
            assertEquals(press.name, Act.TYPE_SHOWN to State.STOPPING, on(State.LISTENING, press))
        }
        assertEquals(Act.STOP to State.STOPPING, on(State.LISTENING, Press.QUIET))
    }

    @Test
    fun anotherFieldTypesAtOnce() {
        assertEquals(Act.TYPE_NOW to State.OVER, on(State.LISTENING, Press.INPUT_ENDED))
        assertEquals(Act.TYPE_NOW to State.OVER, on(State.STOPPING, Press.INPUT_ENDED))
    }

    @Test
    fun theKeyboardHiddenStopsAndWaitsForTheRest() {
        assertEquals(Act.HIDE to State.STOPPING, on(State.LISTENING, Press.HIDDEN))
        // stopping already: the tail runs on, what is left still typed straight in
        assertEquals(Act.HIDE to State.STOPPING, on(State.STOPPING, Press.HIDDEN))
        // hidden, then another field before it was recognized: typed at once
        val tap = VoiceTap()
        tap.press(Press.HIDDEN)
        assertEquals(Act.TYPE_NOW, tap.press(Press.INPUT_ENDED))
        // or tapped with the models still loading, then another field
        val loading = VoiceTap()
        loading.press(Press.MIC)
        assertEquals(Act.TYPE_NOW, loading.press(Press.INPUT_ENDED))
    }

    @Test
    fun aPressWhileStoppingEndsTheTailTheQuietNothing() {
        for (press in listOf(Press.MIC, Press.MASK, Press.OUTSIDE)) {
            assertEquals(press.name, Act.CUT to State.STOPPING, on(State.STOPPING, press))
        }
        assertEquals(Act.NONE to State.STOPPING, on(State.STOPPING, Press.QUIET))
    }

    @Test
    fun overNothingActs() {
        for (press in Press.entries) assertEquals(press.name, Act.NONE to State.OVER, on(State.OVER, press))
    }

    // a call ringing, an alarm: what comes next is not speech
    @Test
    fun anInterruptionStopsWithNoTail() = assertRows(
        "listening: stopped now, the ring not recorded" to {
            assertEquals(Act.STOP_NOW to State.STOPPING, on(State.LISTENING, Press.INTERRUPTED))
        },
        "stopping already: the tail ends now" to {
            assertEquals(Act.CUT to State.STOPPING, on(State.STOPPING, Press.INTERRUPTED))
        },
        "a tap after it ends what is left at once, not a stop the second tap would" to {
            val tap = VoiceTap()
            tap.press(Press.INTERRUPTED)
            assertEquals(Act.CUT, tap.press(Press.MIC))
        },
    )
}
