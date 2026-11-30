/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/**
 * One microphone read made into the recognizer's samples and silero's: both detectors (the base voice's flags, the
 * enhanced voice's odds) get it high-passed, as a car's rumble held their odds on speech under the threshold, while the
 * recognizer gets it as it is. One per opening, on the capture thread.
 */
class VoiceRead(sampleRate: Int, window: Int, private val gain: VoiceGain) {

    private val highPass = VoiceHighPass(sampleRate)
    private val forSilero = FloatArray(window)

    /** The last read gained, for the recognizer. */
    var samples = FloatArray(0)
        private set

    /** What [next]'s hears said of the last read: null without a detector, or once it failed. */
    var speech: Boolean? = null
        private set

    /** What [next]'s scores said of the last read. */
    var odds = 1f
        private set

    /** [buffer]'s first [n] samples, a non-finite one made 0 in place; [hears] and [scores] get the same high-passed copy. */
    fun next(buffer: FloatArray, n: Int, hears: (FloatArray) -> Boolean?, scores: (FloatArray) -> Float) {
        // a NaN from the HAL would stay in the gain's and the filter's state, and VoiceQuiet's levels, for the rest of the talk
        for (i in 0 until n) if (!buffer[i].isFinite()) buffer[i] = 0f
        samples = buffer.copyOf(n)
        gain.apply(samples)
        // a short read in its own array: VoiceOdds takes the read's length by its size
        val heard = if (n == forSilero.size) forSilero else FloatArray(n)
        highPass.filter(samples, heard)
        speech = hears(heard)
        odds = scores(heard)
    }
}
