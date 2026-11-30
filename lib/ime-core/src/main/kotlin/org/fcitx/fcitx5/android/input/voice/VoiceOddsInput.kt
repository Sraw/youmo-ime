/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/**
 * silero's input for one window's odds (v5 and v6.3 alike): the [context] samples heard before it (zeros before the first), then the
 * window, as silero's own wrapper feeds it and noise-eval's `Silero5` measured the thresholds with. `Vad.compute` adds
 * nothing: given the window alone, v5's odds on soft speech fell under the threshold and the enhanced voice opened no
 * block. (sherpa's detector, the base voice's, scores its own contiguous 576 samples, the 64 extra after the 512.)
 * Every read goes through [next], a short one too, so the context is always what came just before. One per opening.
 */
class VoiceOddsInput(private val window: Int, private val context: Int = CONTEXT) {

    init {
        require(window > 0 && context >= 0) { "window $window context $context" }
    }

    // reused: the native call copies it before returning
    private val input = FloatArray(context + window)
    private val before = FloatArray(context)

    /** The input for [samples] if it is a whole window, else null (it only becomes the next one's context). */
    fun next(samples: FloatArray): FloatArray? {
        val whole = samples.size == window
        if (whole) {
            before.copyInto(input)
            samples.copyInto(input, context)
        }
        remember(samples)
        return if (whole) input else null
    }

    private fun remember(samples: FloatArray) {
        val n = samples.size
        if (n >= context) {
            samples.copyInto(before, 0, n - context, n)
        } else {
            before.copyInto(before, 0, n, context)
            samples.copyInto(before, context - n)
        }
    }

    companion object {
        /** silero's context at 16 kHz. */
        const val CONTEXT = 64

        /** silero's context at [rate]: its model knows 16 kHz and 8 kHz only. */
        fun contextFor(rate: Int): Int = when (rate) {
            16_000 -> CONTEXT
            8_000 -> CONTEXT / 2
            else -> throw IllegalArgumentException("silero at $rate Hz")
        }
    }
}
