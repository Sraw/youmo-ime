/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.input.voice.funasr.Fix
import org.fcitx.fcitx5.android.input.voice.funasr.FunCalibration
import org.fcitx.fcitx5.android.input.voice.funasr.FunConfig
import org.fcitx.fcitx5.android.input.voice.funasr.FunNotice
import org.fcitx.fcitx5.android.input.voice.funasr.FunRecognizer
import org.fcitx.fcitx5.android.input.voice.funasr.FunResult
import org.fcitx.fcitx5.android.input.voice.funasr.FunTalk
import org.fcitx.fcitx5.android.input.voice.funasr.FunTiming
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** The listener's recognizing half as the decoder runs it: closed mid-call, it waits the call out before the models go. */
class FunWorkingTest {

    // a native call that takes a while to notice the abort, as ggml between two graph nodes
    private class Slow : FunRecognizer {
        val started = CountDownLatch(1)
        private val aborted = CountDownLatch(1)

        @Volatile
        var returned = false

        // false: the wait ran out, the call never told to stop
        @Volatile
        var abortedInTime = false

        override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean): FunResult? {
            started.countDown()
            abortedInTime = aborted.await(10, TimeUnit.SECONDS)
            Thread.sleep(200)
            returned = true
            return null
        }

        override fun partEnd() = Unit
        override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>, hotwords: List<String>) = tick(audio, from, n, true)
        override fun seam(audio: FloatArray, from: Int, n: Int, prefix: String, draft: String?, banned: List<String>, hotwords: List<String>) =
            tick(audio, from, n, true)
        override fun abort() = aborted.countDown()
        override fun resetAbort() = Unit
    }

    private object Quiet : FunTalk.Out {
        override fun live(text: String) = Unit
        override fun closed(text: String, held: Boolean) = Unit
        override fun notice(n: FunNotice) = Unit
        override fun timing(t: FunTiming) = Unit
    }

    @Test
    fun closedWhileACallRunsItReturnsOnlyOnceTheCallHas() = runBlocking {
        val asr = Slow()
        val talk = FunTalk(asr, System::currentTimeMillis, FunConfig(), FunCalibration.State.NONE, { Fix.Clean(it) }, VoiceQuiet(), Quiet)
        val executor = Executors.newSingleThreadExecutor()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        try {
            var ended = false
            val got = workingOn<Unit>(scope, executor.asCoroutineDispatcher(), talk, failed = {}, ended = { ended = true }) {
                repeat(VoiceEngine.SAMPLE_RATE * 4 / 512) { talk.heard(FloatArray(512) { 0.1f }, 0.9f) }
                assertTrue("a tick runs", asr.started.await(10, TimeUnit.SECONDS))
                // the listener closed: nothing more is taken
                null
            }
            assertNull(got)
            assertTrue("the models are let go only after the call returned", asr.returned)
            assertTrue("the native call was aborted, not waited out", asr.abortedInTime)
            assertTrue(ended)
        } finally {
            scope.cancel()
            executor.shutdownNow()
        }
    }
}
