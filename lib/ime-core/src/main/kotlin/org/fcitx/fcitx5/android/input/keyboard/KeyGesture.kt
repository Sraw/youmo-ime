/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.scene.theme.SoundKey

/** What a key's touch, decoded by the board crate, asks of the platform and tells the key. */
object KeyGesture {
    /** A key's platform services, all called on the touch's thread. */
    interface Platform {
        /** Monotonic ms, [wakeAt]'s clock. */
        val uptimeMs: Long

        /** A live setting, read at every event; a hold's delay is its down's. */
        val longPressDelayMs: Long

        /**
         * [wake] the gesture at this uptime; [NEVER] calls off the one set. One at a time: a call replaces the last. Never
         * called from inside [wake], which returns the next time instead, so the timer that fired cannot shadow it.
         */
        fun wakeAt(atMs: Long)

        fun buzz(longPress: Boolean)

        fun sound(key: SoundKey, system: SoundKey, own: String?)
    }

    interface Key {
        /** Px: a finger past it has left the key. */
        val keyWidth: Int
        val keyHeight: Int
        val keyEnabled: Boolean

        /** Told every time, a change or not, as View.setPressed is. */
        fun showPressed(pressed: Boolean)

        /** For a ripple's start. */
        fun hotspot(x: Float, y: Float) = Unit

        fun click(): Boolean

        fun longClick(): Boolean
        fun doubleTap()
        fun repeat()

        /** Null where it has none. */
        fun onGesture(event: Event): Boolean?
    }

    enum class GestureType { Down, Move, Up }

    data class Event(
        val type: GestureType,
        val consumed: Boolean,
        val x: Float,
        val y: Float,
        val countX: Int,
        val countY: Int,
        val totalX: Int,
        val totalY: Int,
        /** an Up for a touch the system took away (ACTION_CANCEL): end what it shows, type nothing */
        val cancelled: Boolean = false,
        /** reached a step at some point this touch, though [totalY] may be back at 0 */
        val swipedY: Boolean = false,
        /** finger up negative */
        val countCrossY: Int = 0,
        /** The lift types nothing */
        val tapGone: Boolean = false,
        /** An Up's: no other finger down on the key, whose pressed look and bubble stay for it */
        val lastFinger: Boolean = true,
        /** As [swipedY] across */
        val swipedX: Boolean = false,
    )

    const val NEVER = Long.MAX_VALUE

    // MotionEvent's values, which the platforms' touches are put in
    const val ACTION_DOWN = 0
    const val ACTION_UP = 1
    const val ACTION_MOVE = 2
    const val ACTION_CANCEL = 3
    const val INVALID_POINTER = -1
}
