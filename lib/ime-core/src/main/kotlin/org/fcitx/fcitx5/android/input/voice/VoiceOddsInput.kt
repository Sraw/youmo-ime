/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/**
 * silero v5's input for one window's odds: the [context] samples heard before it, then the window. sherpa's detector
 * adds them as it buffers, its `compute` does not: given the window alone, v5's odds on soft speech fell under the
 * threshold and the enhanced voice opened no block. Every read goes through [next], a short one too, so the context
 * is always what came just before. One per opening.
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
        /** sherpa's `window_overlap_` for v5 at 16 kHz. */
        const val CONTEXT = 64
    }
}
