/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** After the space's sideways slide has moved the cursor, a slide up or down moves it a line. */
object SpaceCursor {
    enum class Line { Up, Down }

    /** Finger up negative; only in a [multiLine] field (a single line's Up moves the focus); nothing while [composing]. */
    fun vertical(steps: Int, multiLine: Boolean, composing: Boolean): List<Line> =
        if (steps == 0 || !multiLine || composing) emptyList()
        else List(kotlin.math.abs(steps)) { if (steps < 0) Line.Up else Line.Down }
}
