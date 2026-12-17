/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/**
 * 键盘高度's levels. Upright: the keys' share of the screen's height. Turned: the value names a row's dp, so keys are as tall on any sideways screen; stored values stayed (`49` is 标准) so 0.6.0
 * reads them as its percentages. 紧凑 draws smaller text ([KeyTextScale]) and no corner marks under the letter.
 */
object KeyboardHeightLevels {

    data class Level(val portrait: Int, val landscapeLevel: Int)

    /** 紧凑, 矮, 标准, 高, 很高, in the settings list's order. */
    val ALL = listOf(Level(20, 34), Level(26, 42), Level(30, 49), Level(34, 55), Level(38, 60))

    const val COMPACT = 0

    /** A display short side this wide or more (a foldable's inner screen, a tablet) takes taller rows turned. */
    const val LARGE_SHORT_SIDE_DP = 600
}
