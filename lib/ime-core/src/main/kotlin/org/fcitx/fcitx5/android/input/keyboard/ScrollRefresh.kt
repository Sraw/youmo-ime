/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.keys.ScrollLists.Shown

/**
 * A column's list read again. [anew]: another list, from its start; [typing]: the syllables, from their start when they
 * change; [sameItems]: only how they read may have changed (the marks), so a press keeps its item.
 */
data class ScrollRefresh(val anew: Boolean, val typing: Boolean, val sameItems: Boolean, val closesMenu: Boolean) {
    /** [changed]: what it shows. */
    fun cancelsPress(changed: Boolean): Boolean = anew || changed && !sameItems

    /** A list edited in place keeps its place. */
    fun toStart(changed: Boolean): Boolean = anew || typing && changed

    companion object {
        fun of(was: Shown, itemsWere: List<ScrollItem>, shown: Shown, items: List<ScrollItem>): ScrollRefresh {
            val same = shown == was && items == itemsWere
            return ScrollRefresh(anew = shown != was, typing = shown == Shown.Syllables, sameItems = same && shown is Shown.Category, closesMenu = !same)
        }
    }
}
