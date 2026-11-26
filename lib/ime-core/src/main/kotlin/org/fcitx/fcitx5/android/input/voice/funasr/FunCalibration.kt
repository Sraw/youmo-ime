/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/** How fast this phone recognizes, learnt from its talks and kept by the app per device and pack version. */
object FunCalibration {

    /**
     * A tick of a part [s] seconds long takes [tickMs0] + [tickMsPerS]·s; a whole block [wholeMsPerS] a second of audio.
     * [samples]: how many talks taught it; 0 is [NONE], nothing known yet.
     */
    data class State(val tickMs0: Double, val tickMsPerS: Double, val wholeMsPerS: Double, val samples: Int) {
        companion object {
            val NONE = State(0.0, 0.0, 0.0, 0)
        }
    }
}
