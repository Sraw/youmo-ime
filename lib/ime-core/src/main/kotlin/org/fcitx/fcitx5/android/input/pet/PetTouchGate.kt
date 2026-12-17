/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

/** What one finger on the pet comes to. */
object PetTouchGate {
    enum class Act {
        /** Nothing to run. */
        NONE,
        TAP,
        DOUBLE,
        SWIPE,

        /** A tap that may be a double tap's first: [timeout] at [doubleMs] says which. */
        WAIT,

        /** Let go after a lift: the drag ends. */
        DROP,
    }

    /** Two keys of fast typing are mostly 150–250 ms apart. */
    const val QUIET_MS = 300L
}
