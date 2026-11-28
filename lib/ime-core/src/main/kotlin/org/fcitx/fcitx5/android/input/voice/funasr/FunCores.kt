/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/** Which cores the recognizer's threads may run on, for sched_setaffinity. */
object FunCores {

    /**
     * The [n] fastest of the [allowed] cores by [maxFreqs] (kHz, by core number; 0 unknown), as a mask; 0 when
     * nothing is known or nothing is allowed: not bound then. Ties go to the higher number, where big cores sit.
     */
    fun pick(maxFreqs: LongArray, allowed: Long, n: Int = 3): Long {
        val usable = maxFreqs.indices.filter { it < Long.SIZE_BITS && allowed and (1L shl it) != 0L && maxFreqs[it] > 0 }
        if (usable.isEmpty()) return 0L
        return usable.sortedWith(compareByDescending<Int> { maxFreqs[it] }.thenByDescending { it })
            .take(n)
            .fold(0L) { mask, core -> mask or (1L shl core) }
    }
}
