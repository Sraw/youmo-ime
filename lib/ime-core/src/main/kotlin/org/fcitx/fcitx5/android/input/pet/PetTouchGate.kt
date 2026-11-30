/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import kotlin.math.hypot

/**
 * One finger on the pet, its times and places passed in: a tap, a double tap, a swipe (any way), or held still past
 * [longPressMs] lifted to be dragged where it can be, nothing where not. A touch coming within [quietMs] of a key, or with
 * another finger on the keys, is typing that brushed the pet: nothing.
 */
class PetTouchGate(
    private val slop: Float,
    private val longPressMs: Long,
    private val doubleMs: Long,
    private val quietMs: Long = QUIET_MS,
) {
    enum class Act {
        /** Nothing to run. */
        NONE,
        TAP,
        DOUBLE,
        SWIPE,

        /** A tap that may be a double tap's first: [timeout] at [doubleMs] says which. */
        WAIT,

        /** Let go after a lift: the drag ends. */
        DROP,
    }

    private enum class Touch { IDLE, IGNORED, DOWN, MOVED, LIFTED }

    private var touch = Touch.IDLE
    private var downAt = 0L
    private var x0 = 0f
    private var y0 = 0f
    private var tapAt = NO_TAP

    val lifted: Boolean get() = touch == Touch.LIFTED

    /** True where the touch counts: the caller then waits [longPressMs] for [held]. */
    fun down(nowMs: Long, x: Float, y: Float, lastKeyMs: Long, othersDown: Boolean): Boolean {
        downAt = nowMs
        x0 = x
        y0 = y
        touch = if (othersDown || nowMs - lastKeyMs < quietMs) Touch.IGNORED else Touch.DOWN
        return touch == Touch.DOWN
    }

    fun move(x: Float, y: Float) {
        if (touch == Touch.DOWN && hypot(x - x0, y - y0) > slop) touch = Touch.MOVED
    }

    /** True where the finger, still where it went down, lifts the pet now; where it [lifts] not, the touch is nothing. */
    fun held(nowMs: Long, lifts: Boolean = true): Boolean {
        if (touch != Touch.DOWN || nowMs - downAt < longPressMs) return false
        if (!lifts) {
            touch = Touch.IGNORED
            return false
        }
        touch = Touch.LIFTED
        tapAt = NO_TAP
        return true
    }

    /** [double]: a double tap does something, so a tap waits to be sure it is not one. */
    fun up(nowMs: Long, x: Float, y: Float, double: Boolean): Act {
        move(x, y)
        val was = touch
        touch = Touch.IDLE
        return when (was) {
            Touch.IDLE, Touch.IGNORED -> Act.NONE
            Touch.LIFTED -> Act.DROP
            Touch.MOVED -> Act.SWIPE
            Touch.DOWN -> when {
                tapAt != NO_TAP && nowMs - tapAt <= doubleMs -> Act.DOUBLE.also { tapAt = NO_TAP }
                double -> Act.WAIT.also { tapAt = nowMs }
                else -> Act.TAP
            }
        }
    }

    /** At [doubleMs] after a [Act.WAIT]: the tap it was, where no second came. */
    fun timeout(nowMs: Long): Act {
        if (tapAt == NO_TAP || nowMs - tapAt < doubleMs) return Act.NONE
        tapAt = NO_TAP
        return Act.TAP
    }

    /** Cancelled (the view hidden): nothing pending. */
    fun cancel() {
        touch = Touch.IDLE
        tapAt = NO_TAP
    }

    companion object {
        /** Two keys of fast typing are mostly 150–250 ms apart. */
        const val QUIET_MS = 300L
        private const val NO_TAP = Long.MIN_VALUE
    }
}
