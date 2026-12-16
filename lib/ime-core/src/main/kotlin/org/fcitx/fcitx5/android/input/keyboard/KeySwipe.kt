/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay

/** A key's swipes: which ways are on and what each slot holds. */
object KeySwipe {

    /** [hasFirst]: its long press has a first ([SwipeSlot.First]'s). */
    data class Key(val char: Boolean, val up: SwipeSlot, val down: SwipeSlot, val hasFirst: Boolean = true)

    /** [left], [right]: a character key's alone (a function key's sideways swipes are its own: the cursor, 选字删除). */
    data class Ways(val up: Boolean, val down: Boolean, val left: Boolean = false, val right: Boolean = false) {
        /** Up and down off: 0.5's 禁用, a function key's tap kept. */
        val allOff: Boolean get() = !up && !down

        /** Off for a character key, all four. */
        val charsOff: Boolean get() = allOff && !sideways

        val sideways: Boolean get() = left || right

        fun on(way: SwipeWay): Boolean = when (way) {
            SwipeWay.Up -> up
            SwipeWay.Down -> down
            SwipeWay.Left -> left
            SwipeWay.Right -> right
        }

        override fun toString(): String = "Ways(up=$up, down=$down${if (sideways) ", left=$left, right=$right" else ""})"

        companion object {
            val Both = Ways(up = true, down = true)
            val None = Ways(up = false, down = false)

            /** As the settings have them: 滑行输入 ([glide], the setting) takes every sideways move first, so no left nor right swipe with it on. */
            fun effective(up: Boolean, down: Boolean, left: Boolean, right: Boolean, glide: Boolean) = Ways(up, down, left && !glide, right && !glide)
        }
    }
}
