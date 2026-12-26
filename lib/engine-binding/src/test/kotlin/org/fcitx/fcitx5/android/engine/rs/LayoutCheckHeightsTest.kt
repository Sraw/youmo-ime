/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.keyboard.KeyboardHeightLevels
import org.fcitx.fcitx5.android.input.keyboard.KeyboardSizes
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.rules.ScreenShape
import org.junit.Assert.assertEquals
import org.junit.Test

/** An import's check draws a layout at the heights the keyboard has at 标准 and 紧凑. */
class LayoutCheckHeightsTest {
    private val none = KeyboardSizes.Setting(false, 0, 0)

    @Test
    fun theChecksHeightsAreTheKeyboards() {
        val large = LayoutCheck.Screen(1200, turned = true, tallDp = ScreenShape.LARGE_SHORT_SIDE_DP)
        for (screen in LayoutCheck.SCREENS + large) for ((compact, level) in listOf(true to KeyboardHeightLevels.COMPACT, false to STANDARD)) {
            val (portrait, landscape) = KeyboardHeightLevels.ALL[level]
            val sizes = RustKeyboardSizes(KeyboardSizes(KeyboardSizes.Setting(false, portrait, landscape), none, none, bottomFlush = false))
            val wide = ScreenShape.landscape(screen.turned, screen.widthDp)
            // turned, the check counts whole dp a row
            val dp = sizes.heightPx(screen.tallDp, wide, 1f, screen.large).let { if (wide) it / ROWS * ROWS else it }
            assertEquals("$screen compact=$compact", dp, LayoutCheck.keysDp(screen, compact))
        }
    }

    private companion object {
        /** 标准's place in [KeyboardHeightLevels.ALL]. */
        const val STANDARD = 2
        const val ROWS = 4
    }
}
