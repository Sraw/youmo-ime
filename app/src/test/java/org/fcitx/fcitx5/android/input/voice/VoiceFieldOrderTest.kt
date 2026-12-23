/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.inputmethodservice.InputMethodService
import android.os.Looper
import android.text.InputType
import kotlinx.coroutines.CompletableDeferred
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.uat.VoiceTapUat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** What a talk recognized, its field restarted, sent from or left before the text got there: typed once, or offered. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceFieldOrderTest : VoiceTapUat() {

    private val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD

    private fun offered(text: String) = h.service.getString(R.string.left_unwritten, text) in h.noticeTexts()

    private fun inputRequested(on: Boolean) =
        InputMethodService::class.java.getDeclaredField("mShowInputRequested").apply { isAccessible = true }.setBoolean(h.service, on)

    /** The run's thread, its work kept waiting while [held], as behind a chunk's decoding. */
    private class RunThread : Executor {
        var held = false
        private val waiting = ArrayDeque<Runnable>()

        override fun execute(r: Runnable) {
            if (held) waiting += r else r.run()
        }

        fun go() {
            held = false
            while (waiting.isNotEmpty()) waiting.removeFirst().run()
        }
    }

    // hidden, the page's next box starts and the last of the talk is recognized before anything tells of the box
    @Test
    @Uat("VO-30")
    fun hiddenWhatIsRecognizedJustAfterAnotherBoxStartedIsNotTypedThere() {
        allowMicrophone()
        for ((type, offers) in listOf(password to false, InputType.TYPE_CLASS_TEXT to true)) {
            h.start(fieldId = -1)
            tapMic()
            voice.heard("你好")
            h.advance(100)
            voice.held = true
            h.hide()
            h.service.onWindowHidden()
            // the framework starts no input view with the next box
            inputRequested(false)
            h.advance(100)
            assertEquals("", text())
            h.restart(inputType = type) {
                voice.release()
                // no time passes: the session's tick has not looked at the field
                shadowOf(Looper.getMainLooper()).idle()
                assertEquals("$type", "", text())
            }
            inputRequested(true)
            h.service.onWindowShown()
            h.advance(500)
            assertFalse(talking)
            assertEquals("$type", "" to offers, text() to offered("你好"))
        }
    }

    // sent as the next words were recognized and not shown yet
    @Test
    @Uat("VO-29")
    fun wordsNotShownAsTheAppSentTheTextComeAloneAfterIt() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.hearing("今天天气")
        h.advance(100)
        assertEquals("今天天气", text())
        voice.hearing("今天天气不错")
        h.field.text.clear()
        // before the main thread shows them
        h.service.onUpdateSelection(4, 4, 0, 0, -1, -1)
        h.advance(10)
        assertEquals("不错", text())
        voice.hearing("今天天气不错啊")
        h.advance(100)
        assertEquals("不错啊", text())
        tapMic()
        h.advance(100)
        assertEquals("不错啊。", text())
        assertFalse(talking)
    }

    // sent once the talk's last text was answered, before the main thread had it
    @Test
    @Uat("VO-29")
    fun theEndsTextAnsweredAsTheAppSentTheRestTypesOnlyWhatHadNotShown() {
        allowMicrophone()
        for ((last, typed) in listOf("今天天气" to "", "今天天气不错" to "不错")) {
            h.start(MULTI_LINE)
            tapMic()
            voice.hearing("今天天气")
            h.advance(100)
            assertEquals("今天天气", text())
            voice.held = true
            // stopped by the minute's quiet: the tail recognized, not what shows typed
            h.advance(VoiceTap.QUIET_MS + 100)
            assertTrue(talking)
            voice.said += last
            voice.release()
            h.field.text.clear()
            h.service.onUpdateSelection(4, 4, 0, 0, -1, -1)
            h.advance(500)
            assertFalse(talking)
            assertEquals(last, typed, text())
        }
    }

    // the field cleared, then left, all within one chunk's decoding
    @Test
    @Uat("VO-29", "VO-30")
    fun sentAndLeftWhileTheRunDecodesItIsNeitherTypedAgainNorOffered() {
        allowMicrophone()
        val run = RunThread()
        VoiceSession.thread = run
        h.start(fieldId = 1)
        val first = h.field
        tapMic()
        voice.hearing("你好")
        h.advance(100)
        assertEquals("你好", text())
        run.held = true
        first.text.clear()
        h.idle()
        // longer than the session's tick
        h.advance(200)
        h.start(fieldId = 2)
        h.advance(500)
        run.go()
        h.advance(500)
        assertEquals("" to "", first.text.toString() to text())
        assertEquals(emptyList<String>(), h.noticeTexts())
        assertFalse(talking)
    }

    // the run asking the engine past the leave's wait, nothing shown yet, and the box another already
    @Test
    @Uat("VO-30")
    fun firstWordsLateForABoxAlreadyReplacedAreOfferedButNotPastAPassword() {
        allowMicrophone()
        val thread = Executors.newSingleThreadExecutor()
        restore += { thread.shutdownNow() }
        VoiceSession.thread = thread
        fun settle() = repeat(3) {
            thread.submit {}.get(WAIT_S, TimeUnit.SECONDS)
            shadowOf(Looper.getMainLooper()).idle()
        }
        // [next]: the boxes after the one talked in
        fun row(vararg next: Int, offers: Boolean): () -> Unit = {
            h.start(fieldId = -1)
            tapMic()
            settle()
            val gate = CompletableDeferred<Unit>()
            h.api.voiceGate = gate
            try {
                voice.heard("明天下午三点开会", listOf("明天下午三点开灰"))
                val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(WAIT_S)
                while (h.api.voiceWaiting.get() == 0 && System.nanoTime() < until) Thread.sleep(5)
                assertTrue("the run asks the engine", h.api.voiceWaiting.get() > 0)
                for (type in next) {
                    h.restart(inputType = type)
                    assertFalse(talking)
                }
            } finally {
                gate.complete(Unit)
            }
            settle()
            h.advance(500)
            assertEquals("", text())
            assertEquals("${h.noticeTexts()}", offers, h.noticeTexts().any { "明天下午三点开" in it })
            if (offers) assertFalse(string(R.string.voice_field_left) in h.noticeTexts())
        }
        assertRows(
            "a password, then another box: not offered past it" to row(password, InputType.TYPE_CLASS_TEXT, offers = false),
            "another box: offered there" to row(InputType.TYPE_CLASS_TEXT, offers = true),
        )
    }

    // the talk over, its last text posted behind fcitx, [shown] of it composing
    private fun posted(text: String, shown: String) {
        h.service.watchVoice(null)
        assertTrue(h.service.composeVoice(shown))
        // the app tells of it before what it does next
        h.idle()
        h.service.commitOverEngine(text, voice = true)
    }

    // fcitx busy with a job before the one posted, till completed
    private fun fcitxHeld() = CompletableDeferred<Unit>().also {
        h.api.starting = it
        restore += { it.complete(Unit) }
    }

    // by its view's id the same field; with none, a page's next box, what composed staying in the last as text
    @Test
    @Uat("VO-30")
    fun postedThenInputRestartedItIsInOnceAndOnlyWhatHadNotShownIsOffered() {
        fun row(fieldId: Int, text: String, inField: String, offers: String? = null): () -> Unit = {
            h.start(fieldId = fieldId)
            posted(text, shown = "你好")
            h.restart()
            h.advance(500)
            assertEquals(inField to offers?.let { h.service.getString(R.string.left_unwritten, it) }, text() to h.noticeTexts().firstOrNull())
        }
        assertRows(
            "the same field: it goes in" to row(fieldId = 7, "你好。", inField = "你好。"),
            "its box left with what composed: nothing to offer" to row(fieldId = -1, "你好。", inField = "你好"),
            "its box left, more recognized than showed: that is offered" to row(fieldId = -1, "你好世界。", inField = "你好", offers = "世界。"),
        )
    }

    @Test
    @Uat("VO-30")
    fun postedThenAnotherFieldItIsOfferedThereButAPassword() {
        for ((type, offers) in listOf(password to false, InputType.TYPE_CLASS_TEXT to true)) {
            h.start(fieldId = 7)
            val first = h.field
            // starting a field here runs the main thread's queue: the text would be in the first before the other starts
            val fcitx = fcitxHeld()
            posted("你好。", shown = "你好")
            h.start(inputType = type, fieldId = 8)
            fcitx.complete(Unit)
            h.advance(500)
            assertEquals("$type", "" to "", first.text.toString() to text())
            assertEquals("$type", offers, offered("你好。"))
        }
    }

    // fcitx's turn over, the text on its way back to the main thread as the page's next box starts
    @Test
    @Uat("VO-30")
    fun postedAndPastFcitxThenAnotherFieldItIsOfferedThereButAPassword() {
        for ((type, offers) in listOf(password to false, InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS to true)) {
            h.start(fieldId = -1)
            h.service.watchVoice(null)
            h.service.commitOverEngine("你好。", voice = true)
            h.restart(inputType = type)
            h.advance(500)
            assertEquals("$type", "", text())
            assertEquals("$type", offers, offered("你好。"))
        }
    }

    // the box emptied before the engine's turn
    @Test
    @Uat("VO-29")
    fun postedThenTheBoxEmptiedItIsTypedOnlyIfItWasNotWhatWasSent() {
        fun row(typed: String, next: () -> Unit): () -> Unit = {
            h.start(MULTI_LINE)
            val fcitx = fcitxHeld()
            posted("你好。", shown = "你好")
            next()
            h.field.text.clear()
            h.idle()
            fcitx.complete(Unit)
            h.advance(500)
            assertEquals(typed, text())
        }
        assertRows(
            "no talk since" to row(typed = "") {},
            "the next talk begun, nothing of it showing" to row(typed = "") { h.service.watchVoice {} },
            "the next talk's words sent, not the posted ones" to row(typed = "你好。") {
                h.service.watchVoice {}
                h.service.composeVoice("再见")
                h.idle()
            },
        )
    }

    private companion object {
        const val WAIT_S = 10L
    }
}
