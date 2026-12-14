/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Handler
import android.os.Looper
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.engine.rs.ffi.RsProbeState
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceProbe
import timber.log.Timber
import kotlin.concurrent.thread

/**
 * 灵敏度's 试一试: the microphone (the debug build's clips where queued, as a talk reads them) through youmo-voice's
 * probe, silero scoring each window it asks; each state to [shown] on the main thread, [ended] there if the microphone
 * stopped by itself. Stopped by [stop]; the reading thread lets the microphone and silero go as it ends.
 */
internal class VoiceProbeMic(
    private val shown: (RsProbeState) -> Unit,
    private val ended: () -> Unit,
    private val odds: () -> Odds? = ::probeOdds,
    private val source: () -> Samples? = ::microphone,
) {

    /** Samples at 16 kHz, read into a window's room: how many, 0 or less once there are no more. */
    interface Samples {
        fun read(into: FloatArray): Int
        fun close()
    }

    class Odds(val score: (FloatArray) -> Float, val release: () -> Unit)

    @Volatile
    private var stopped = false
    private val main = Handler(Looper.getMainLooper())

    /** False if the microphone did not open (no permission, or held elsewhere). */
    fun start(): Boolean {
        val samples = source() ?: return false
        thread(name = "voice-probe") { read(samples) }
        return true
    }

    fun stop() {
        stopped = true
    }

    private fun read(samples: Samples) {
        val probe = RsVoiceProbe()
        val vad = try {
            odds()
        } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
            Timber.w(e, "voice probe vad")
            null
        }
        val buffer = FloatArray(VoiceEngine.WINDOW)
        try {
            while (!stopped) {
                val n = samples.read(buffer)
                if (n <= 0) {
                    main.post { if (!stopped) ended() }
                    break
                }
                val asks = probe.pcm(buffer.copyOf(n).toList())
                // no model: nothing heard at any sensitivity, the level still shown
                val scores = asks.map { vad?.score?.invoke(it.toFloatArray()) ?: -1f }
                val state = probe.scored(scores)
                if (!stopped) main.post { if (!stopped) shown(state) }
            }
        } finally {
            vad?.release?.invoke()
            probe.close()
            samples.close()
            // uat/scripts/12-voice.py waits for it: the microphone let go when the page went
            Timber.d("voice probe ended")
        }
    }

    private companion object {
        const val PCM_16BIT_SCALE = 32768f

        fun probeOdds(): Odds = VoiceEngine.probeVad().let { v -> Odds({ v.compute(it) }, v::release) }

        // the debug build's clips are what UAT's 试一试 hears, as a talk would
        fun microphone(): Samples? {
            if (BuildConfig.DEBUG) VoiceClipMic.feed()?.let { clips ->
                return object : Samples {
                    override fun read(into: FloatArray) = clips.read(into)
                    override fun close() = clips.close()
                }
            }
            val record = open() ?: return null
            try {
                record.startRecording()
            } catch (e: IllegalStateException) {
                Timber.w(e, "voice probe record")
                record.release()
                return null
            }
            val shorts = ShortArray(VoiceEngine.WINDOW)
            return object : Samples {
                override fun read(into: FloatArray): Int = record.read(shorts, 0, shorts.size).also { n ->
                    for (i in 0 until n) into[i] = shorts[i] / PCM_16BIT_SCALE
                }

                override fun close() {
                    try {
                        record.stop()
                    } catch (e: IllegalStateException) {
                        Timber.w(e, "voice probe record stop")
                    }
                    record.release()
                }
            }
        }

        @SuppressLint("MissingPermission")
        private fun open(): AudioRecord? {
            val min = AudioRecord.getMinBufferSize(VoiceEngine.SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
            if (min <= 0) return null
            val record = try {
                AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, VoiceEngine.SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, maxOf(min, VoiceEngine.WINDOW * 4))
            } catch (e: IllegalArgumentException) {
                Timber.w(e, "voice probe microphone")
                return null
            } catch (e: SecurityException) {
                Timber.w(e, "voice probe microphone")
                return null
            }
            if (record.state == AudioRecord.STATE_INITIALIZED) return record
            record.release()
            return null
        }
    }
}
