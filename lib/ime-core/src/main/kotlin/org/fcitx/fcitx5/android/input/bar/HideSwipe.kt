/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.hypot

/** A swipe on ⌄: the toolbar's, which hides the keyboard, and the candidates'. */
object HideSwipe {
    enum class Does { Hide, NumberRow }

    /** [turn]: the arrow's angle, null where it stays. */
    data class Answer(val does: Does?, val turn: Float?)

    data class Button(val width: Int, val height: Int, val thresholdX: Float, val thresholdY: Float)

    private const val TURN = 10f
    private const val ACROSS = 90f
    private val DOWN = -45f..45f

    /**
     * Where the number row is offered, the angle from the button's centre decides: within 45° of down hides the
     * keyboard, any other shows the number row. Elsewhere a swipe mostly down hides it.
     */
    fun of(e: KeyGesture.Event, button: Button, offersNumberRow: Boolean, rtl: Boolean): Answer {
        val up = e.type == KeyGesture.GestureType.Up
        if (!offersNumberRow) {
            val down = abs(e.totalY) > abs(e.totalX) && e.totalY > 0
            return Answer(Does.Hide.takeIf { up && !e.cancelled && down }, null)
        }
        // `e.x` and `e.y` are relative to the view's top-left corner
        val x = e.x - button.width / 2f
        val y = e.y - button.height / 2f
        // the button is ↓, so apply -90 degrees offset
        val angle = atan2(-x, y) * (180f / PI.toFloat())
        val down = angle in DOWN
        if (up) {
            val far = hypot(x, y) > if (down) button.thresholdY else button.thresholdX
            return Answer((if (down) Does.Hide else Does.NumberRow).takeIf { far && !e.cancelled }, 0f)
        }
        if (e.type != KeyGesture.GestureType.Move) return Answer(null, null)
        val across = abs(angle).coerceIn(ACROSS - TURN, ACROSS + TURN)
        return Answer(null, if (down) angle.coerceIn(-TURN, TURN) else if (rtl) -across else across)
    }

    /** The candidates' ⌄ swiped down at all hides the keyboard. */
    fun hides(e: KeyGesture.Event) = e.type == KeyGesture.GestureType.Up && !e.cancelled && e.totalY > 0
}
