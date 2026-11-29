/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.PowerManager
import android.os.SystemClock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.input.voice.funasr.FunConfig
import org.fcitx.fcitx5.android.input.voice.funasr.FunNotice
import org.fcitx.fcitx5.android.input.voice.funasr.FunTalk
import org.fcitx.fcitx5.android.input.voice.funasr.FunTiming
import org.fcitx.fcitx5.android.input.voice.funasr.SlowedRecognizer
import org.fcitx.fcitx5.android.input.voice.funasr.Tier
import org.fcitx.fcitx5.android.utils.appContext
import java.util.Locale

/**
 * One talk's Fun-ASR-Nano, the enhanced pack's half of [VoiceListener]: [FunTalk] recognizes on [FunEngine.thread] and
 * tells there; [recognize] hands what it tells to its caller's thread, in order. Its numbers are read for the talk's
 * log lines once its work is done.
 */
internal class FunListening(
    private val models: VoiceEngine.Models.Fun,
    words: VoiceHotwords.Words,
    quiet: VoiceQuiet,
    language: VoiceChoice.Language,
    told: (FunNotice) -> Unit,
) {
    class Text(val text: String, val final: Boolean, val held: Boolean = false)

    private val texts = Channel<Text>(Channel.UNLIMITED)
    private val calibration = VoiceFunCalibration.of(appContext)
    private val slow = if (BuildConfig.DEBUG) VoiceDebug.slow else 1.0

    // written by FunEngine.thread, the audio's reader and the main thread; read on the decoder once the work is done
    @Volatile
    private var timing: FunTiming? = null
    @Volatile
    private var worked = false
    @Volatile
    private var heatRead: VoiceHeat.Reading? = null

    /** Uptime ms the microphone's last window was handed in. */
    @Volatile
    var drainedAt = 0L
        private set

    private val talk = FunTalk(
        FunEngine.Recognizer(models.asr, models.hints).let { if (slow > 1.0) SlowedRecognizer(it, slow) else it },
        SystemClock::uptimeMillis, FunConfig(), calibration.load(models.version),
        FunBlocking(words.blockedWords, words.held, language), quiet,
        object : FunTalk.Out {
            override fun live(text: String) {
                texts.trySend(Text(text, final = false))
            }

            override fun closed(text: String, held: Boolean) {
                texts.trySend(Text(text, final = true, held = held))
            }

            override fun notice(n: FunNotice) = told(n)

            override fun timing(t: FunTiming) {
                timing = t
            }
        },
        hotwords = words.homophones::promptWords,
    )

    fun heard(samples: FloatArray, odds: Float) {
        talk.heard(samples, odds)
        talk.tell()
    }

    /** The microphone closed: what is left is recognized. */
    fun drained() {
        drainedAt = SystemClock.uptimeMillis()
        talk.release()
    }

    fun cancel() = talk.cancel()

    fun overdue(): Boolean? = funOverdue(worked, talk.released, talk::overdue)

    /** [use] takes each text; null: [closed] meanwhile. Returns once the work has stopped (workingOn). */
    suspend fun recognize(scope: CoroutineScope, closed: () -> Boolean, use: suspend (Text) -> Unit): Unit? {
        val power = appContext.getSystemService(PowerManager::class.java)
        val heat = VoiceHeat(power).watch {
            heatRead = it
            talk.heat(if (BuildConfig.DEBUG && VoiceDebug.hot) Tier.PART_BY_PART else it.tier)
        }
        try {
            // told once, by the decode's catch
            return workingOn(scope, FunEngine.thread, talk, failed = { texts.close(it) }, ended = {
                worked = true
                texts.close()
            }) {
                for (text in texts) {
                    if (closed()) return@workingOn null
                    use(text)
                }
                if (closed()) null else Unit
            }
        } finally {
            heat.close()
        }
    }

    /** The phone's speed learnt from this talk, once it is recognized. */
    fun calibrate() {
        // the debug slow-down is not this phone's speed
        if (slow <= 1.0) calibration.save(models.version, talk.calibrationAfter)
    }

    /** FunTalk's numbers, then the app's (what the user saw, the phone's heat); null before FunTalk told them. */
    fun timingLine(firstShownMs: Long, stopToClosedMs: Long, polishMs: Long, stopToSaidMs: Long): String? {
        val ticks = timing ?: return null
        val heat = heatRead
        return String.format(
            Locale.ROOT,
            "%s firstShownFromReadyMs=%d stopToClosedMs=%d polishMs=%d stopToSaidMs=%d thermal=%d headroom=%.2f powerSave=%d",
            ticks.line(), firstShownMs, stopToClosedMs, polishMs, stopToSaidMs,
            heat?.status ?: -1, heat?.headroom ?: Float.NaN, if (heat?.powerSave == true) 1 else 0,
        )
    }

    companion object {
        /** The talk line's enhanced part; [of] null: the talk failed before its recognizing was made. */
        fun line(of: FunListening?, oddsSpeech: Int): String {
            val t = of?.timing
            return "fun oddsSpeech=$oddsSpeech blocks=${t?.blocks ?: of?.talk?.blocksSoFar ?: -1} wholes=${t?.wholes ?: -1} " +
                "partEnds=${t?.partEnds ?: -1} cpu=[${FunEngine.cpu}]"
        }
    }
}
