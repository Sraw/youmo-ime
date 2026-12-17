/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Expand
import org.fcitx.fcitx5.android.scene.getOr
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Layout

/** The keys give way so the app keeps some height over the keyboard, but never below [MIN_ROW_DP] a row. */
object KeyboardHeightCap {
    const val MIN_ROW_DP = 36

    /** Rows in units of the tallest: by the shortest, a thin custom row would count the others many times and push the floor past the room. */
    fun rowUnits(heights: List<Double>): Double {
        val tallest = heights.filter { it > 0 }.maxOrNull() ?: return DEFAULT_ROWS
        return heights.filter { it > 0 }.sum() / tallest
    }

    /** As the keyboard and settings expand it (注音's five); four where it does not expand. */
    fun rowUnits(layout: Layout, fragments: Map<String, Fragment>, env: Env): Double =
        rowUnits(Expand.rows(layout, fragments, env).getOr { return DEFAULT_ROWS }.map { it.height })

    /** A layout not read yet counts so. */
    const val DEFAULT_ROWS = 4.0
}
