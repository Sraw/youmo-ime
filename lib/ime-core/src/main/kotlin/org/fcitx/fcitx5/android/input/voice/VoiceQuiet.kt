/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import java.util.Locale
import kotlin.math.log10
import kotlin.math.roundToInt

/**
 * Whether a segment is typed or was the room: [VoiceGain] lifts a quiet room, and the recognizer reads its floor, or a
 * noise, as words (「I'm sorry.」「哈哈」). Soft speech is no louder over its floor, so level alone cannot tell: a
 * segment is typed where silero heard speech in it, and a few Latin letters ([latinShort], the floor's 「I'm sorry.」)
 * only when loud too. Silero does not hear speech under [LOUD] in a room, nor makes a soft room words but a short Latin
 * phrase: there, any other text is typed. Sound here is its own on purpose: under [SILENT] is no room, so a floor is a
 * room's. Fed by the capture thread and asked by the recognizer, both under one lock.
 */
class VoiceQuiet {

    // a window each: where it ends (samples from the opening), its level (NaN: no sound), voiced
    private var ends = LongArray(INITIAL)
    private var levels = DoubleArray(INITIAL)
    private var voiced = BooleanArray(INITIAL)

    // windows read with no detector (its model failed to load): what they are in is kept
    private var blind = BooleanArray(INITIAL)
    private var count = 0
    private var read = 0L
    private var withSound = 0

    // a 1 dB bin each from [BOTTOM] up: the floor without sorting
    private val bins = IntArray(BINS)
    private var binned = 0

    /** [speech] null: no VAD. */
    @Synchronized
    fun window(samples: FloatArray, n: Int = samples.size, speech: Boolean? = false) {
        if (n <= 0) return
        var sum = 0.0
        for (i in 0 until n) sum += samples[i].toDouble() * samples[i]
        read += n
        // NaN or infinite samples (a HAL's garbage) are no sound, not a crash; digital silence's sparse ±1 would set the floor far too low
        val audible = sum > 0.0 && !sum.isInfinite() && 10 * log10(sum / n) >= SILENT
        val sound = audible && ++withSound > SKIP
        val db = if (sound) 10 * log10(sum / n) else Double.NaN
        if (sound) {
            bins[(db - BOTTOM).roundToInt().coerceIn(0, BINS - 1)]++
            binned++
        }
        if (count == ends.size) grow()
        ends[count] = read
        levels[count] = db
        voiced[count] = speech == true
        blind[count] = speech == null
        count++
    }

    /** Why a segment was typed or not; the talk's log line counts them. */
    enum class Why(val kept: Boolean) { VOICED(true), SOFT(true), BLIND(true), UNVOICED(false), LATIN(false), NO_LEVEL(false) }

    // each segment's last judgement by where it starts: live text is judged again as it grows, the close's stands
    private val judged = HashMap<Long, Why>()

    /**
     * Voiced, and a short Latin phrase loud too ([LOUD], or [RISE] over the floor); not voiced, any other text if soft
     * (under [LOUD]); kept where there was no VAD.
     */
    @Synchronized
    fun keeps(text: String, from: Long, to: Long): Boolean = why(text, from, to).also {
        // a close that cleans to nothing typed nothing: its live text's judgement must not stand
        if (text.isNotEmpty()) judged[from] = it else judged.remove(from)
    }.kept

    private fun why(text: String, from: Long, to: Long): Why {
        val first = firstEndingAfter(from)
        val last = minOf(firstEndingAfter(to - 1) + 1, count)
        var anyVoiced = false
        for (i in first until last) {
            if (blind[i]) return Why.BLIND
            if (voiced[i]) anyVoiced = true
        }
        val latin = latinShort(text)
        if (anyVoiced && !latin) return Why.VOICED
        if (!anyVoiced && latin) return Why.LATIN
        val level = third(first, last)
        if (!level.isFinite()) return Why.NO_LEVEL
        return when {
            anyVoiced -> if (level >= LOUD || level - floor() >= RISE) Why.VOICED else Why.LATIN
            level < LOUD -> Why.SOFT
            else -> Why.UNVOICED
        }
    }

    // the [RANK]th loudest window's level, -inf if fewer have sound
    private fun third(first: Int, last: Int): Double {
        val top = DoubleArray(RANK) { Double.NEGATIVE_INFINITY }
        // NaN (no sound) is above nothing
        for (i in first until last) if (levels[i] > top[RANK - 1]) insert(top, levels[i])
        return top[RANK - 1]
    }

    /**
     * The talk in numbers, never what was said: windows, those with sound and voiced, the floor and the 3rd loudest
     * (dBFS, raw), the segments judged and each [Why] of them.
     */
    @Synchronized
    fun summary(): String {
        val whys = Why.entries.joinToString(" ") { w -> "${w.name.lowercase()}=${judged.values.count { it == w }}" }
        return String.format(
            Locale.ROOT, "windows=%d sound=%d speechWindows=%d floor=%.0f loud3=%.1f segments=%d %s",
            count, binned, (0 until count).count { voiced[it] }, if (binned > 0) floor() else Double.NaN, third(0, count),
            judged.size, whys,
        )
    }

    // highest first, its last one going
    private fun insert(top: DoubleArray, l: Double) {
        var k = top.size - 1
        while (k > 0 && top[k - 1] < l) {
            top[k] = top[k - 1]
            k--
        }
        top[k] = l
    }

    private fun firstEndingAfter(sample: Long): Int {
        var lo = 0
        var hi = count
        while (lo < hi) {
            val mid = (lo + hi) ushr 1
            if (ends[mid] <= sample) lo = mid + 1 else hi = mid
        }
        return lo
    }

    // the [FLOOR_PERCENT]th percentile of the windows with sound
    private fun floor(): Double {
        val k = binned * FLOOR_PERCENT / 100
        var seen = 0
        for (b in 0 until BINS) {
            seen += bins[b]
            if (seen > k) return BOTTOM + b
        }
        return BOTTOM
    }

    private fun grow() {
        ends = ends.copyOf(ends.size * 2)
        levels = levels.copyOf(levels.size * 2)
        voiced = voiced.copyOf(voiced.size * 2)
        blind = blind.copyOf(blind.size * 2)
    }

    companion object {
        /** silero v6.3's odds of speech for both voices, VoiceEngine's VAD and FunConfig's cuts: 0.4 lost a sentence in a car, under 0.35 more noise was typed. */
        const val THRESHOLD = 0.35f

        /**
         * Seconds at [THRESHOLD] before a window is voiced, 6 windows: sherpa's 0.25 (9) missed a crisp 「好」「对」 (0.15
         * to 0.3 s), 0.18 (7) 78 of 558 still; 0.1 (5) typed FSD50K's coughs and sneezes at 68 of 477, this 59, 0.25 38
         * (counted with v5 at 0.3).
         */
        const val MIN_SPEECH_S = 0.16f

        /**
         * dBFS (the 3rd loudest window) loud whatever the floor: the gain lifts no more than 20 dB to -30. Under it silero
         * v5 at 0.3 missed speech 5 dB over a room (VO-32's); the noises it made words of were -38 and louder.
         */
        const val LOUD = -50.0

        /** A steady noise's 3rd loudest window is 1 (white) to 5 (pink) over its floor. */
        const val RISE = 8.0
        const val RANK = 3
        const val SKIP = 3

        /** A phone's quietest room is some -70. */
        const val SILENT = -100.0
        const val FLOOR_PERCENT = 10

        /** 「I'm sorry」 is 7, 「Look friends」 11. */
        const val SHORT = 12

        private const val BOTTOM = -120.0
        private const val BINS = 121
        private const val INITIAL = 256

        /** What the recognizer makes of a room. */
        fun latinShort(text: String): Boolean {
            var letters = 0
            var i = 0
            while (i < text.length) {
                val c = text.codePointAt(i)
                if (Character.UnicodeScript.of(c) == Character.UnicodeScript.HAN) return false
                if (Character.isLetterOrDigit(c)) letters++
                i += Character.charCount(c)
            }
            return letters in 1..SHORT
        }
    }
}
