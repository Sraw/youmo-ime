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
import com.k2fsa.sherpa.onnx.Vad
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.engine.rs.RsProbeState
import org.fcitx.fcitx5.android.engine.rs.RsVoiceProbe
import timber.log.Timber
import kotlin.concurrent.thread

/**
 * 灵敏度's 试一试: the microphone (the debug build's clips where queued, as a talk reads them) through youmo-voice's
 * probe, silero scoring each window it asks; each state to [shown] on the main thread. Stopped by [stop].
 */
internal class VoiceProbeMic(private val shown: (RsProbeState) -> Unit, private val odds: () -> Vad = VoiceEngine::probeVad) {

    @Volatile
    private var stopped = false
    private var reader: Thread? = null
    private val main = Handler(Looper.getMainLooper())

    /** False if the microphone did not open (no permission, or held elsewhere). */
    fun start(): Boolean {
        val record = open() ?: return false
        try {
            record.startRecording()
        } catch (e: IllegalStateException) {
            Timber.w(e, "voice probe record")
            record.release()
            return false
        }
        reader = thread(name = "voice-probe") { read(record) }
        return true
    }

    fun stop() {
        stopped = true
        reader?.join(JOIN_MS)
        reader = null
    }

    private fun read(record: AudioRecord) {
        val clips = if (BuildConfig.DEBUG) VoiceClipMic.feed() else null
        val probe = RsVoiceProbe()
        val vad = try {
            odds()
        } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
            Timber.w(e, "voice probe vad")
            null
        }
        val shorts = ShortArray(VoiceEngine.WINDOW)
        val buffer = FloatArray(VoiceEngine.WINDOW)
        try {
            while (!stopped) {
                val n = clips?.read(buffer) ?: record.read(shorts, 0, shorts.size).also { n ->
                    for (i in 0 until n) buffer[i] = shorts[i] / PCM_16BIT_SCALE
                }
                if (n <= 0) break
                val asks = probe.pcm(buffer.copyOf(n).toList())
                // no model: nothing heard at any sensitivity, the level still shown
                val scores = asks.map { vad?.compute(it.toFloatArray()) ?: -1f }
                val state = probe.scored(scores)
                if (!stopped) main.post { if (!stopped) shown(state) }
            }
        } finally {
            clips?.close()
            vad?.release()
            probe.close()
            try {
                record.stop()
            } catch (e: IllegalStateException) {
                Timber.w(e, "voice probe record stop")
            }
            record.release()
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

    private companion object {
        const val PCM_16BIT_SCALE = 32768f
        const val JOIN_MS = 1000L
    }
}
