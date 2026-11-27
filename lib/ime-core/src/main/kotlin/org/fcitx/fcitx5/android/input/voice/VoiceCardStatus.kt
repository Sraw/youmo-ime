/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/**
 * What the voice card's status line says, the held card's and the tapped one's alike. 正在听 is the cue to start talking:
 * only once the microphone is on and the models are in, never before; while they are read in, 加载中. The enhanced
 * voice's notice [N] stays over everything but the held card's cancel zone.
 */
class VoiceCardStatus<N : Any> {

    enum class Line { PREPARING, LOADING, LISTENING, SILENT, NOTICE, CANCEL }

    private var micOn = false
    // in only once the listener says so: models found in memory can still be let go before the talk takes them
    private var modelsIn = false
    private var loading = false
    private var silent = false
    private var cancelling = false
    private var cued = false

    var notice: N? = null
        private set

    val line: Line
        get() = when {
            cancelling -> Line.CANCEL
            notice != null -> Line.NOTICE
            // the microphone giving nothing is worth telling while the models load too
            silent && !micOn -> Line.SILENT
            loading -> Line.LOADING
            micOn && modelsIn -> Line.LISTENING
            else -> Line.PREPARING
        }

    /** The wave shows the models loading. */
    val loads: Boolean get() = loading

    /** The models have to be read in first. */
    fun loading() {
        loading = true
    }

    /** The models are in, read now or found; true: the cue (a short vibration) now, as with [micOn]. */
    fun loaded(): Boolean {
        loading = false
        modelsIn = true
        return cue()
    }

    /** The microphone's first sample not zero; true: the cue now. */
    fun micOn(): Boolean {
        micOn = true
        return cue()
    }

    /** The finger lifted: a notice may still come, over a wave that no longer loads, and no cue after. */
    fun recognizing() {
        loading = false
        cued = true
    }

    /** 2 s of zeroes before the first sound. */
    fun silent() {
        silent = true
    }

    fun notice(n: N) {
        notice = n
    }

    /** The held finger in the cancel zone or back out of it; true: the cue now, held back while in it. */
    fun zone(cancel: Boolean): Boolean {
        cancelling = cancel
        return cue()
    }

    // once a talk, not under 松开手指，取消输入, which it would contradict
    private fun cue(): Boolean {
        val ready = micOn && modelsIn && !loading
        if (cued || !ready || cancelling) return false
        cued = true
        return true
    }
}
