/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.glide.GlideLayout

/** A touch on a keyboard's letters that may be a glide, a stroke (笔画筛选) or ink; its keys are [Port]'s `P`. */
object GlideInputTouch {
    /** The keyboard's side; read at each touch. Places and coordinates are in the keyboard's pixels. */
    interface Port<P> {
        /** An input method that reads one, the setting on, a field where words are typed. */
        val enabled: Boolean

        /** Where the scene draws it: the nine keys' several on one. */
        fun letters(): List<Pair<Char, P>>

        /** Empty where it is nowhere now. */
        fun place(key: P, out: Box)

        val longPressMillis: Long
        val strokes: Boolean
        fun stroked(path: FloatArray)

        /** 笔画筛选灵敏度 as stored, by `StrokeLift`'s order: the board crate makes it pixels of the pressed key's height. */
        val strokeLiftLevel: Int get() = 1

        /** Pixels per dp, for the board crate's bounds on [strokeLiftLevel]. */
        val density: Float get() = 1f

        /** The key at a down never starts a stroke (只从没有下滑命令的键起笔). */
        fun keyOnly(x: Float, y: Float): Boolean = false

        /** A stroke lifted too short to be one. */
        fun tapKey(x: Float, y: Float)

        /** Besides the letters (九键's 1), by their cells: the gap between one and a letter goes as between two letters. */
        fun strokeKeys(): List<P>

        /** The user's own swipe ways of the key at a stroke's down which a stroke along gives way to. */
        fun ownWays(x: Float, y: Float): KeySwipe.Ways

        /** A key's own swipe holds its touch now (滑选, a menu it opened): no glide nor stroke takes the touch from it. */
        val keyHolds: Boolean

        val ink: Ink?
        val writes: Boolean

        /** The letters' hit areas and Shift's. */
        fun writingArea(x: Float, y: Float): Boolean
        fun glided(path: FloatArray, layout: GlideLayout)
        fun log(line: String)

        /** 两指手势 on, and no screen reader, which takes two fingers itself. */
        val twoFingers: Boolean get() = false

        /** Two fingers swiped together, by the way's order (up, down, left, right); their keys already cancelled. */
        fun twoFinger(way: Int) {}
    }

    /** Ink written on the keys. */
    interface Ink {
        val loadable: Boolean
        fun down(x: Float, y: Float)
        fun move(x: Float, y: Float)
        fun up(time: Long)

        /** The strokes before still end their piece. */
        fun cancel()
    }

    /**
     * One touch event in Android's MotionEvent shape; [index] is the pointer that went down or up. A platform that
     * hands over several changed touches at once (UIKit's touchesBegan, ArkUI's changedTouches) splits them into
     * one event per finger, each with every finger still down in it. [Action.DOWN] is the first finger alone, the
     * rest [Action.POINTER_DOWN]; likewise [Action.UP] is the last lift, the rest [Action.POINTER_UP].
     * [historySize] is 0 where the platform keeps no places between events.
     */
    interface Event {
        val action: Action
        val index: Int
        val time: Long
        val historySize: Int
        fun id(i: Int): Int
        fun x(i: Int): Float
        fun y(i: Int): Float
        fun historicalX(i: Int, h: Int): Float
        fun historicalY(i: Int, h: Int): Float
    }

    enum class Action { DOWN, POINTER_DOWN, MOVE, POINTER_UP, UP, CANCEL, OTHER }

    /** What becomes of an event: [KEYS] the keys' (kept all the same where [KEYS_KEPT]), else the glide's, [REDRAW] it drawn anew. */
    enum class Out { TAKEN, REDRAW, KEYS, KEYS_KEPT, CANCEL_KEYS }

    /** An integer rectangle, as Android's Rect reads one: in the platform's pixels, rounded by its side (iOS's points scaled first). */
    class Box {
        var left = 0
        var top = 0
        var right = 0
        var bottom = 0

        fun set(left: Int, top: Int, right: Int, bottom: Int) {
            this.left = left
            this.top = top
            this.right = right
            this.bottom = bottom
        }
    }

    // how long a quick short stroke waits after its lift: fast typing's next key comes down within ~40ms, a stroke
    // drawn on purpose is looked at first
    const val HOLD_MS = 150L
}
