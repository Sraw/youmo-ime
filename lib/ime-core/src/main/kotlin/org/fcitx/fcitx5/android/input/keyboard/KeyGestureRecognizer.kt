/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import kotlin.math.abs
import kotlin.math.hypot

/**
 * A key's touch-gesture arithmetic, outside the View so it can be tested: left the key, swipe steps,
 * click, double tap. It runs no timers, only says when to cancel them; times are caller-supplied ms.
 */
class KeyGestureRecognizer {

    data class MoveOutcome(
        /** Left the key's slop-expanded bounds on this sample. */
        val movedOutsideNow: Boolean,
        val countX: Int,
        val countY: Int,
        /** Vertical steps of [crossStepY] once this touch has taken a sideways step. */
        val countCrossY: Int = 0,
        val dispatchMove: Boolean,
        val cancelLongPress: Boolean,
        val cancelRepeat: Boolean,
        val releasePressedState: Boolean,
        /** [tapGone] no more: a swipe step reached after it, the lift that swipe's. */
        val pressAgain: Boolean = false,
    )

    data class UpOutcome(
        val performClick: Boolean,
        /** ...and it completes a double tap rather than starting one. */
        val isDoubleTap: Boolean,
    )

    var touchSlop: Float = 0f
    var viewWidth: Int = 0
    var viewHeight: Int = 0

    var longPressEnabled: Boolean = false
    var repeatEnabled: Boolean = false
    var swipeEnabled: Boolean = false
    var swipeRepeatEnabled: Boolean = false
    var doubleTapEnabled: Boolean = false

    /** One axis per touch, picked at the first move past the slop: a cursor moved then lifted a little is no swipe up. */
    var axisLock: Boolean = false

    var swipeThresholdX: Float = 24f
    var swipeThresholdY: Float = 24f

    /** After a sideways step, vertical steps of this size: the space's cursor moves up and down. 0 counts none. */
    var crossStepY: Float = 0f

    var doubleTapTimeoutMs: Long = 0L

    /**
     * A key that types: its tap is the key pressed until the finger is this far from where it came down, in the
     * key's widths and heights, not when it leaves the key; a tap rolled off toward the next key still types.
     * 0: a slide off the key takes the press back (a function key's, where a wrong 发送 costs more than a lost tap).
     */
    var cancelDistanceKeys: Float = 0f

    /** Both swipe directions off: with [cancelDistanceKeys], no step reached keeps the press a tap's. */
    var swipesOff: Boolean = false

    /** Frozen at touch-down: a setting flipped mid-touch never judges half a gesture by another rule. */
    private data class Settings(
        val longPress: Boolean,
        val repeat: Boolean,
        val swipe: Boolean,
        val swipeRepeat: Boolean,
        val doubleTap: Boolean,
        val axisLock: Boolean,
        val swipeThresholdX: Float,
        val swipeThresholdY: Float,
        val crossStepY: Float,
        val doubleTapTimeoutMs: Long,
        val cancelDistanceKeys: Float,
        val swipesOff: Boolean,
    )

    private fun live() = Settings(
        longPressEnabled, repeatEnabled, swipeEnabled, swipeRepeatEnabled, doubleTapEnabled, axisLock,
        swipeThresholdX, swipeThresholdY, crossStepY, doubleTapTimeoutMs, cancelDistanceKeys, swipesOff,
    )

    private var frozen: Settings? = null

    private val settings: Settings get() = frozen ?: live()

    // per finger id, as two fingers come down on one key (14 键's UI for "ui"): each measured from where it
    // came down. Once, and for good: back on the key it stays no tap, as one slid off and back is
    private val far = BooleanArray(POINTER_IDS)
    private val off = BooleanArray(POINTER_IDS)
    private val downs = FloatArray(POINTER_IDS * 2)

    // down and not yet reset: the touch's shared state (swipes, axis, settings) lasts till the last of them lifts
    private val held = BooleanArray(POINTER_IDS)

    // the finger of the last event
    private var pointer = 0

    private val wentFar: Boolean get() = far[pointer]

    /** The finger of the last call's: left the key's slop-expanded bounds at some point. */
    val touchMovedOutside: Boolean get() = off[pointer]

    /** No tap, for the finger of the last call: off the key, or with [cancelDistanceKeys], that far from where it came down. */
    val slidOff: Boolean get() = if (settings.cancelDistanceKeys > 0f) wentFar else touchMovedOutside

    /**
     * With [cancelDistanceKeys]: gone that far with no swipe step to type in its place, the lift types nothing.
     * The key looks pressed no more, and shows nothing. Not once a listener took the touch (a long press's popup).
     * For the finger of the last call, as [slidOff].
     */
    val tapGone: Boolean
        get() = settings.cancelDistanceKeys > 0f && wentFar && !gestureConsumed && (settings.swipesOff || swipeY.total == 0)

    var gestureConsumed: Boolean = false
        private set

    var swipeRepeatTriggered: Boolean = false
        private set

    private val swipeX = SwipeSteps()
    private val swipeY = SwipeSteps()

    // [crossStepY]'s, started at the first sideways step
    private val crossY = CrossSteps()

    val swipeTotalX: Int get() = swipeX.total

    val swipeTotalY: Int get() = swipeY.total

    /** Reached a step at some point, though maybe back at 0: swiped and taken back. */
    var swipedY: Boolean = false
        private set

    /** As [swipedY] across: a character key's left and right swipes taken back. */
    var swipedX: Boolean = false
        private set

    private enum class Axis { Undecided, X, Y }

    private var lockedAxis = Axis.Undecided

    private var maybeDoubleTap = false

    // for a drag past the slop on a key whose swipe repeats
    private var downX = 0f
    private var downY = 0f
    private var lastX = 0f
    private var lastClickTime = 0L

    /** Expanded by [touchSlop] on every side, matching the view. */
    fun pointInView(x: Float, y: Float): Boolean =
        -touchSlop <= x && -touchSlop <= y &&
                x < (viewWidth + touchSlop) && y < (viewHeight + touchSlop)

    fun onDown(x: Float, y: Float, pointerId: Int = 0) {
        pointer = slot(pointerId)
        // the same id down again: its lift never came, so no finger of that touch is still down
        if (held[pointer]) held.fill(false)
        if (held.none { it }) frozen = live()
        held[pointer] = true
        far[pointer] = false
        off[pointer] = false
        downs[pointer * 2] = x
        downs[pointer * 2 + 1] = y
        downX = x
        downY = y
        lastX = x
        if (settings.swipe) {
            swipeX.last = x
            swipeY.last = y
        }
    }

    /** A consumed gesture keeps the tap from being a click. */
    fun markGestureConsumed() {
        gestureConsumed = true
    }

    private fun draggedPastSlop(x: Float) =
        settings.swipe && settings.swipeRepeat && abs(x - downX) > touchSlop

    /** Asked at the timer as on each move, so the outcome does not hang on which comes first. */
    fun longPressMayFire(): Boolean = !draggedPastSlop(lastX)

    fun onMove(x: Float, y: Float, longPressTriggered: Boolean, repeatStarted: Boolean, pointerId: Int = 0): MoveOutcome {
        val settings = settings
        var movedOutsideNow = false
        var cancelLongPress = false
        var cancelRepeat = false

        pointer = slot(pointerId)
        val wasOff = touchMovedOutside
        val wasGone = tapGone
        if (!touchMovedOutside && !pointInView(x, y)) {
            off[pointer] = true
            movedOutsideNow = true
            cancelLongPress = settings.longPress
            cancelRepeat = settings.repeat
        }
        if (!wentFar) far[pointer] = farFromDown(x, y, settings.cancelDistanceKeys)

        // a slow sideways drag past the slop on a repeating swipe is that swipe though no step is reached yet:
        // it cancels the long press. A pending repeat is still cancelled only by a real step
        lastX = x
        if (!longPressTriggered && !repeatStarted && draggedPastSlop(x)) {
            cancelLongPress = settings.longPress
        }

        // once a long press or repeat has fired, the gesture belongs to them
        if (!settings.swipe || longPressTriggered || repeatStarted) {
            val releasePressed = pressedLookEnds(wasOff, wasGone, longPressTriggered, repeatStarted)
            return MoveOutcome(
                pressAgain = wasGone && !tapGone,
                movedOutsideNow = movedOutsideNow,
                countX = 0,
                countY = 0,
                dispatchMove = false,
                cancelLongPress = cancelLongPress,
                cancelRepeat = cancelRepeat,
                releasePressedState = releasePressed,
            )
        }

        // both axes read the *previous* anchor, so consume before moving it; none moves while the axis is unpicked
        val held = axisPending(x, y)
        val countX = stepsX(x, held)
        val countY = stepsY(y, held)
        val countCrossY = stepsCrossY(y, countX)
        if (countX != 0 || countY != 0) {
            if (settings.swipeRepeat) swipeRepeatTriggered = true
            if (settings.longPress && !longPressTriggered) cancelLongPress = true
            if (settings.repeat && !repeatStarted) cancelRepeat = true
        }
        val releasePressed = pressedLookEnds(wasOff, wasGone, longPressTriggered, repeatStarted)
        return MoveOutcome(
            pressAgain = wasGone && !tapGone,
            movedOutsideNow = movedOutsideNow,
            countX = countX,
            countY = countY,
            countCrossY = countCrossY,
            dispatchMove = true,
            cancelLongPress = cancelLongPress,
            cancelRepeat = cancelRepeat,
            releasePressedState = releasePressed,
        )
    }

    // the look shows what the lift would do: a typing key's till its tap is gone (a long press's popup owns it),
    // another's as it leaves the key where no swipe decides
    private fun pressedLookEnds(wasOff: Boolean, wasGone: Boolean, longPressTriggered: Boolean, repeatStarted: Boolean) =
        if (settings.cancelDistanceKeys > 0f) !longPressTriggered && !wasGone && tapGone
        else !wasOff && touchMovedOutside && (repeatStarted || !settings.swipe)

    private fun slot(pointerId: Int) = if (pointerId in 0 until POINTER_IDS) pointerId else 0

    // a key of no size yet is left at its edge, as before
    private fun farFromDown(x: Float, y: Float, keys: Float): Boolean = when {
        keys <= 0f -> false
        viewWidth <= 0 || viewHeight <= 0 -> touchMovedOutside
        else -> hypot((x - downs[pointer * 2]) / viewWidth, (y - downs[pointer * 2 + 1]) / viewHeight) >= keys
    }

    // [axisLock]: still unpicked within the slop; picked by which way it went further
    private fun axisPending(x: Float, y: Float): Boolean {
        if (!settings.axisLock || lockedAxis != Axis.Undecided) return false
        val dx = abs(x - downX)
        val dy = abs(y - downY)
        if (maxOf(dx, dy) <= touchSlop) return true
        lockedAxis = if (dx >= dy) Axis.X else Axis.Y
        return false
    }

    private fun stepsX(x: Float, held: Boolean): Int {
        if (held) return 0
        val steps = if (lockedAxis == Axis.Y) 0 else swipeX.consume(x, settings.swipeThresholdX)
        swipeX.last = x
        if (swipeX.total != 0) swipedX = true
        return steps
    }

    private fun stepsY(y: Float, held: Boolean): Int {
        if (held) return 0
        val steps = if (lockedAxis == Axis.X) 0 else swipeY.consume(y, settings.swipeThresholdY)
        swipeY.last = y
        if (swipeY.total != 0) swipedY = true
        return steps
    }

    private fun stepsCrossY(y: Float, countX: Int): Int = crossY.step(y, countX, settings.crossStepY)

    /**
     * Before [onUp]: the lift's point need not have come as a move (`input motionevent`). Off the key only from a
     * press that came down on it: one counted to the key from its row's margin is not taken back for that.
     */
    fun liftAt(x: Float, y: Float, pointerId: Int = 0) {
        pointer = slot(pointerId)
        if (pointInView(downs[pointer * 2], downs[pointer * 2 + 1]) && !pointInView(x, y)) off[pointer] = true
        if (!wentFar) far[pointer] = farFromDown(x, y, settings.cancelDistanceKeys)
    }

    /** Call before [resetForNextTouch]. [nowMs] on a clock that does not jump (the eventTime). */
    fun onUp(nowMs: Long, longPressTriggered: Boolean, repeatStarted: Boolean, pointerId: Int = 0): UpOutcome {
        pointer = slot(pointerId)
        val shouldPerformClick = !(slidOff ||
                longPressTriggered ||
                repeatStarted ||
                swipeRepeatTriggered ||
                gestureConsumed)
        if (!shouldPerformClick) {
            // a touch that was no click ends a pending double tap: tap, slide off, tap does not lock caps
            maybeDoubleTap = false
            return UpOutcome(performClick = false, isDoubleTap = false)
        }
        if (!settings.doubleTap) return UpOutcome(performClick = true, isDoubleTap = false)

        val isDoubleTap = maybeDoubleTap && nowMs - lastClickTime <= settings.doubleTapTimeoutMs
        maybeDoubleTap = !isDoubleTap
        lastClickTime = nowMs
        return UpOutcome(performClick = true, isDoubleTap = isDoubleTap)
    }

    /**
     * The lifted finger's own state; the touch's shared state only once no other finger is down on the key, so a
     * lifted finger's swipe steps and consumed gesture also count for the one still down (rare; accepted).
     * Double-tap state survives: that is what lets the next touch complete one.
     */
    fun resetForNextTouch() {
        val settings = settings
        far[pointer] = false
        off[pointer] = false
        held[pointer] = false
        if (held.any { it }) return
        frozen = null
        swipedY = false
        swipedX = false
        lockedAxis = Axis.Undecided
        crossY.reset()
        if (settings.swipe) {
            if (settings.swipeRepeat) swipeRepeatTriggered = false
            swipeX.reset()
            swipeY.reset()
        }
        // on any key: a listener may consume a gesture on one that does not swipe
        gestureConsumed = false
    }

    fun cancel() {
        val doubleTap = settings.doubleTap
        held.fill(false)
        resetForNextTouch()
        far.fill(false)
        off.fill(false)
        if (doubleTap) {
            maybeDoubleTap = false
            lastClickTime = 0
        }
    }

    private companion object {
        // MotionEvent pointer ids run 0 to 31
        const val POINTER_IDS = 32
    }
}
