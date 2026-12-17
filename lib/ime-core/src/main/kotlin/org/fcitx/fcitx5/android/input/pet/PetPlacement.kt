/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.scene.pet.PetLimits

/** Where a pet stands on the keyboard's top edge (`place="above"`), in window px: where the theme or the user's drag puts it. */
object PetPlacement {

    /** The theme's: on the [start] end, [offsetX] in from it, sunk [sink] px. */
    data class Theme(val start: Boolean, val offsetX: Int, val sink: Int)

    /**
     * Where the user dragged it, kept as shares so it stays about there whatever the keyboard's height, the pet's size or
     * the theme: [x] the pet's left across its range, 0–1; [y] ≥ 0 its feet's height over the keyboard as a share of the
     * most there is, < 0 sunk, −1 the most ([PetLimits.MAX_SINK_DP]).
     */
    data class Spot(val x: Double, val y: Double)

    sealed interface Place

    /**
     * The bar in the window, [left] to [right], and the width of its end buttons' [slot] (⌄, the menu key): they stay where
     * they are, a pet in the bar stands inside them, [gap] apart from them and from the words.
     */
    data class Dock(val left: Int, val right: Int, val slot: Int, val gap: Int)

    /** Its box's top-left; sunk [sink] px into the bar, which then leaves it the room on the left ([roomLeft]) or right. */
    data class Above(val left: Int, val top: Int, val sink: Int, val roomLeft: Boolean?) : Place

    /** No room above, or the user would not have it there: at the bar's left end or right one. */
    data class BarEnd(val left: Boolean) : Place
}
