/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceEnum
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.scene.rules.KeyMarks

/** Stored by name: the older TopRight, Bottom and None read as they were. */
enum class KeyMarkPosition(override val stringRes: Int, val at: KeyMarks.At) : ManagedPreferenceEnum {
    TopRight(R.string.mark_at_top_right, KeyMarks.At.TopRight),
    BottomRight(R.string.mark_at_bottom_right, KeyMarks.At.BottomRight),
    TopLeft(R.string.mark_at_top_left, KeyMarks.At.TopLeft),
    BottomLeft(R.string.mark_at_bottom_left, KeyMarks.At.BottomLeft),
    Top(R.string.mark_at_top, KeyMarks.At.Top),
    Bottom(R.string.mark_at_bottom, KeyMarks.At.Bottom),

    /** The middle of the key's left, right edge: drawn by the Rust scene alone (the Kotlin one draws it as [None]). */
    Left(R.string.mark_at_left, KeyMarks.At.Left),
    Right(R.string.mark_at_right, KeyMarks.At.Right),
    None(R.string.mark_at_none, KeyMarks.At.None);

    companion object {
        fun of(at: KeyMarks.At) = entries.first { it.at == at }
    }
}

/** As the keys work them: 滑行输入 picked in 在键上划, no left nor right swipe (the setting, not whether this keyboard glides). */
internal fun swipeWays(): KeySwipe.Ways {
    val k = AppPrefs.getInstance().keyboard
    return KeySwipe.Ways.effective(
        k.swipeUp.getValue(), k.swipeDown.getValue(), k.swipeLeft.getValue(), k.swipeRight.getValue(), k.keyDrawing.getValue() == KeyDrawing.Glide,
    )
}

/** Apart: the up one moved off the down one's. */
internal fun swipeSpots(): KeyMarks.Spots {
    val k = AppPrefs.getInstance().keyboard
    return KeyMarks.settled(k.swipeUpPosition.getValue().at, k.swipeDownPosition.getValue().at)
}

internal fun swipeLeftAt(): KeyMarks.At = AppPrefs.getInstance().keyboard.swipeLeftPosition.getValue().at

internal fun swipeRightAt(): KeyMarks.At = AppPrefs.getInstance().keyboard.swipeRightPosition.getValue().at

/** A way on, its place not 无, the first there. */
internal fun firstShown(): Boolean {
    val ways = swipeWays()
    val spots = swipeSpots()
    val slots = SwipeSlotsCache.current
    fun firstThere(up: Boolean) = (slots.orientation == SwipeOrientation.FirstUp) == up ||
        slots.keys.any { slots.resolve(it, up) == SwipeSlot.First }
    return (ways.up && spots.symbol != KeyMarks.At.None && firstThere(true)) ||
        (ways.down && spots.shortcut != KeyMarks.At.None && firstThere(false))
}
