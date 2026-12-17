/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

/** Whose a touch on the input view is: the pet's on its drawn cells where it takes touches, else what is under it. */
object PetTouchOwner {
    /** A touch's change, as the input view gets it. */
    enum class Edge { DOWN, POINTER_DOWN, MOVE, UP, POINTER_UP, CANCEL }

    /** Where the pet is, for what it takes. */
    enum class Where {
        /** Standing on the keyboard's top over the app. */
        ABOVE,

        /** One to stand above, not placed yet. */
        UNPLACED,

        /** At a corner of the keys or the bar's end. */
        OVER_KEYS,
    }

    /** What a finger going down on the pet's view is. */
    enum class Down {
        /** Not the pet's: to what is under it. */
        PASS,

        /** The pet's, running nothing: standing above, typing that brushed it is not the app's either. */
        KEEP,

        /** The pet's, a gesture. */
        COUNT,
    }

    /** No finger: Android's invalid pointer id. */
    const val NONE = -1
}
