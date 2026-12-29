/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.AudioRecord
import android.os.Looper
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.HostCached
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTier
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowAudioRecord
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** [DeviceVoiceModels]' microphone over Robolectric's AudioRecord, the models never loaded; what it tells is what the talk decides on. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class DeviceVoiceModelsMicrophoneTest {

    private val failures = CopyOnWriteArrayList<RsFailure>()
    @Volatile
    private var interruptions = 0
    @Volatile
    private var reads = 0

    private val sink = object : VoiceSink {
        override fun loading() = Unit
        override fun loaded(loaded: RsLoaded) = Unit
        override fun failed(why: RsFailure) {
            failures += why
        }
        override fun pcm(samples: FloatArray, now: Long, framePosition: Long, nanoTime: Long) {
            reads++
        }
        override fun interrupted() {
            interruptions++
        }
        override fun heat(tier: RsTier) = Unit
        override fun funText(result: RsFunResult?, paced: Boolean) = Unit
        override fun funFailed(e: Throwable) = Unit
    }

    // the microphone's half never asks the engine
    private val fcitx = object : HostConnection {
        override fun <T> cached(read: HostCached.() -> T): T = error("not asked")
        override fun <T> runImmediately(block: suspend HostApi.() -> T): T = error("not asked")
        override suspend fun <T> runOnReady(block: suspend HostApi.() -> T): T = error("not asked")
        override fun runIfReady(block: suspend HostApi.() -> Unit) = Unit
        override val lifecycleScope = CoroutineScope(Dispatchers.Unconfined)
    }

    private val language = VoiceRunLanguage(object : VoiceChoice.Language {
        override suspend fun boundaries(texts: List<String>): Map<String, IntArray> = emptyMap()
        override suspend fun logProbs(texts: List<String>): FloatArray? = null
    })

    private val audio = RuntimeEnvironment.getApplication().getSystemService(AudioManager::class.java)

    private fun models(audio: AudioManager? = null) = DeviceVoiceModels(fcitx, language, habits = true, units = false, audio = audio, threshold = 0.35f)

    /** [read] gets the size asked for. */
    private class Microphone(private val read: (Int) -> Int) : ShadowAudioRecord.AudioRecordSourceProvider {
        @Volatile
        var opened: AudioRecord? = null

        private val source = object : ShadowAudioRecord.AudioRecordSource {
            override fun readInFloatArray(buffer: FloatArray, offset: Int, size: Int, blocking: Boolean) = read(size)
            override fun readInShortArray(buffer: ShortArray, offset: Int, size: Int, blocking: Boolean) = read(size)
        }

        override fun get(record: AudioRecord): ShadowAudioRecord.AudioRecordSource {
            opened = record
            return source
        }
    }

    @After
    fun theMicrophoneAsItWas() {
        ShadowAudioRecord.clearSource()
    }

    private fun until(done: () -> Boolean) {
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(WAIT_S)
        while (!done() && System.nanoTime() < until) {
            shadowOf(Looper.getMainLooper()).idle()
            Thread.sleep(POLL_MS)
        }
    }

    // each read told with its time, the talk's to cut into windows
    @Test(timeout = 20_000)
    fun eachReadIsTold() {
        ShadowAudioRecord.setSourceProvider(Microphone { it })
        val models = models()
        try {
            models.startMicrophone(sink)
            until { reads > 2 }
            assertTrue(reads > 2)
            assertEquals(emptyList<RsFailure>(), failures)
        } finally {
            models.close(null)
        }
    }

    // closed while the models still loaded, the stop never came: a read blocked in the HAL left the microphone recording
    @Test(timeout = 20_000)
    @Uat("VO-40")
    fun closedWhileTheModelsLoadTheMicrophoneIsStopped() {
        val reading = CountDownLatch(1)
        val letGo = CountDownLatch(1)
        val microphone = Microphone {
            reading.countDown()
            letGo.await(WAIT_S, TimeUnit.SECONDS)
            0
        }
        ShadowAudioRecord.setSourceProvider(microphone)
        val models = models()
        try {
            models.startMicrophone(sink)
            assertTrue("the microphone was not read", reading.await(WAIT_S, TimeUnit.SECONDS))
            val record = microphone.opened!!
            assertEquals(AudioRecord.RECORDSTATE_RECORDING, record.recordingState)
            models.close(null)
            assertEquals(AudioRecord.RECORDSTATE_STOPPED, record.recordingState)
        } finally {
            letGo.countDown()
            models.close(null)
        }
    }

    // the run behind or hung: the main thread closes it, a read blocked in the HAL or not
    @Test(timeout = 20_000)
    fun closedWithoutTheRunTheMicrophoneIsStoppedAndNothingMoreIsTold() {
        val reading = CountDownLatch(1)
        val letGo = CountDownLatch(1)
        val microphone = Microphone {
            reading.countDown()
            letGo.await(WAIT_S, TimeUnit.SECONDS)
            it
        }
        ShadowAudioRecord.setSourceProvider(microphone)
        val models = models()
        try {
            models.startMicrophone(sink)
            assertTrue("the microphone was not read", reading.await(WAIT_S, TimeUnit.SECONDS))
            val record = microphone.opened!!
            models.closeMicrophone()
            until { record.recordingState == AudioRecord.RECORDSTATE_STOPPED }
            assertEquals(AudioRecord.RECORDSTATE_STOPPED, record.recordingState)
            letGo.countDown()
            until { record.state == AudioRecord.STATE_UNINITIALIZED }
            assertEquals(0, reads)
            assertEquals(emptyList<RsFailure>(), failures)
        } finally {
            letGo.countDown()
            models.close(null)
        }
    }

    // a read throwing was said as 语音识别出错; it is the microphone's, and the talk decides whether it was in the tail
    @Test(timeout = 20_000)
    @Uat("VO-39")
    fun aReadThrowingIsTheMicrophoneLost() {
        ShadowAudioRecord.setSourceProvider(Microphone { throw IllegalStateException("the microphone taken away") })
        val models = models()
        try {
            models.startMicrophone(sink)
            until { failures.isNotEmpty() }
            assertEquals(listOf(RsFailure.MICROPHONE_LOST), failures)
        } finally {
            models.close(null)
        }
    }

    private class End(val why: String, val end: (DeviceVoiceModels, CountDownLatch) -> Unit)

    // the focus taken with the recording and given back however it ends, not held till the talk's text is in
    @Test(timeout = 60_000)
    @Uat("VO-57")
    fun theFocusIsHeldWhileRecordingAndGivenBackHoweverItEnds() {
        val shadow = shadowOf(audio)
        var last: AudioFocusRequest? = null
        assertRows(
            listOf(
                End("the tail recorded: given back as the talk stops the microphone, before the text is recognized") { models, let ->
                    models.stopMicrophone()
                    let.countDown()
                },
                End("cancelled, the keyboard hidden or the field left: the talk closed, a read still blocked in the HAL") { models, _ ->
                    models.close(null)
                },
                End("the microphone failing midway") { _, let ->
                    failing = true
                    let.countDown()
                },
            ),
            { it.why },
        ) { row ->
            failing = false
            val reading = CountDownLatch(1)
            val letGo = CountDownLatch(1)
            val microphone = Microphone { size ->
                reading.countDown()
                letGo.await(WAIT_S, TimeUnit.SECONDS)
                check(!failing) { "the microphone taken away" }
                size
            }
            ShadowAudioRecord.setSourceProvider(microphone)
            val models = models(audio)
            try {
                models.startMicrophone(sink)
                assertTrue("the microphone was not read", reading.await(WAIT_S, TimeUnit.SECONDS))
                val taken = shadow.lastAudioFocusRequest?.audioFocusRequest
                assertNotSame("not taken as the recording started", last, taken)
                last = taken
                row.end(models, letGo)
                val record = microphone.opened!!
                val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(WAIT_S)
                while (record.recordingState != AudioRecord.RECORDSTATE_STOPPED && System.nanoTime() < until) Thread.sleep(POLL_MS)
                assertEquals(AudioRecord.RECORDSTATE_STOPPED, record.recordingState)
                // well before the blocked read's own WAIT_S: a close gives it back without waiting for the read
                val by = System.nanoTime() + TimeUnit.SECONDS.toNanos(GIVEN_BACK_S)
                while (shadow.lastAbandonedAudioFocusRequest !== taken && System.nanoTime() < by) Thread.sleep(POLL_MS)
                assertSame(taken, shadow.lastAbandonedAudioFocusRequest)
            } finally {
                letGo.countDown()
                models.close(null)
            }
        }
    }

    @Volatile
    private var failing = false

    @Test(timeout = 20_000)
    @Uat("VO-57")
    fun switchedOffNothingIsAsked() {
        val reading = CountDownLatch(1)
        val letGo = CountDownLatch(1)
        ShadowAudioRecord.setSourceProvider(Microphone {
            reading.countDown()
            letGo.await(WAIT_S, TimeUnit.SECONDS)
            0
        })
        val models = models(audio = null)
        try {
            models.startMicrophone(sink)
            assertTrue("the microphone was not read", reading.await(WAIT_S, TimeUnit.SECONDS))
            assertNull(shadowOf(audio).lastAudioFocusRequest)
        } finally {
            letGo.countDown()
            models.close(null)
        }
    }

    // a call ringing mid-talk: the session is told, which stops it as if lifted
    @Test(timeout = 20_000)
    @Uat("VO-57")
    fun anotherAppTakingTheFocusIsToldOnce() {
        val reading = CountDownLatch(1)
        val letGo = CountDownLatch(1)
        ShadowAudioRecord.setSourceProvider(Microphone {
            reading.countDown()
            letGo.await(WAIT_S, TimeUnit.SECONDS)
            0
        })
        val models = models(audio)
        try {
            models.startMicrophone(sink)
            assertTrue("the microphone was not read", reading.await(WAIT_S, TimeUnit.SECONDS))
            shadowOf(audio).lastAudioFocusRequest.listener.onAudioFocusChange(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
            until { interruptions > 0 }
            assertEquals(1, interruptions)
            assertEquals(emptyList<RsFailure>(), failures)
        } finally {
            letGo.countDown()
            models.close(null)
        }
    }

    private companion object {
        const val WAIT_S = 10L
        const val GIVEN_BACK_S = 2L
        const val POLL_MS = 10L
    }
}
