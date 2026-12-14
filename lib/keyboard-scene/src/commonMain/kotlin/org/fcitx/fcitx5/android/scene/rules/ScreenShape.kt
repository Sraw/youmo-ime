/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.rules

/**
 * Whether the keyboard is laid out as 横屏 (landscape): every setting with a portrait and a landscape value,
 * the theme's `@landscape`, the split's AUTO, the low keys' marks all read this one answer. Here, not in
 * ime-core, so the web tools ask it too: the app, the theme maker's page and the
 * layout check's scenes (LayoutCheck) alike, so none of them lays out a keyboard as a device never shows it
 * (673 dp wide drawn upright).
 */
object ScreenShape {

    /**
     * A window this wide in dp or wider is wide, held either way: a foldable's inner screen (some 673 dp
     * upright), a tablet upright (some 800). Android's medium width class; the split's AUTO splits from it.
     */
    const val WIDE_DP = 600

    /** A window [widthDp] wide, [turned] (held sideways, the configuration's orientation). */
    fun landscape(turned: Boolean, widthDp: Int): Boolean = turned || widthDp >= WIDE_DP

    /** A display short side this wide or more (a foldable's inner screen, a tablet) is a large screen. */
    const val LARGE_SHORT_SIDE_DP = 600

    /** What a platform's keyboard can do on a large screen; iOS passes neither and stays a phone's. */
    data class Caps(val splits: Boolean, val sideZone: Boolean) {
        companion object {
            val NONE = Caps(splits = false, sideZone = false)
            val ALL = Caps(splits = true, sideZone = true)
        }
    }

    enum class ScreenClass { PHONE, PHONE_TURNED, LARGE }

    /** By size alone: a fold's state is not known on every platform, a window's size is. */
    fun screenClass(widthDp: Int, heightDp: Int, caps: Caps): ScreenClass = when {
        (caps.splits || caps.sideZone) && largeShortSide(widthDp, heightDp) -> ScreenClass.LARGE
        widthDp >= heightDp -> ScreenClass.PHONE_TURNED
        else -> ScreenClass.PHONE
    }

    /** The rows' large sizes go by the short side alone, for platforms that pass no caps too. */
    fun largeShortSide(widthDp: Int, heightDp: Int): Boolean = minOf(widthDp, heightDp) >= LARGE_SHORT_SIDE_DP
}
