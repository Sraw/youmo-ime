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

    private val voice = FakeRecognizer().also { it.enhanced = true }

    @After
    fun close() {
        FakeRecognizer.uninstall()
    }

    private fun hold(test: KeyboardHarness.(shown: () -> List<String>, lift: () -> Unit) -> Unit) {
        voice.install()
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
        voice.hot()
        advance(16)
        assertTrue(shown().toString(), service.getString(R.string.voice_fun_hot) in shown())
        // its calls not coming back while a minute's speech closes block after block: once one does, it is that far behind
        voice.stuck = true
        voice.hearing("你好")
        voice.talkFor(70)
        voice.answerHeld()
        advance(100)
        assertEquals("the microphone stopped as for a call", 1, voice.finishes)
        assertTrue(voice.cuts > 0)
        assertTrue(shown().toString(), service.getString(R.string.voice_fun_stopped) in shown())
        lift()
        voice.stuck = false
        voice.release()
        advance(300)
        assertEquals("你好", field.text.toString())
        assertEquals("typed once, the lift after it taken as nothing", 1, voice.finishes)
    }

    // its call aborted at the give-up never coming back either: the session waits 15 s more, then types what is final, cut short
    @Test
    @Uat("VO-63")
    fun itIsGivenUpByItsOwnClock() = hold { shown, lift ->
        voice.heard("今天天气，")
        advance(100)
        voice.stuck = true
        voice.slowFun = true
        voice.hearing("很好")
        lift()
        advance(10_000)
        assertFalse("still recognizing", service.getString(R.string.voice_tap_cut_short) in shown())
        advance(19_000)
        assertFalse("given up at 15 s, waited for 15 s more", service.getString(R.string.voice_tap_cut_short) in shown())
        assertEquals(0, voice.closes)
        advance(2_100)
        assertEquals("今天天气", field.text.toString())
        assertTrue(shown().toString(), service.getString(R.string.voice_tap_cut_short) in shown())
    }

    // 15 s from its last final text, not from the lift: blocks still coming back long after it are waited for
    @Test
    @Uat("VO-63")
    fun itsClockRunsFromTheLastFinalTextNotTheLift() = hold { shown, lift ->
        voice.heard("今天天气，")
        advance(100)
        voice.stuck = true
        voice.slowFun = true
        voice.heard("很好，")
        voice.heard("我们，")
        voice.heard("出去玩")
        lift()
        // the third block's call left running: the talk's work not done
        repeat(2) {
            advance(10_000)
            voice.answerHeld()
        }
        advance(14_000)
        assertFalse("its last final text 14 s ago", service.getString(R.string.voice_tap_cut_short) in shown())
        assertEquals(0, voice.closes)
        advance(15_000)
        assertFalse("given up 15 s after it, waited for 15 s more", service.getString(R.string.voice_tap_cut_short) in shown())
        assertEquals(0, voice.closes)
        advance(2_100)
        assertTrue(shown().toString(), service.getString(R.string.voice_tap_cut_short) in shown())
        assertEquals("今天天气，很好，我们，出去玩", field.text.toString())
    }

    // never told to talk before the models are in, the microphone on or not; the sound kept from the press all the same
    @Test
    @Uat("VO-65")
    fun whileTheModelsLoadTheCardSaysLoadingThenListening() {
        voice.warm = false
        voice.modelsIn = false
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
