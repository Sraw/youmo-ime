/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.scene.pet.PetLimits
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * A pet standing on the keyboard's top edge (`place="above"`), in window px: where the theme or the user's drag puts it,
 * clamped into the room above; the bar's end where that room is short. Sinking into the bar only at the two ends, where
 * it stands just inside the bar's end buttons and the words between give it the width.
 */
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
    data class Dock(val left: Int, val right: Int, val slot: Int, val gap: Int) {
        /** The left of a box [width] wide in the bar at its left end or right one. */
        fun leftOf(width: Int, atLeft: Boolean): Int = if (atLeft) left + slot + gap / 2 else right - slot - gap / 2 - width

        /** What the words between give a box [width] wide there. */
        fun room(width: Int): Int = width + gap

        fun fits(width: Int): Boolean = right - left >= 2 * (slot + room(width))
    }

    /** Its box's top-left; sunk [sink] px into the bar, which then leaves it the room on the left ([roomLeft]) or right. */
    data class Above(val left: Int, val top: Int, val sink: Int, val roomLeft: Boolean?) : Place

    /** No room above, or the user would not have it there: at the bar's left end or right one. */
    data class BarEnd(val left: Boolean) : Place

    /**
     * Over [keys] (its left and right the keys' column, its top the keyboard's top edge as drawn), the room's top at
     * [roomTop]; a box of [size], sinking at most [sinkMax], into the bar where [dock] says.
     */
    fun place(keys: Box, roomTop: Int, size: Int, theme: Theme, spot: Spot?, sinkMax: Int, ltr: Boolean, dock: Dock): Place {
        val themeLeft = theme.start == ltr
        var left: Int
        var sink: Int
        var up = 0
        if (spot == null) {
            left = clampX(keys, size, if (themeLeft) keys.left + theme.offsetX else keys.right - size - theme.offsetX)
            sink = theme.sink.coerceIn(0, sinkMax)
        } else {
            left = keys.left + (spot.x.coerceIn(0.0, 1.0) * span(keys, size)).roundToInt()
            sink = if (spot.y < 0) (-spot.y.coerceAtLeast(-1.0) * sinkMax).roundToInt() else 0
            up = if (spot.y > 0) (spot.y.coerceAtMost(1.0) * maxUp(keys, roomTop, size)).roundToInt() else 0
        }
        if (!atEnd(keys, size, left) || !dock.fits(size)) sink = 0
        val side = if (spot != null) spot.x < HALF else themeLeft
        if (keys.top - roomTop < (size - sink) * PetLimits.ROOM_TIMES) return BarEnd(side)
        val top = (keys.top + sink - size - up).coerceAtLeast(roomTop)
        // where it went, a theme's offset or a drag, would leave it over the end's last word or ⌄
        val roomLeft = if (sink > 0) left + size / 2 < (keys.left + keys.right) / 2 else null
        if (roomLeft != null) left = dock.leftOf(size, roomLeft)
        return Above(left, top, sink, roomLeft)
    }

    /** Where a pet dragged to [left], [top] stays as it is let go: snapped to the keyboard's top and the sides within [snap]. */
    fun spot(keys: Box, roomTop: Int, size: Int, left: Int, top: Int, sinkMax: Int, snap: Int): Spot {
        var l = clampX(keys, size, left)
        if (l - keys.left <= snap) l = keys.left
        if (keys.right - size - l <= snap) l = keys.right - size
        val x = if (span(keys, size) > 0) (l - keys.left).toDouble() / span(keys, size) else HALF
        val feet = top + size
        if (feet > keys.top) {
            val sink = if (atEnd(keys, size, l) && sinkMax > 0) (feet - keys.top).coerceAtMost(sinkMax) else 0
            return Spot(x, if (sink == 0) 0.0 else -sink.toDouble() / sinkMax)
        }
        val up = (keys.top - feet).let { if (it <= snap) 0 else it }
        val most = maxUp(keys, roomTop, size)
        return Spot(x, if (most > 0) up.coerceAtMost(most).toDouble() / most else 0.0)
    }

    /** Where a dragged box may go as it follows the finger. */
    fun dragged(keys: Box, roomTop: Int, size: Int, left: Int, top: Int, sinkMax: Int): Pair<Int, Int> =
        clampX(keys, size, left) to top.coerceAtMost(keys.top + sinkMax - size).coerceAtLeast(roomTop)

    /** [spot] moved a tenth of its range by [dx], [dy] (up positive), sinking only at the ends; null where it is at that edge already. */
    fun nudged(keys: Box, size: Int, spot: Spot, dx: Int, dy: Int): Spot? {
        val x = (spot.x + dx * STEP).coerceIn(0.0, 1.0)
        val left = keys.left + (x * span(keys, size)).roundToInt()
        val low = if (atEnd(keys, size, left)) -1.0 else 0.0
        val y = (spot.y + dy * STEP).coerceIn(low, 1.0)
        return Spot(x, y).takeIf { abs(it.x - spot.x) > EPSILON || abs(it.y - spot.y) > EPSILON }
    }

    /** The spot the theme's place is, for the first nudge of a pet never dragged. */
    fun spotOf(keys: Box, roomTop: Int, size: Int, place: Above, sinkMax: Int): Spot =
        spot(keys, roomTop, size, place.left, place.top, sinkMax, snap = 0)

    /** Whether the text's insertion point (x, from [top] to [bottom]) is under the pet's [box]. */
    fun covers(box: Box, x: Float, top: Float, bottom: Float): Boolean =
        x >= box.left && x <= box.right && bottom >= box.top && top <= box.bottom

    private fun span(keys: Box, size: Int) = (keys.width - size).coerceAtLeast(0)

    private fun maxUp(keys: Box, roomTop: Int, size: Int) = (keys.top - roomTop - size).coerceAtLeast(0)

    private fun clampX(keys: Box, size: Int, left: Int) = left.coerceAtMost(keys.right - size).coerceAtLeast(keys.left)

    // the bar can leave room at its ends only: in the middle it would split the candidates
    private fun atEnd(keys: Box, size: Int, left: Int) = left - keys.left < size || keys.right - (left + size) < size

    private const val HALF = 0.5
    private const val STEP = 0.1
    private const val EPSILON = 1e-9
}
