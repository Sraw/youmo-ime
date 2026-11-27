/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.Manifest
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.voice.funasr.FunNotice
import org.fcitx.fcitx5.android.uat.FakeRecognizer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The enhanced voice's session: its notices and its own give-up, through the real VoiceSession and hold card. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceFunUatTest {

    private val voice = FakeRecognizer()

    @After
    fun close() {
        VoiceSession.listening = null
    }

    private fun hold(test: KeyboardHarness.(shown: () -> List<String>, lift: () -> Unit) -> Unit) {
        VoiceSession.listening = { events, _ -> voice.also { v -> v.events = events } }
        KeyboardHarness().use { h ->
            h.start()
            shadowOf(RuntimeEnvironment.getApplication()).grantPermissions(Manifest.permission.RECORD_AUDIO)
            val space = h.keyNamed("space")
            val f = h.finger(space, h.at(space)).also { h.advance(700) }
            h.test(
                { KeyboardHarness.all(h.service.window.window!!.decorView).filterIsInstance<TextView>().filter { h.shown(it) }.map { it.text.toString() }.toList() },
                { f.up(h.at(h.keyNamed("space"))) },
            )
        }
    }

    @Test
    @Uat("VO-62")
    fun itsNoticesShowAndFallingTooFarBehindStopsTheMicrophone() = hold { shown, lift ->
        voice.notice(FunNotice.HOT)
        assertTrue(shown().toString(), service.getString(R.string.voice_fun_hot) in shown())
        voice.said += "你好"
        voice.held = true
        voice.notice(FunNotice.STOPPED)
        assertEquals("the microphone stopped as for a call", 1, voice.finishes)
        assertTrue(voice.cuts > 0)
        assertTrue(shown().toString(), service.getString(R.string.voice_fun_stopped) in shown())
        advance(100)
        lift()
        advance(300)
        assertEquals("你好", field.text.toString())
        assertEquals("typed once, the lift after it taken as nothing", 1, voice.finishes)
    }

    // 15 s from its last final text, not from the lift; once it gave up, a stuck end is cut short as the basic voice's
    @Test
    @Uat("VO-63")
    fun itIsGivenUpByItsOwnClock() = hold { shown, lift ->
        voice.heard("今天天气，")
        advance(100)
        voice.held = true
        voice.stuck = true
        voice.overdue = false
        lift()
        advance(30_000)
        assertFalse("still recognizing: its blocks keep coming", service.getString(R.string.voice_tap_cut_short) in shown())
        assertTrue(voice.overdueAsked > 1)
        voice.overdue = true
        advance(1_100)
        assertFalse("it gave up and types what is final", service.getString(R.string.voice_tap_cut_short) in shown())
        advance(15_100)
        assertEquals("今天天气", field.text.toString())
        assertTrue(shown().toString(), service.getString(R.string.voice_tap_cut_short) in shown())
    }

    // never told to talk before the models are in, the microphone on or not; the sound kept from the press all the same
    @Test
    @Uat("VO-65")
    fun whileTheModelsLoadTheCardSaysLoadingThenListening() {
        voice.warm = false
        hold { shown, lift ->
            voice.loading()
            advance(16)
            assertTrue(shown().toString(), service.getString(R.string.voice_hold_loading) in shown())
            voice.on()
            advance(16)
            assertTrue(shown().toString(), service.getString(R.string.voice_hold_loading) in shown())
            assertFalse(shown().toString(), service.getString(R.string.voice_hold_listening) in shown())
            voice.loaded()
            advance(16)
            assertTrue(shown().toString(), service.getString(R.string.voice_hold_listening) in shown())
            assertFalse(shown().toString(), service.getString(R.string.voice_hold_loading) in shown())
            voice.said += "你好"
            lift()
            advance(300)
            assertEquals("你好", field.text.toString())
        }
    }
}
