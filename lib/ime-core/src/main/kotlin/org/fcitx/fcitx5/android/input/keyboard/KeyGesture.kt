/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.scene.theme.SoundKey

/**
 * A key's touch, apart from whatever draws it: decodes the finger's steps and asks the platform to [wake] it when
 * [clock] says; what a gesture *means* is the recognizer's ([KeyGestureRecognizer]), when a hold fires the clock's ([KeyHoldClock]).
 */
class KeyGesture(private val key: Key, private val platform: Platform, touchSlop: Float) {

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

        fun sound(key: SoundKey, system: SoundKey)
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
        /** [KeyGestureRecognizer.tapGone]: the lift types nothing */
        val tapGone: Boolean = false,
        /** An Up's: no other finger down on the key, whose pressed look and bubble stay for it */
        val lastFinger: Boolean = true,
    )

    private val recognizer = KeyGestureRecognizer().also { it.touchSlop = touchSlop }

    private var longPressTriggered = false

    private val clock = KeyHoldClock()
    private var wokenFor = NEVER

    var touchPointer = INVALID_POINTER
        private set

    // 0 left edge, 1 right, across its cell: nearest what was aimed at, as a lift is dragged off it
    private var downAt = Float.NaN

    private var downDown = Float.NaN

    // per finger id: typed fast, a second finger comes down on the same key (14 键's UI for "ui") before the first
    // lifts, and each lift keeps its own place. Two floats per id (0 to 31), NaN where none: no allocation
    private val downs = FloatArray(POINTER_IDS * 2) { Float.NaN }

    /**
     * For the click listener alone: set as the finger lifts, cleared once the click returns. NaN for a
     * click no touch made (TalkBack), and where the touch slid off ([KeyGestureRecognizer.slidOff]) or swiped
     * past the threshold. A swipe's own click and a stroke lifted short have it: neighbour correction reads
     * where it landed.
     */
    var clickAt = Float.NaN
        private set

    /** 0 top, 1 bottom; for a layout's own groups' taps. */
    var clickDown = Float.NaN
        private set

    /** However far the touch went; NaN for a click no touch made. The engine reads a neighbouring key by it. */
    var fellAt = Float.NaN
        private set

    var fellDown = Float.NaN
        private set

    var longPressEnabled
        get() = recognizer.longPressEnabled
        set(value) {
            recognizer.longPressEnabled = value
        }

    var longPressFeedbackEnabled = true

    /** Asked as it would fire: where not, neither felt nor told, the touch still a tap (a named key's list off or empty). */
    var longPressNow: () -> Boolean = { true }

    private val repeatStarted get() = clock.repeatStarted
    var repeatEnabled
        get() = recognizer.repeatEnabled
        set(value) {
            recognizer.repeatEnabled = value
        }

    /**
     * Made anew at each down. Once seen stopped (what was typed as it began all deleted) the key repeats no
     * more; it stops on the host's thread, so a repeat or two on their way are felt, not sent.
     */
    var hold = BackspaceHold()
        private set

    var holdBegan: ((BackspaceHold) -> Unit)? = null

    var swipeEnabled
        get() = recognizer.swipeEnabled
        set(value) {
            recognizer.swipeEnabled = value
        }
    var swipeRepeatEnabled
        get() = recognizer.swipeRepeatEnabled
        set(value) {
            recognizer.swipeRepeatEnabled = value
        }
    var swipeThresholdX
        get() = recognizer.swipeThresholdX
        set(value) {
            recognizer.swipeThresholdX = value
        }
    var swipeThresholdY
        get() = recognizer.swipeThresholdY
        set(value) {
            recognizer.swipeThresholdY = value
        }

    /** The space's cursor up and down. */
    var crossStepY
        get() = recognizer.crossStepY
        set(value) {
            recognizer.crossStepY = value
        }

    /** A key swiped sideways and up. */
    var axisLock
        get() = recognizer.axisLock
        set(value) {
            recognizer.axisLock = value
        }

    /** [KeyGestureRecognizer.cancelDistanceKeys]. */
    var cancelDistanceKeys
        get() = recognizer.cancelDistanceKeys
        set(value) {
            recognizer.cancelDistanceKeys = value
        }

    /** [KeyGestureRecognizer.swipesOff], asked at each down: the setting is live. */
    var swipesOff: () -> Boolean = { false }

    var doubleTapEnabled
        get() = recognizer.doubleTapEnabled
        set(value) {
            recognizer.doubleTapEnabled = value
        }

    var soundEffect: SoundKey = SoundKey.LETTER

    /** Where no theme's sound plays. */
    var systemSound: SoundKey = SoundKey.LETTER

    private fun across(x: Float) = if (key.keyWidth > 0) x / key.keyWidth else Float.NaN

    private fun downward(y: Float) = if (key.keyHeight > 0) y / key.keyHeight else Float.NaN

    // if it stayed a tap, past no threshold: where it came down, though it rolled off the key (14 键's half-key correction)
    private fun tapPlace(at: Float = downAt) =
        if (!recognizer.slidOff && recognizer.swipeTotalX == 0 && recognizer.swipeTotalY == 0) at else Float.NaN

    private fun resetState() {
        stopTimers()
        recognizer.resetForNextTouch()
    }

    /**
     * Unconditionally: had a flag been turned off while the finger was down, a check here would
     * leave a running repeat job behind for good.
     */
    private fun stopTimers() {
        longPressTriggered = false
        clock.stop()
        rewake()
    }

    private fun rewake() {
        if (waking) return
        val at = clock.wakeAt
        // a move re-asks every step: the timer already set stays
        if (at == wokenFor) return
        wokenFor = at
        platform.wakeAt(at)
    }

    // in [wake]: what it sets is returned, not asked for
    private var waking = false

    /** The time [Platform.wakeAt] asked for came, and that timer is spent: the next to set is returned, [NEVER] for none. A late or stray call is harmless. */
    fun wake(nowMs: Long): Long {
        waking = true
        try {
            tick(nowMs)
        } finally {
            waking = false
        }
        wokenFor = clock.wakeAt
        return wokenFor
    }

    private fun tick(nowMs: Long) {
        val due = clock.tick(nowMs)
        if (due and KeyHoldClock.LONG_PRESS != 0 && recognizer.longPressMayFire() && longPressNow()) {
            if (longPressFeedbackEnabled) platform.buzz(longPress = true)
            longPressTriggered = key.longClick()
        }
        // the long press may have stopped the touch, as two timers it would have taken the repeat with it
        if (due and KeyHoldClock.REPEAT != 0 && clock.repeatArmed) {
            if (key.keyEnabled && !hold.stopped) key.repeat() else clock.cancelRepeat()
        }
        rewake()
    }

    fun cancelGestures() {
        downs.fill(Float.NaN)
        key.showPressed(false)
        stopTimers()
        // unlike a normal lift, a cancel also forgets a pending double tap (and resets the rest)
        recognizer.cancel()
    }

    /**
     * The platform's touch, on [Platform.wakeAt]'s thread: [action] one of the ACTION_ values (MotionEvent's); [pointerId]
     * a small number the platform reuses, only 0 to 31 taking part in several fingers; [eventTime]
     * monotonic ms, only its differences used (a double tap).
     */
    fun onTouch(action: Int, x: Float, y: Float, pointerId: Int, eventTime: Long): Boolean {
        // per touch: the key's size changes with the scene's
        recognizer.viewWidth = key.keyWidth
        recognizer.viewHeight = key.keyHeight
        // a double tap's window is the long press's, else the two drift apart after the user changes it
        val longPressDelay = platform.longPressDelayMs
        recognizer.doubleTapTimeoutMs = longPressDelay
        when (action) {
            ACTION_DOWN -> down(x, y, pointerId, longPressDelay)
            ACTION_UP -> up(x, y, pointerId, eventTime)
            ACTION_MOVE -> return move(x, y, pointerId)
            ACTION_CANCEL -> {
                clickAt = Float.NaN
                clickDown = Float.NaN
                fellAt = Float.NaN
                fellDown = Float.NaN
                dispatchGestureEvent(GestureType.Up, x, y, cancelled = true)
                cancelGestures()
            }
        }
        return action != ACTION_DOWN || key.keyEnabled
    }

    private fun down(x: Float, y: Float, pointerId: Int, longPressDelay: Long) {
        if (!key.keyEnabled) return
        // split from the keyboard's touch, the event keeps the finger's id
        touchPointer = pointerId
        downAt = across(x)
        downDown = downward(y)
        if (pointerId in 0 until POINTER_IDS) {
            downs[pointerId * 2] = downAt
            downs[pointerId * 2 + 1] = downDown
        }
        // a click that threw last time leaves none of its places to this touch
        clickAt = Float.NaN
        clickDown = Float.NaN
        fellAt = Float.NaN
        fellDown = Float.NaN
        key.hotspot(x, y)
        key.showPressed(true)
        platform.buzz(longPress = false)
        platform.sound(soundEffect, systemSound)
        dispatchGestureEvent(GestureType.Down, x, y)
        if (repeatEnabled) hold = BackspaceHold().also { holdBegan?.invoke(it) }
        clock.down(platform.uptimeMs, longPressDelay, longPressEnabled, repeatEnabled)
        rewake()
        recognizer.swipesOff = swipesOff()
        recognizer.onDown(x, y, pointerId)
    }

    /** After its touch was cancelled for a stroke that, lifted short, was none (GlideTouch.Route.TAP_KEY). */
    fun tap(x: Float, y: Float) {
        if (!key.keyEnabled) return
        clickAt = across(x)
        clickDown = downward(y)
        fellAt = clickAt
        fellDown = clickDown
        key.click()
        clickAt = Float.NaN
        clickDown = Float.NaN
        fellAt = Float.NaN
        fellDown = Float.NaN
    }

    private fun up(x: Float, y: Float, pointerId: Int, eventTime: Long) {
        var at = downAt
        var atDown = downDown
        if (pointerId in 0 until POINTER_IDS && !downs[pointerId * 2].isNaN()) {
            at = downs[pointerId * 2]
            atDown = downs[pointerId * 2 + 1]
            downs[pointerId * 2] = Float.NaN
            downs[pointerId * 2 + 1] = Float.NaN
        }
        val alone = alone(pointerId)
        if (alone) key.showPressed(false)
        // a swipe whose slot is nothing clicks the key at its Up: where it came down
        clickAt = at
        clickDown = atDown
        fellAt = at
        fellDown = atDown
        dispatchGestureEvent(GestureType.Up, x, y, lastFinger = alone)
        recognizer.liftAt(x, y, pointerId)
        val outcome = recognizer.onUp(
            nowMs = eventTime,
            longPressTriggered = longPressTriggered,
            repeatStarted = repeatStarted,
            pointerId = pointerId,
        )
        // not on every Move, which a grouped key dispatches however little the finger moved. The total is
        // signed, so a swipe a step and back counts as a tap, as it clicks anyway
        clickAt = tapPlace(at)
        clickDown = tapPlace(atDown)
        resetState()
        if (outcome.performClick) {
            if (outcome.isDoubleTap) key.doubleTap() else key.click()
        }
        clickAt = Float.NaN
        clickDown = Float.NaN
        fellAt = Float.NaN
        fellDown = Float.NaN
    }

    private fun move(x: Float, y: Float, pointerId: Int): Boolean {
        if (!key.keyEnabled) return false
        key.hotspot(x, y)
        val outcome = recognizer.onMove(x, y, longPressTriggered, repeatStarted, pointerId)
        if (outcome.cancelLongPress) clock.cancelLongPress()
        if (outcome.cancelRepeat) clock.cancelRepeat()
        rewake()
        // another finger still down on the key keeps it pressed, its bubble too (14 键's UI typed fast)
        val alone = alone(pointerId)
        if (outcome.releasePressedState && alone) key.showPressed(false)
        if (outcome.pressAgain) key.showPressed(true)
        if (!outcome.dispatchMove) return true
        dispatchGestureEvent(
            GestureType.Move, x, y, outcome.countX, outcome.countY,
            countCrossY = outcome.countCrossY, tapGone = recognizer.tapGone && alone,
        )
        return true
    }

    private fun alone(pointerId: Int) =
        (0 until POINTER_IDS).none { it != pointerId && !downs[it * 2].isNaN() }

    private fun dispatchGestureEvent(
        type: GestureType,
        x: Float,
        y: Float,
        countX: Int = 0,
        countY: Int = 0,
        cancelled: Boolean = false,
        countCrossY: Int = 0,
        tapGone: Boolean = false,
        lastFinger: Boolean = true,
    ) {
        val event = Event(
            type, recognizer.gestureConsumed, x, y,
            countX, countY, recognizer.swipeTotalX, recognizer.swipeTotalY, cancelled, recognizer.swipedY, countCrossY,
            tapGone, lastFinger,
        )
        val consumed = key.onGesture(event) ?: return
        if (consumed) {
            recognizer.markGestureConsumed()
        }
    }

    companion object {
        const val NEVER = KeyHoldClock.NEVER

        // MotionEvent's values, which the platforms' touches are put in
        const val ACTION_DOWN = 0
        const val ACTION_UP = 1
        const val ACTION_MOVE = 2
        const val ACTION_CANCEL = 3
        const val INVALID_POINTER = -1

        // MotionEvent pointer ids run 0 to 31
        private const val POINTER_IDS = 32
    }
}
