/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Handler
import android.os.Looper
import org.fcitx.fcitx5.android.engine.rs.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.RsEndMark
import org.fcitx.fcitx5.android.engine.rs.RsFailure
import org.fcitx.fcitx5.android.engine.rs.RsFunCall
import org.fcitx.fcitx5.android.engine.rs.RsLabels
import org.fcitx.fcitx5.android.engine.rs.RsMessage
import org.fcitx.fcitx5.android.engine.rs.RsRunConfig
import org.fcitx.fcitx5.android.engine.rs.RsVadAnswer
import org.fcitx.fcitx5.android.engine.rs.RsVadAsk
import org.fcitx.fcitx5.android.engine.rs.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.RustVoiceRun
import org.fcitx.fcitx5.android.engine.rs.VoiceLanguage
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.util.concurrent.Executor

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

    private class Models(val closeFails: Boolean = false) : VoiceModels {
        var micStops = 0
        var closes = 0
        override val enhanced = false
        override fun load(sink: VoiceSink) = Unit
        override fun startMicrophone(sink: VoiceSink) = Unit
        override fun stopMicrophone() {
            micStops++
        }
        override fun vad(asks: List<RsVadAsk>) = asks.map { RsVadAnswer(false, null) }
        override fun feed(samples: FloatArray) = emptyList<RsVoiceEvent>()
        override fun finish(padding: Int) = emptyList<RsVoiceEvent>()
        override fun tag(text: IntArray): RsLabels? = null
        override fun decodeFun(call: RsFunCall, sink: VoiceSink) = Unit
        override fun abortFun() = Unit
        override fun close(calibration: RsCalibration?) {
            closes++
            if (closeFails) error("the calibration's file not written")
        }
    }

    private val config = RsRunConfig(asItGoes = false, composes = true, endMark = RsEndMark.AUTO, field = null, polishHinted = emptyList(), enhanced = false)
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
        val before = drains
        listener.push(RsVoiceEvent.Tick(2))
        assertEquals("later pushes still drained", before + 1, drains)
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
}
