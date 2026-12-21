/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.Looper
import android.view.inputmethod.BaseInputConnection
import android.widget.EditText
import android.widget.TextView
import kotlinx.coroutines.CompletableDeferred
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CapabilityFlags
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.voice.VoiceSession
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** The field left while the talk's run is busy, and while an enhanced call still runs on its models. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceLeaveUatTest : VoiceTapUat() {

    // the run's pushes on a thread of their own, as on a phone: a push can then hold the run while the field is left
    private val runThread = Executors.newSingleThreadExecutor().also { e ->
        VoiceSession.thread = e
        restore += { e.shutdownNow() }
    }

    private fun settle() = repeat(SETTLE_ROUNDS) {
        runThread.submit {}.get(WAIT_S, TimeUnit.SECONDS)
        shadowOf(Looper.getMainLooper()).idle()
    }

    // the last segment's hypotheses being scored, the engine busy (its thread on the focus change): the run held past the leave's wait
    private fun busyClosing(raw: String, also: String): CompletableDeferred<Unit> {
        val gate = CompletableDeferred<Unit>()
        h.api.voiceGate = gate
        restore += { gate.complete(Unit) }
        voice.heard(raw, listOf(also))
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(WAIT_S)
        while (h.api.voiceWaiting.get() == 0 && System.nanoTime() < until) Thread.sleep(POLL_MS)
        assertTrue("the run asks the engine on the closing push", h.api.voiceWaiting.get() > 0)
        return gate
    }

    private fun EditText.composingSpan() = BaseInputConnection.getComposingSpanStart(text) to BaseInputConnection.getComposingSpanEnd(text)

    @Test
    @Uat("VO-30")
    fun leftWhileTheRunIsBusyWhatComposedIsTypedOnce() {
        allowMicrophone()
        h.start()
        val first = h.field
        tapMic()
        voice.hearing("明天下午")
        settle()
        assertEquals("明天下午", first.text.toString())
        val gate = busyClosing("明天下午三点开会", "明天下午三点开灰")
        h.start()
        assertEquals("typed in place of what composed, not erased", "明天下午", first.text.toString())
        assertEquals(-1 to -1, first.composingSpan())
        gate.complete(Unit)
        settle()
        h.advance(500)
        assertEquals("once: the run's own answer to the leave comes after the talk ended", "明天下午", first.text.toString())
        assertEquals("", text())
        assertEquals("what showed was typed: nothing lost to say", emptyList<String>(), noticed())
    }

    // nothing showed yet as the field went, so nothing is typed in either: not lost in silence
    @Test
    @Uat("VO-30", "VO-96")
    fun leftBeforeItsFirstTextThatIsSaidOnce() {
        val first = lateFirstText { h.start() }
        assertEquals("", first.text.toString())
        assertEquals("", text())
        assertTrue(noticed().toString(), string(R.string.voice_field_left) in noticed())
        h.advance(NOTICE_GONE_MS)
        assertEquals("once", emptyList<String>(), noticed())
    }

    @Test
    @Uat("VO-30", "VO-96")
    fun theKeyboardMadeAnewBeforeItsFirstTextThatIsSaid() {
        lateFirstText { h.inputView.remakeKeyboards(null, CapabilityFlags.DefaultFlags) }
        assertEquals("", text())
        assertTrue(noticed().toString(), string(R.string.voice_not_typed) in noticed())
        assertFalse(noticed().toString(), string(R.string.voice_field_left) in noticed())
    }

    private fun lateFirstText(leave: () -> Unit): EditText {
        allowMicrophone()
        h.start()
        val field = h.field
        tapMic()
        settle()
        val gate = busyClosing("明天下午三点开会", "明天下午三点开灰")
        leave()
        gate.complete(Unit)
        settle()
        h.advance(500)
        return field
    }

    private fun noticed(): List<String> =
        h.notice()?.contentView?.let { KeyboardHarness.all(it).filterIsInstance<TextView>().map { v -> v.text.toString() }.toList() }.orEmpty()

    @Test
    @Uat("VO-12")
    fun heldAndLeftWhileTheRunIsBusyWhatWasHeardIsTyped() {
        allowMicrophone()
        h.start()
        val first = h.field
        val space = h.keyNamed("space")
        h.finger(space, h.at(space)).also { h.advance(HOLD_MS) }
        voice.hearing("明天下午")
        settle()
        val gate = busyClosing("明天下午三点开会", "明天下午三点开灰")
        h.start()
        assertEquals("明天下午", first.text.toString())
        assertEquals(-1 to -1, first.composingSpan())
        gate.complete(Unit)
        settle()
        h.advance(500)
        assertEquals("明天下午", first.text.toString())
        assertEquals("", text())
    }

    @Test
    @Uat("VO-63")
    fun aFunCallRunningWhenTheTalkEndsHoldsTheModelsTillItReturns() {
        voice.install()
        voice.enhanced = true
        voice.slowFun = true
        allowMicrophone()
        h.start()
        tapMic()
        voice.heard("你好")
        h.advance(100)
        assertTrue("a call running on the models", voice.funHeld)
        h.start()
        h.advance(100)
        assertTrue("the running call told to stop", voice.aborts > 0)
        assertEquals("not let go under it", emptyList<String>(), voice.order)
        voice.answerHeld()
        h.advance(100)
        assertEquals(listOf("funText", "close"), voice.order)
    }

    companion object {
        private const val WAIT_S = 10L
        private const val POLL_MS = 5L
        private const val SETTLE_ROUNDS = 3
        private const val HOLD_MS = 700L
        private const val NOTICE_GONE_MS = 5000L
    }
}
