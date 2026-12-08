/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.keys.ScrollLists.Shown
import kotlin.math.abs

/**
 * A finger on a scroll column, whose own view scrolls and clicks its items: when the press opens an item's menu, and what
 * still goes to the view. `scrolled` is how far the view is, [T] what a menu is for. The platform calls [wake] at [wakeAt].
 */
class ScrollColumnTouch<T : Any>(private val slop: Int) {
    private val hold = KeyHoldClock()
    private var downX = 0f
    private var downY = 0f
    private var scrolled = 0
    private var item = -1
    private var pressed: T? = null
    private var gone = false

    // the menu stays after the finger lifts, picked by a tap: its moves and lift until then do nothing
    private var menuShown = false

    /** [KeyHoldClock.NEVER] for none. */
    val wakeAt: Long get() = hold.wakeAt

    /** Whether its events go on to the view. */
    val live: Boolean get() = !gone && !menuShown

    /** Before the view has it. [pressed] at place [item]; null for none and for a syllable, which is the typing's and no list's. */
    fun down(nowMs: Long, x: Float, y: Float, scrolled: Int, item: Int, pressed: T?, delayMs: Long) {
        downX = x
        downY = y
        this.scrolled = scrolled
        this.item = item
        this.pressed = pressed
        if (pressed != null) hold.down(nowMs, delayMs, longPress = true, repeat = false)
    }

    /** After the view had it. Held still: a drag stopped would pick the item it started on. */
    fun moved(x: Float, y: Float, scrolled: Int) {
        if (abs(x - downX) > slop || abs(y - downY) > slop || scrolled != this.scrolled) hold.cancelLongPress()
    }

    fun up() = hold.cancelLongPress()

    /** The place whose menu is due, -1 for none: [now] has another item there if the list changed under the finger. */
    fun wake(nowMs: Long, now: (Int) -> T?): Int {
        if (hold.tick(nowMs) and KeyHoldClock.LONG_PRESS == 0) return -1
        return if (pressed != null && now(item) == pressed) item else -1
    }

    fun menuOpened() {
        menuShown = true
    }

    /** Another finger landed on the column: two are no tap. Whether the view's press goes too, not from a column moved: the drag goes on. */
    fun crowded(scrolled: Int): Boolean {
        if (menuShown || scrolled != this.scrolled) return false
        gone = true
        return cancel()
    }

    /** Whether the view is told: a menu opened told it already. */
    fun cancel(): Boolean {
        hold.cancelLongPress()
        return !menuShown
    }

    companion object {
        /** The item [at] px from the list's start; -1 for none. */
        fun itemAt(at: Float, itemSize: Int, count: Int): Int =
            if (itemSize <= 0 || at < 0) -1 else (at / itemSize).toInt().takeIf { it < count } ?: -1
    }
}

/**
 * A column's list read again. [anew]: another list, from its start; [typing]: the syllables, from their start when they
 * change; [sameItems]: only how they read may have changed (the marks), so a press keeps its item.
 */
data class ScrollRefresh(val anew: Boolean, val typing: Boolean, val sameItems: Boolean, val closesMenu: Boolean) {
    /** [changed]: what it shows. */
    fun cancelsPress(changed: Boolean): Boolean = anew || changed && !sameItems

    /** A list edited in place keeps its place. */
    fun toStart(changed: Boolean): Boolean = anew || typing && changed

    companion object {
        fun of(was: Shown, itemsWere: List<ScrollItem>, shown: Shown, items: List<ScrollItem>): ScrollRefresh {
            val same = shown == was && items == itemsWere
            return ScrollRefresh(anew = shown != was, typing = shown == Shown.Syllables, sameItems = same && shown is Shown.Category, closesMenu = !same)
        }
    }
}
