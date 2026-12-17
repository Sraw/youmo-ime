/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

object FloatingKeyboard {
    const val MIN_DP = 300

    /** Where it is, a share of its room each way, so turning the screen keeps the corner: 0 the left (top), 1 the right (bottom). */
    data class Spot(val x: Float, val y: Float)

    val DEFAULT = Spot(0.5f, 1f)

    /** Everything scales by [resize] from its default width so keys keep their shape; the bars only widen. */
    data class Size(val widthDp: Int, val keysHeightPx: Int, val textScale: Float, val resize: Float)

    data class Bounds(val minDp: Int, val maxDp: Int)

    enum class Limit { None, Min, Max }

    const val STEP = 0.1f
}
