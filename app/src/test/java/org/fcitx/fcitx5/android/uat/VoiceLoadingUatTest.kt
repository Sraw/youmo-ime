/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The talk ended, or its field left, with the speech models not read in yet: the same of both engines. */
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceLoadingUatTest(private val enhanced: Boolean) : VoiceTapUat() {

    private val recognizing get() = string(R.string.voice_hold_recognizing) in shown()

    // said with the models still on their way
    private fun saidWhileLoading(begin: () -> Unit) {
        voice.enhanced = enhanced
        voice.modelsIn = false
        allowMicrophone()
        h.start(MULTI_LINE)
        begin()
        voice.loading()
        // over 2 s: the enhanced voice recognizes nothing shorter before the stop
        repeat(3) { voice.hearing("我们走吧") }
        h.advance(100)
        assertTrue(shown().toString(), string(R.string.voice_hold_loading) in shown())
    }

    private fun assertTyped() {
        h.advance(1000)
        assertTrue(text(), text().startsWith("我们走吧"))
        assertFalse(shown().toString(), string(R.string.voice_hold_nothing) in shown())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-95")
    fun tappedWhileLoadingWhatWasSaidIsRecognizedOnceTheModelsAreIn() {
        saidWhileLoading(::tapMic)
        tapMic()
        assertTrue(shown().toString(), recognizing)
        assertTrue(talking)
        h.advance(3000)
        assertEquals("", text())
        voice.loaded()
        assertTyped()
    }

    @Test
    @Uat("VO-95")
    fun tappedJustAfterTheModelsCameWhatWasSaidBeforeIsTyped() {
        saidWhileLoading(::tapMic)
        // its first recognition still under way at the tap
        voice.slowFun = true
        voice.loaded()
        tapMic()
        voice.slowFun = false
        repeat(3) { voice.answerHeld() }
        assertTyped()
    }

    @Test
    @Uat("VO-95")
    fun theSpaceLetGoWhileLoadingTypesWhatWasSaid() {
        lateinit var finger: KeyboardHarness.Finger
        saidWhileLoading {
            val space = h.keyNamed("space")
            finger = h.finger(space, h.at(space))
            h.advance(700)
        }
        finger.up(h.at(h.keyNamed("space")))
        h.advance(100)
        assertTrue(shown().toString(), recognizing)
        voice.loaded()
        assertTyped()
    }

    @Test
    @Uat("VO-95")
    fun theModelsNeverComingIsSaidNotThatNothingWasHeard() {
        saidWhileLoading(::tapMic)
        tapMic()
        h.advance(15_100)
        assertTrue(shown().toString(), string(R.string.voice_no_model) in shown())
        assertFalse(talking)
        assertEquals("", text())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-96")
    fun anotherFieldWhileLoadingSaysTheTalkWasDropped() {
        for (stopped in listOf(false, true)) {
            saidWhileLoading(::tapMic)
            if (stopped) tapMic()
            val first = h.field
            h.start(MULTI_LINE)
            h.advance(500)
            assertEquals("", first.text.toString())
            assertTrue("stopped $stopped: ${noticed()}", string(R.string.voice_field_left) in noticed())
            voice.loaded()
            h.advance(1000)
            assertEquals("", text())
            assertFalse(talking)
            assertNull(mask())
            // the notice gone before the next
            h.advance(10_000)
        }
    }

    // the field finishes first, the keyboard's window a moment after it
    @Test
    @Uat("VO-96")
    fun homeWhileLoadingItIsSaidWhenAKeyboardNextShows() {
        saidWhileLoading(::tapMic)
        h.service.onFinishInputView(true)
        h.service.onFinishInput()
        h.advance(100)
        h.service.onWindowHidden()
        h.advance(1000)
        assertEquals(emptyList<String>(), noticed())
        h.start(MULTI_LINE)
        h.service.onWindowShown()
        h.advance(100)
        assertTrue(noticed().toString(), string(R.string.voice_field_left) in noticed())
        assertEquals("", text())
    }

    // the mic tapped by mistake
    @Test
    @Uat("VO-96")
    fun nothingSaidWhileLoadingNothingIsSaidOfIt() {
        voice.enhanced = enhanced
        voice.modelsIn = false
        voice.warm = false
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.loading()
        voice.silent()
        h.advance(100)
        h.start(MULTI_LINE)
        h.advance(500)
        assertFalse(talking)
        assertEquals(emptyList<String>(), noticed())
    }

    @Test
    @Uat("VO-96")
    fun hoursLaterItIsSaidNoMore() {
        saidWhileLoading(::tapMic)
        h.service.onFinishInputView(true)
        h.service.onFinishInput()
        h.service.onWindowHidden()
        h.advance(6 * 60_000)
        h.start(MULTI_LINE)
        h.service.onWindowShown()
        h.advance(100)
        assertEquals(emptyList<String>(), noticed())
    }

    // a theme changed, the screen turned: the field is still the one talked into
    @Test
    @Uat("VO-96")
    fun theKeyboardMadeAnewWhileLoadingDoesNotSayTheFieldWasLeft() {
        saidWhileLoading(::tapMic)
        h.inputView.remakeKeyboards(null, CapabilityFlags.DefaultFlags)
        h.advance(500)
        assertFalse(talking)
        assertEquals("", text())
        assertTrue(noticed().toString(), string(R.string.voice_not_typed) in noticed())
        assertFalse(noticed().toString(), string(R.string.voice_field_left) in noticed())
    }

    private fun noticed(): List<String> = h.notice()?.contentView?.let { KeyboardHarness.all(it).filterIsInstance<TextView>().map { v -> v.text.toString() }.toList() }.orEmpty()

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "enhanced {0}")
        fun engines() = listOf(false, true)
    }
}
