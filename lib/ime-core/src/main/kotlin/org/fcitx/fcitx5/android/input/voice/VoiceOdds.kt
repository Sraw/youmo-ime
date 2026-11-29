/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/**
 * The enhanced voice's cut odds, a read at a time from the opening: [score] (silero v5) gets each whole window with
 * [VoiceOddsInput]'s context; a short read keeps the last odds. A score below 0 (the model failed) drops [score] for
 * the rest of the talk, and every read after is speech, so the talk is still recognized, cut by length. Without a
 * [score] every read is speech. One per opening, on the capture thread.
 */
class VoiceOdds(window: Int, sampleRate: Int, private var score: ((FloatArray) -> Float)?) {

    private val input = VoiceOddsInput(window, VoiceOddsInput.contextFor(sampleRate))
    private var last = 1f

    /**
     * Windows scored at [VoiceQuiet.THRESHOLD] or more: 0 with speech heard says the gate dropped it, not the odds. Read
     * by the decoder while the capture may still run, as a closed talk's line is written before the capture ends.
     */
    @Volatile
    var speech = 0
        private set

    fun next(samples: FloatArray): Float {
        // a short read too: it is the next window's context
        val window = input.next(samples)
        val scorer = score
        if (scorer == null || window == null) return last
        val odds = scorer(window)
        if (odds < 0f) {
            score = null
            last = 1f
            return last
        }
        last = odds
        if (odds >= VoiceQuiet.THRESHOLD) speech++
        return odds
    }
}
