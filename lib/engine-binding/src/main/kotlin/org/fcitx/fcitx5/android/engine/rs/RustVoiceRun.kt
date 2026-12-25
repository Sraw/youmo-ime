/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.RsCalibration
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRunConfig
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSensitivity
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceRun
import org.fcitx.fcitx5.android.engine.rs.ffi.VoiceLanguage
import org.fcitx.fcitx5.android.engine.rs.ffi.libraryReady
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceRecognizerChars
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceRestAfter
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceStreams
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceVadThreshold
import org.fcitx.fcitx5.android.input.voice.funasr.FunCalibration

/**
 * One talk's decisions, `youmo-voice`'s [RsVoiceRun]: [push] what happened, do the ops it answers in order. [jni]: the
 * pushes through [VoiceDoor] (the app's), else JNA (Robolectric's: plain JNI there binds a copy of the library a
 * sandbox, not the run's).
 */
class RustVoiceRun(config: RsRunConfig, language: VoiceLanguage, jni: Boolean) : AutoCloseable {
    private val run: RsVoiceRun
    private val door: VoiceDoor?

    init {
        libraryReady()
        run = RsVoiceRun(config, language)
        door = if (jni) VoiceDoor(run) else null
    }

    /**
     * Throws [EngineException] once the run panicked (in this push or one before); after [close], IllegalStateException
     * through JNA, [EngineException.Panic] through the door.
     */
    fun push(event: RsVoiceEvent): List<RsVoiceOp> = door?.push(event) ?: run.push(event)

    val over: Boolean get() = run.over()

    fun calibrationAfter(): RsCalibration? = run.calibrationAfter()

    /**
     * What leaving the field now would type, null once over. Asks nothing of [VoiceLanguage], but waits out a push under
     * way, which holds the run while it asks: for the pushing thread.
     */
    fun leavingText(): String? = run.leavingText()

    override fun close() {
        door?.release()
        run.close()
    }

    companion object {
        /** The characters the recognizer writes as tokens of their own, of its tokens.txt; every Han one for Fun-ASR. */
        fun recognizerChars(enhanced: Boolean, tokens: String): List<String> = voiceRecognizerChars(enhanced, tokens)

        /** Whether text comes while speaking on a phone [state] was learnt on; null: nothing learnt yet. */
        fun streams(state: FunCalibration.State): Boolean? = voiceStreams(state.tickMs0, state.tickMsPerS, state.samples)

        /** What of a talk's [text] still goes in after [shown], which the app took; [left]: it stands in the field as text. */
        fun restAfter(text: String, shown: String, left: Boolean): String = voiceRestAfter(text, shown, left)

        /** silero's threshold at [sensitivity], for the base detector the platform makes. */
        fun vadThreshold(sensitivity: RsSensitivity): Float = voiceVadThreshold(sensitivity)
    }
}
