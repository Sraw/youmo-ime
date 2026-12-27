/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

/** How far a finger goes, in px: [disabled] is farther than any does, [select] 滑选's and the cursor's step, [line] theirs up and down. */
data class SwipeThresholds(val swipe: Float, val disabled: Float, val select: Float, val line: Float) {
    companion object {
        /** The board crate's; where the library did not load nothing swipes. */
        fun of(density: Float): SwipeThresholds {
            val px = KeyPolicyDoor.ask(OF) { number(density) }?.all { text()!!.toFloat() } ?: List(4) { Float.POSITIVE_INFINITY }
            return SwipeThresholds(px[0], px[1], px[2], px[3])
        }

        // policy_door.rs's
        private const val OF = 1000
    }
}
