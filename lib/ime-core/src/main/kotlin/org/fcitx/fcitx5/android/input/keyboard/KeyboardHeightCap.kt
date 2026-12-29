/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** The keys give way so the app keeps some height over the keyboard, but never below [MIN_ROW_DP] a row. */
object KeyboardHeightCap {
    const val MIN_ROW_DP = 36

    /** Rows in units of the tallest: by the shortest, a thin custom row would count the others many times and push the floor past the room. */
    fun rowUnits(heights: List<Double>): Double {
        val tallest = heights.filter { it > 0 }.maxOrNull() ?: return DEFAULT_ROWS
        return heights.filter { it > 0 }.sum() / tallest
    }

    /** A layout not read yet, or that does not expand, counts so. */
    const val DEFAULT_ROWS = 4.0
}
