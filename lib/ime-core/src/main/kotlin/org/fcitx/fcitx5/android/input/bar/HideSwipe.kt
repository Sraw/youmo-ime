/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

/** A swipe on ⌄: the toolbar's, which hides the keyboard, and the candidates'. */
object HideSwipe {
    enum class Does { Hide, NumberRow }

    /** [turn]: the arrow's angle, null where it stays. */
    data class Answer(val does: Does?, val turn: Float?)

    data class Button(val width: Int, val height: Int, val thresholdX: Float, val thresholdY: Float)
}
