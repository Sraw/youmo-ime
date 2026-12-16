/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

/** Where the keyboard's notice goes, in window pixels. */
object UndoChipPlacement {

    /** It goes back the other way, into the keyboard. */
    enum class Slide { Up, Down, Left, Right }

    /** Window pixels. */
    data class Box(val left: Int, val top: Int, val right: Int, val bottom: Int) {
        val width get() = right - left
        val height get() = bottom - top
    }

    data class Place(val left: Int, val top: Int, val slide: Slide)
}
