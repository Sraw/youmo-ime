/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import java.util.Calendar
import kotlin.math.abs

/**
 * The lift after a vertical swipe on a key: each key has an up and a down slot, 上滑 and 下滑 each on or off. A
 * character key swiped a way that is off or to an empty slot types itself here (a touch that left its key is no
 * tap); both ways off, a swipe off is how a press is taken back. A function key is left as it was. Swiped and back is cancelled.
 * Up and down alone: left and right are the Rust board's only, held by its own tests, not by parity with this oracle.
 */
object KeySwipe {

    /** [hasFirst]: its long press has a first ([SwipeSlot.First]'s). */
    data class Key(val char: Boolean, val up: SwipeSlot, val down: SwipeSlot, val hasFirst: Boolean = true) {
        companion object {
            /** A key no layout names (a panel's, 注音九键's ˉ): its first the way [orientation] puts presets, flipped with them; no corner. */
            fun unnamed(orientation: SwipeOrientation, hasFirst: Boolean): Key {
                val firstUp = orientation == SwipeOrientation.FirstUp
                return Key(
                    char = true,
                    up = if (firstUp) SwipeSlot.First else SwipeSlot.Empty,
                    down = if (firstUp) SwipeSlot.Empty else SwipeSlot.First,
                    hasFirst = hasFirst,
                )
            }
        }
    }

    /** [left], [right]: a character key's alone (a function key's sideways swipes are its own: the cursor, 选字删除). */
    data class Ways(val up: Boolean, val down: Boolean, val left: Boolean = false, val right: Boolean = false) {
        /** Up and down off: 0.5's 禁用, a function key's tap kept. */
        val allOff: Boolean get() = !up && !down

        /** Off for a character key, all four. */
        val charsOff: Boolean get() = allOff && !sideways

        val sideways: Boolean get() = left || right

        fun on(way: SwipeWay): Boolean = when (way) {
            SwipeWay.Up -> up
            SwipeWay.Down -> down
            SwipeWay.Left -> left
            SwipeWay.Right -> right
        }

        /** A move by [dx], [dy] (y down) along its longer axis, a tie vertical, and that way one of these. */
        fun along(dx: Float, dy: Float): Boolean = when {
            abs(dy) >= abs(dx) -> if (dy < 0f) up else dy > 0f && down
            dx < 0f -> left
            else -> right
        }

        // the board crate's replay text: left and right said only once on, so the golden text from before them stays
        override fun toString(): String = "Ways(up=$up, down=$down${if (sideways) ", left=$left, right=$right" else ""})"

        companion object {
            val Both = Ways(up = true, down = true)
            val None = Ways(up = false, down = false)

            /** As the settings have them: 滑行输入 ([glide], the setting) takes every sideways move first, so no left nor right swipe with it on. */
            fun effective(up: Boolean, down: Boolean, left: Boolean, right: Boolean, glide: Boolean) = Ways(up, down, left && !glide, right && !glide)
        }
    }

    /**
     * The ways of [key] the user set to a text or a command, of [ways] on: swiped so, the key's own wins over
     * 笔画筛选's stroke. Presets (长按首选, the key's shortcut) and empty slots leave the stroke drawn.
     */
    fun ownWays(slots: SwipeSlots, key: String, ways: Ways): Ways {
        fun own(way: SwipeWay) = ways.on(way) && slots.isSet(key, way) && slots.resolve(key, way).let { it is SwipeSlot.Text || it is SwipeSlot.Command }
        return Ways(own(SwipeWay.Up), own(SwipeWay.Down), own(SwipeWay.Left), own(SwipeWay.Right))
    }

    sealed interface Outcome {
        data object Symbol : Outcome

        /** Never [KeyShortcut.None]. */
        data class Shortcut(val shortcut: KeyShortcut) : Outcome

        data object Tap : Outcome

        /** The key's tap neither. */
        data object Cancel : Outcome

        /** The key's own handling (a tap, or nothing) stands. */
        data object None : Outcome
    }

    sealed interface Preview {
        data object Own : Preview
        data object Symbol : Preview
        data class Shortcut(val shortcut: KeyShortcut) : Preview
    }

    /** In a [password] field a command reading the field is not run; a variables text that fills nothing is an empty slot. */
    @Suppress("LongParameterList")
    fun decide(
        key: Key,
        ways: Ways,
        totalY: Int,
        swiped: Boolean,
        consumed: Boolean,
        cancelled: Boolean,
        password: Boolean,
        now: () -> Calendar,
    ): Outcome {
        // both off is 0.5.0's 禁用: no swipe on any key, a function key's tap kept as a character key's is
        if (consumed || cancelled || ways.allOff) return Outcome.None
        if (!swiped && totalY == 0) return Outcome.None
        if (totalY == 0) return Outcome.Cancel
        val up = totalY < 0
        // a slot with nothing: a character key's tap, a function key as it was
        val nothing = if (key.char) Outcome.Tap else Outcome.None
        if (!(if (up) ways.up else ways.down)) return nothing
        return when (val slot = if (up) key.up else key.down) {
            SwipeSlot.First -> if (key.hasFirst) Outcome.Symbol else nothing
            SwipeSlot.Empty -> nothing
            is SwipeSlot.Text -> if (slot.variables && TextVariables.expand(slot.text, now()).isEmpty()) nothing else run(slot.shortcut, password) ?: nothing
            is SwipeSlot.Command -> run(slot.shortcut, password) ?: nothing
        }
    }

    private fun run(shortcut: KeyShortcut, password: Boolean): Outcome? = when {
        shortcut == KeyShortcut.None -> null
        password && shortcut is KeyShortcut.Command && shortcut.command.readsField -> Outcome.Cancel
        else -> Outcome.Shortcut(shortcut)
    }

    /** What its lift would do. */
    fun preview(key: Key, ways: Ways, totalY: Int, password: Boolean, now: () -> Calendar): Preview =
        when (val outcome = decide(key, ways, totalY, swiped = true, consumed = false, cancelled = false, password, now)) {
            Outcome.Symbol -> Preview.Symbol
            is Outcome.Shortcut -> Preview.Shortcut(outcome.shortcut)
            else -> Preview.Own
        }
}
