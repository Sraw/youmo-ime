/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.input.keyboard.KeyHoldClock

/**
 * A finger on a scroll column, decided by the board crate's `ScrollColumnTouch` through plain JNI (the ffi crate's
 * `board_touch_door.rs`), as ime-core's. Main thread only; it calls nothing back. Where the library did not load the
 * column scrolls and clicks, no menu opening.
 */
class RustScrollTouch<T : Any>(slop: Int) {
    // at the first touch, not with the view: a view made before the library's load off the main thread would load it here
    private val handle: Long by lazy(LazyThreadSafetyMode.NONE) {
        if (TouchLibrary.loaded) make(slop).also { made -> Cleaner.getCleaner().register(this) { release(made) } } else NOT_LOADED
    }

    private var item = NONE
    private var pressed: T? = null

    /** [KeyHoldClock.NEVER] for none. */
    var wakeAt = KeyHoldClock.NEVER
        private set

    /** Whether its events go on to the view. */
    val live: Boolean get() = handle == NOT_LOADED || live(handle)

    /** Before the view has it. [pressed]: null for none and for a syllable, which is the typing's and no list's. */
    @Suppress("LongParameterList")
    fun down(nowMs: Long, x: Float, y: Float, scrolled: Int, item: Int, pressed: T?, delayMs: Long) {
        this.item = item
        this.pressed = pressed
        if (handle != NOT_LOADED) wakeAt = down(handle, nowMs, x, y, scrolled, if (pressed == null) NONE else item, delayMs)
    }

    /** After the view had it. */
    fun moved(x: Float, y: Float, scrolled: Int) {
        if (handle != NOT_LOADED) wakeAt = moved(handle, x, y, scrolled)
    }

    fun up() {
        if (handle != NOT_LOADED) wakeAt = up(handle)
    }

    /** The place whose menu is due, -1 for none: [now] has another item there if the list changed under the finger. */
    fun wake(nowMs: Long, now: (Int) -> T?): Int {
        if (handle == NOT_LOADED) return NONE
        val due = wake(handle, nowMs, pressed != null && now(item) == pressed)
        if (nowMs >= wakeAt) wakeAt = KeyHoldClock.NEVER
        return due
    }

    fun menuOpened() {
        if (handle != NOT_LOADED) menuOpened(handle)
    }

    /** Another finger landed on the column: two are no tap. Whether the view's press goes too. */
    fun crowded(scrolled: Int): Boolean {
        // no library: still no tap, else two fingers pick an item
        if (handle != NOT_LOADED && !crowded(handle, scrolled)) return false
        wakeAt = KeyHoldClock.NEVER
        return true
    }

    /** Whether the view is told: a menu opened told it already. */
    fun cancel(): Boolean {
        wakeAt = KeyHoldClock.NEVER
        return handle == NOT_LOADED || cancel(handle)
    }

    @Suppress("LongParameterList")
    private external fun down(handle: Long, nowMs: Long, x: Float, y: Float, scrolled: Int, item: Int, delayMs: Long): Long
    private external fun moved(handle: Long, x: Float, y: Float, scrolled: Int): Long
    private external fun up(handle: Long): Long
    private external fun wake(handle: Long, nowMs: Long, there: Boolean): Int
    private external fun menuOpened(handle: Long)
    private external fun live(handle: Long): Boolean
    private external fun crowded(handle: Long, scrolled: Int): Boolean
    private external fun cancel(handle: Long): Boolean

    companion object {
        private const val NOT_LOADED = 0L
        private const val NONE = -1

        /** The item [at] px from the list's start, -1 for none. */
        fun itemAt(at: Float, itemSize: Int, count: Int): Int = if (TouchLibrary.loaded) placeAt(at, itemSize, count) else NONE

        /** The item a column rests on, its first in view, [scrolled] px in with [show] in view; -1 where the library did not load. */
        fun restItem(scrolled: Float, itemSize: Int, count: Int, show: Int): Int =
            if (TouchLibrary.loaded) restAt(scrolled, itemSize.toFloat(), count, show) else NONE

        @JvmStatic private external fun placeAt(at: Float, itemSize: Int, count: Int): Int
        @JvmStatic private external fun restAt(scrolled: Float, itemSize: Float, count: Int, show: Int): Int
        @JvmStatic private external fun make(slop: Int): Long
        @JvmStatic private external fun release(handle: Long)
    }
}
