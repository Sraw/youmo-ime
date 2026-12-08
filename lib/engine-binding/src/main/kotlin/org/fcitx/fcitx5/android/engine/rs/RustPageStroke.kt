/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.input.keyboard.PageStrokeTouch.Route

/**
 * 展开候选's touch while strokes are drawn there, decided by the board crate's `PageStrokeTouch` through plain JNI (the
 * ffi crate's `board_touch_door.rs`), as ime-core's. Main thread only; it calls nothing back. Where the library did not
 * load the list has every touch ([loaded] false: none is to come here).
 */
class RustPageStroke {
    val loaded: Boolean get() = TouchLibrary.loaded

    private val handle: Long by lazy(LazyThreadSafetyMode.NONE) {
        check(loaded) { "no library: the touch is the list's" }
        make().also { made -> Cleaner.getCleaner().register(this) { release(made) } }
    }

    private var history = FloatArray(INITIAL_HISTORY)
    private var past = 0

    var pointer = NO_POINTER
        private set

    /** For the cell to tap there. */
    var downX = 0f
        private set
    var downY = 0f
        private set

    /** [Route.STROKE]'s: `h s p n z`. */
    var stroke: Char? = null
        private set

    var shown = false
        private set
    var active = false
        private set

    /** The trail's places, x and y in turn, [count] numbers of it, as [readPoints] left them. */
    var points = FloatArray(0)
        private set
    var count = 0
        private set

    private fun told(answer: Int): Route {
        shown = answer and SHOWN != 0
        active = answer and ACTIVE != 0
        if (!active) pointer = NO_POINTER
        val route = ROUTES[answer and ROUTE_MASK]
        stroke = if (route == Route.STROKE) (answer shr STROKE_SHIFT).toChar() else null
        return route
    }

    /** Distances in px; a move after [longPressMillis] with no stroke started is the cell's long press's. */
    @Suppress("LongParameterList")
    fun down(pointerId: Int, x: Float, y: Float, time: Long, start: Float, lift: Float, slop: Float, longPressMillis: Long): Route {
        pointer = pointerId
        downX = x
        downY = y
        past = 0
        return told(down(handle, pointerId, x, y, time, start, lift, slop, longPressMillis))
    }

    /** A place before the next [move]'s. */
    fun add(x: Float, y: Float) {
        if (past + 2 > history.size) history = history.copyOf(history.size * 2)
        history[past++] = x
        history[past++] = y
    }

    fun move(x: Float, y: Float, time: Long): Route {
        val n = past
        past = 0
        return told(move(handle, x, y, time, history, n))
    }

    fun pointerUp(pointerId: Int, x: Float, y: Float, time: Long): Route = told(pointerUp(handle, pointerId, x, y, time))

    fun up(x: Float, y: Float, time: Long): Route = told(up(handle, x, y, time))

    fun cancel() {
        told(cancel(handle))
    }

    fun readPoints() {
        count = points(handle, points)
        if (count <= points.size) return
        points = FloatArray(count * 2)
        count = points(handle, points)
    }

    @Suppress("LongParameterList")
    private external fun down(
        handle: Long, pointerId: Int, x: Float, y: Float, time: Long, start: Float, lift: Float, slop: Float, longPressMillis: Long,
    ): Int
    private external fun move(handle: Long, x: Float, y: Float, time: Long, history: FloatArray, n: Int): Int
    private external fun pointerUp(handle: Long, pointerId: Int, x: Float, y: Float, time: Long): Int
    private external fun up(handle: Long, x: Float, y: Float, time: Long): Int
    private external fun cancel(handle: Long): Int
    private external fun points(handle: Long, into: FloatArray): Int

    private companion object {
        const val NO_POINTER = -1
        const val INITIAL_HISTORY = 32
        val ROUTES = arrayOf(Route.LIST, Route.HOLD, Route.CANCEL_LIST, Route.TAP, Route.STROKE, Route.NONE)

        // board_touch_door.rs's answer
        const val ROUTE_MASK = 7
        const val SHOWN = 1 shl 3
        const val ACTIVE = 1 shl 4
        const val STROKE_SHIFT = 5

        @JvmStatic external fun make(): Long
        @JvmStatic external fun release(handle: Long)
    }
}
