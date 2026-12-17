/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/** How fast this phone recognizes, kept per device and pack version. */
object FunCalibration {
    /**
     * A tick of a part [s] seconds long takes [tickMs0] + [tickMsPerS]·s; a whole block [wholeMsPerS] a second of audio.
     * [samples]: how many talks taught it; 0 is [NONE], nothing known yet.
     */
    data class State(val tickMs0: Double, val tickMsPerS: Double, val wholeMsPerS: Double, val samples: Int) {
        companion object {
            val NONE = State(0.0, 0.0, 0.0, 0)

            /** Before anything is known: a flagship's guess, three times a Mac's with the encoder repacked and drafts checked. */
            val GUESS = State(42.0, 66.0, 75.0, 0)
        }
    }

    // a target this much over the line at least gave the clocks room to go down
    const val ROOM = 0.05
}
