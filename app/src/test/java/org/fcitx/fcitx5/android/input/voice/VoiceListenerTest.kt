/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Handler
import android.os.Looper
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.ffi.RsEndMark
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunCall
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHeard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLabels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsMessage
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRunConfig
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSensitivity
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSegment
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTaken
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAnswer
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.RustVoiceRun
import org.fcitx.fcitx5.android.engine.rs.ffi.VoiceLanguage
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.math.sin

/** The executor where the run or the models throw: the talk ends saying so, the microphone stopped, the run let go. */
@RunWith(RobolectricTestRunner::class)
class VoiceListenerTest {

    private object Language : VoiceLanguage {
        override fun boundaries(texts: List<String>): Map<String, List<Int>> = emptyMap()
        override fun logProbs(texts: List<String>): List<Float>? = null
        override fun pick(text: String, before: String, blocked: List<String>): String? = null
        override fun stretches(texts: List<String>) = Unit
        override fun alike(text: String): List<String> = emptyList()
    }

    private class Models(val closeFails: Boolean = false, val vadThrows: Throwable? = null) : VoiceModels {
        var micStops = 0
        var closes = 0
        var aborts = 0
        override val enhanced = false
        override fun load(sink: VoiceSink) = Unit
        override fun startMicrophone(sink: VoiceSink) = Unit
        override fun stopMicrophone() {
            micStops++
        }
        // what the recognizer decodes next, on the next sound fed
        val decoded = ArrayDeque<RsVoiceEvent>()
        override fun vad(asks: List<RsVadAsk>) = asks.map { ask ->
            vadThrows?.let { throw it }
            val loud = ask.forSilero.any { it != 0f }
            RsVadAnswer(loud, ask.odds?.let { if (loud) SPEECH_ODDS else 0f })
        }
        override fun feed(samples: FloatArray) = decoded.toList().also { decoded.clear() }
        override fun finish(padding: Int) = emptyList<RsVoiceEvent>()
        override fun tag(text: IntArray): RsLabels? = null
        override fun decodeFun(call: RsFunCall, sink: VoiceSink) = Unit
        override fun abortFun() {
            aborts++
        }
        override fun close(calibration: RsCalibration?) {
            closes++
            if (closeFails) error("the calibration's file not written")
        }
    }

    private val config = RsRunConfig(asItGoes = false, composes = true, endMark = RsEndMark.AUTO, field = null, polishHinted = emptyList(), enhanced = false, sensitivity = RsSensitivity.NORMAL, marksAsSpaces = false)
    private val run = RustVoiceRun(config, Language, jni = false)
    private val shown = mutableListOf<RsVoiceOp>()
    private val out = object : VoiceListener.Out {
        override fun apply(op: RsVoiceOp) {
            shown += op
        }
        override fun interrupted() = Unit
    }

    // inline, counting each time the listener asks to drain
    private var drains = 0
    private val thread = Executor {
        drains++
        it.run()
    }

    private fun listener(models: Models) = VoiceListener(run, models, out, timed = false, thread, Handler(Looper.getMainLooper())) { 0L }

    @After
    fun letGo() = run.close()

    // speech fed, the recognizer answering [event] for it
    private fun heard(models: Models, listener: VoiceListener, event: RsVoiceEvent) {
        models.decoded += event
        repeat(SPEECH_BLOCKS) { listener.pcm(FloatArray(BLOCK) { SPEECH * sin(it * WAVE) }, 0L, 0L, 0L) }
    }

    @Test
    fun aLeaveThatCannotWaitDoesNotTypeAgainWhatTheAppTook() {
        val asking = CountDownLatch(1)
        val answer = CountDownLatch(1)
        // the closing segment's hypotheses scored while the engine is busy: the run held past the leave's wait
        val busy = object : VoiceLanguage by Language {
            override fun logProbs(texts: List<String>): List<Float>? {
                asking.countDown()
                answer.await(WAIT_S, TimeUnit.SECONDS)
                return null
            }
        }
        val run = RustVoiceRun(config, busy, jni = false)
        val pushes = Executors.newSingleThreadExecutor()
        try {
            val models = Models()
            val listener = VoiceListener(run, models, out, timed = false, pushes, Handler(Looper.getMainLooper())) { 0L }
            fun settled() = pushes.submit {}.get(WAIT_S, TimeUnit.SECONDS)
            listener.push(RsVoiceEvent.FieldInfo(sameField = true, password = false, ownsComposing = true))
            listener.push(RsVoiceEvent.Loaded(baseLoaded))
            heard(models, listener, RsVoiceEvent.Partial("明天下午"))
            settled()
            shadowOf(Looper.getMainLooper()).idle()
            assertTrue("composed: $shown", shown.any { it is RsVoiceOp.Compose })
            // the app sends what composed: nothing shown for it, yet leaving now types nothing
            listener.push(RsVoiceEvent.Taken(RsTaken.GONE))
            settled()
            val segment = RsSegment("明天下午三点开会", null)
            // in the tail: no sound's push (and its level) between the app taking it and the leave
            listener.push(RsVoiceEvent.Endpoint(segment, RsHeard(listOf(segment.text, "明天下午三点开灰"), listOf(0f, 0f), segment.text)))
            assertTrue("the run asks the engine", asking.await(WAIT_S, TimeUnit.SECONDS))
            val ops = listener.leave(FIELD).ops
            assertEquals("nothing typed again", emptyList<RsVoiceOp>(), ops.filterIsInstance<RsVoiceOp.Commit>())
        } finally {
            answer.countDown()
            pushes.shutdown()
            pushes.awaitTermination(WAIT_S, TimeUnit.SECONDS)
            run.close()
        }
    }

    @Test
    fun aPushThrowingOtherThanTheEnginesErrorEndsTheTalkAndTheExecutorGoesOn() {
        val models = Models()
        val listener = listener(models)
        // a push on a run let go throws IllegalStateException, as the JNI door's checks do
        run.close()
        listener.push(RsVoiceEvent.Tick(1))
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals("the microphone stopped", 1, models.micStops)
        assertEquals(listOf<RsVoiceOp>(RsVoiceOp.Stop(RsMessage.RecognitionFailed)), shown)
        assertEquals(1, models.closes)
        assertEquals("a Fun call under way told to stop", 1, models.aborts)
        val before = drains
        listener.push(RsVoiceEvent.Tick(2))
        assertEquals("later pushes still drained", before + 1, drains)
    }

    @Test
    fun aModelThrowingAnErrorEndsTheTalkNotTheProcess() {
        val models = Models(vadThrows = OutOfMemoryError("silero"))
        val listener = listener(models)
        listener.push(RsVoiceEvent.Loaded(baseLoaded))
        listener.pcm(FloatArray(BLOCK) { SPEECH * sin(it * WAVE) }, 0L, 0L, 0L)
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(RsVoiceOp.Stop(RsMessage.RecognitionFailed), shown.last())
        assertEquals(1, models.closes)
    }

    @Test
    fun whatLeavingAnswersIsHandedBackNotShownAgain() {
        val models = Models()
        val listener = listener(models)
        listener.push(RsVoiceEvent.FieldInfo(sameField = true, password = false, ownsComposing = true))
        listener.push(RsVoiceEvent.Loaded(baseLoaded))
        heard(models, listener, RsVoiceEvent.Partial("明天下午"))
        shadowOf(Looper.getMainLooper()).idle()
        val before = shown.toList()
        val ops = listener.leave(FIELD).ops
        assertTrue("the talk ends: $ops", ops.any { it is RsVoiceOp.Stop })
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals("done by the caller only", before, shown)
    }

    @Test
    fun theModelsFailingToCloseStillLetTheRunGo() {
        val models = Models(closeFails = true)
        val listener = listener(models)
        listener.push(RsVoiceEvent.Failed(RsFailure.NO_MODEL))
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(1, models.closes)
        assertEquals(RsVoiceOp.Stop(RsMessage.NoModel), shown.last())
        assertThrows("the run let go", IllegalStateException::class.java) { run.over }
    }

    private companion object {
        const val WAIT_S = 10L
        const val BLOCK = 1600
        const val SPEECH_BLOCKS = 3
        const val SPEECH = 0.1f
        const val WAVE = 0.3f
        const val SPEECH_ODDS = 0.9f
        val baseLoaded = RsLoaded(
            RsVoiceEngine.BASE, null, funMarksStrip = false, units = false, writing = emptyList(), homophones = null,
            blocked = emptyList(), held = emptyList(), calibration = RsCalibration(0.0, 0.0, 0.0, 0),
        )
    }
}

// the talk's own, still
private val FIELD = RsVoiceEvent.FieldInfo(sameField = true, password = false, ownsComposing = true)
