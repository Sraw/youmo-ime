/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.engine

import org.fcitx.fcitx5.android.scene.theme.Appear
import org.fcitx.fcitx5.android.scene.theme.Transition
import kotlin.math.floor

/** The popups' sizes, dp, the Rust engine's own (popups.rs). */
object Popups {
    const val KEY_MIN_WIDTH_DP = 34.0
    const val KEY_HEIGHT_DP = 40.0
    const val LIFT_DP = 6.0

    const val MENU_CELL_DP = 48.0
    const val MENU_LIFT_DP = 52.0

    const val MENU_WORDS_WIDTH = 1.75

    /** Rounded down as splitties' dp did for views: the popups are placed in whole pixels. */
    fun px(dp: Double, density: Double): Double = floor(dp * density + EPSILON)

    private const val EPSILON = 1e-9
}

data class PopupKeys(val width: Double, val height: Double, val size: Double)

data class PopupMotion(val appear: Appear?, val going: Transition?)

data class MenuCell(val label: String, val icon: String?)
