/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.engine.rs.ffi.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunCall
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLabels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLoaded
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTier
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAnswer
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVadAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent

/** What one talk's microphone and models tell its [VoiceListener], from any thread. */
interface VoiceSink {
    fun loading()

    fun loaded(loaded: RsLoaded)

    fun failed(why: RsFailure)

    /** [now]: uptime ms of the read; [nanoTime] 0 when the record told no position. */
    fun pcm(samples: FloatArray, now: Long, framePosition: Long = 0, nanoTime: Long = 0)

    /** Another app took the sound (a call ringing, an alarm). */
    fun interrupted()

    fun heat(tier: RsTier)

    /** A [VoiceModels.decodeFun]'s answer: null when aborted; [paced]: the phone was told its pace. */
    fun funText(result: RsFunResult?, paced: Boolean)

    /** A Fun call failed natively: the talk's failure. */
    fun funFailed(e: Throwable)
}

/**
 * One talk's microphone and models, the platform's half of the talk: they do what [VoiceListener] is told to and say
 * what came of it, deciding nothing. The device's ([DeviceVoiceModels]), or a script in the JVM tests.
 */
interface VoiceModels {
    /** The enhanced voice pack's (Fun-ASR-Nano), known before its models are read in. */
    val enhanced: Boolean

    /** Reads the models in, off the caller's thread: [VoiceSink.loading] first if that takes a while, then loaded or failed. */
    fun load(sink: VoiceSink)

    /** The microphone opens and its reads are told till [stopMicrophone]. */
    fun startMicrophone(sink: VoiceSink)

    /** The run is done with the microphone: it closes, its last reads' vad asked already or in the same push. */
    fun stopMicrophone()

    /** It closes now, from any thread and without waiting; the reads told are still the run's to ask of till [stopMicrophone]. */
    fun closeMicrophone()

    /** silero's answers, on the listener's thread. */
    fun vad(asks: List<RsVadAsk>): List<RsVadAnswer>

    /** The base stream fed and decoded while ready: each decode's Partial or Endpoint, in order. */
    fun feed(samples: FloatArray): List<RsVoiceEvent>

    /** The padding fed, the input finished and decoded: as [feed], then the Final. */
    fun finish(padding: Int): List<RsVoiceEvent>

    /** The polish tagger's labels; null where it failed. */
    fun tag(text: IntArray): RsLabels?

    /** On the enhanced voice's own thread, as long as it takes, answered by [VoiceSink.funText] or [VoiceSink.funFailed]. */
    fun decodeFun(call: RsFunCall, sink: VoiceSink)

    /** The Fun call under way, or the next one begun before it is told, returns soon with none. */
    fun abortFun()

    /** For the capture's log line: silero's time, as ` vadMeanUs=… vadMostUs=…`. */
    fun vadLine(): String = ""

    /** For the enhanced voice's timing line: the phone's heat, as ` thermal=… headroom=… powerSave=…`. */
    fun heatLine(): String = ""

    /** The talk is over, no Fun call under way: the models let go, what it learnt of the phone ([calibration]) kept. */
    fun close(calibration: RsCalibration?)
}
