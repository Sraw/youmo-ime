/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.scene.theme.KeyboardSizes as ThemeSizes

/** 键盘高度, 两侧边距, 底部边距: at 跟随主题 the theme's where it gives one, else the setting's numbers. */
data class KeyboardSizes(
    val height: Setting,
    val sidePadding: Setting,
    val bottomPadding: Setting,
    /** 贴底 and 自己调: no room for the navigation bar, [bottomPadding] from the screen's edge. */
    val bottomFlush: Boolean,
    /** None: nothing. */
    val theme: ThemeSizes = ThemeSizes(),
) {
    /** % for the height, dp for a padding. */
    data class Setting(val follow: Boolean, val portrait: Int, val landscape: Int)
}
