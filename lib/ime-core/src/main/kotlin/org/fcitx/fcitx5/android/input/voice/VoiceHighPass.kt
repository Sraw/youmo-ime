/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import kotlin.math.PI
import kotlin.math.sqrt
import kotlin.math.tan

/**
 * For silero's copy of the capture only: a car's rumble under 150 Hz held its odds on speech under the threshold though
 * the recognizers heard the words. scipy's `butter(2, cutoff, 'high')` with `sosfilt`, the offline eval's, so its numbers hold.
 */
class VoiceHighPass(sampleRate: Int, cutoffHz: Double = CUTOFF_HZ) {

    init {
        require(sampleRate > 0 && cutoffHz > 0 && cutoffHz < sampleRate / 2.0) { "sampleRate $sampleRate cutoff $cutoffHz" }
    }

    // the bilinear transform, prewarped at the cutoff
    private val k = tan(PI * cutoffHz / sampleRate)
    private val norm = 1 / (1 + sqrt(2.0) * k + k * k)
    internal val b0 = norm
    internal val b1 = -2 * norm
    internal val b2 = norm
    internal val a1 = 2 * (k * k - 1) * norm
    internal val a2 = (1 - sqrt(2.0) * k + k * k) * norm

    // transposed direct form II, as sosfilt keeps it
    private var z1 = 0.0
    private var z2 = 0.0

    /** [input]'s first [n] samples filtered into [output] (may be [input]); allocates nothing. */
    fun filter(input: FloatArray, output: FloatArray, n: Int = input.size) {
        require(n <= input.size && n <= output.size) { "n $n of ${input.size} into ${output.size}" }
        for (i in 0 until n) {
            // a NaN from the HAL would stay in the state for the rest of the talk
            val x = input[i].toDouble().takeIf { it.isFinite() } ?: 0.0
            val y = b0 * x + z1
            z1 = b1 * x - a1 * y + z2
            z2 = b2 * x - a2 * y
            output[i] = y.toFloat()
        }
    }

    companion object {
        /** Under it is most of a car cabin's energy; 100 Hz still lost a sentence in the eval. */
        const val CUTOFF_HZ = 150.0
    }
}
