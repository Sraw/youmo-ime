/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.keyboard.SpaceCursor.Line
import org.junit.Assert.assertEquals
import org.junit.Test

class SpaceCursorTest {
    @Test
    fun theLinesAVerticalMoveSends() {
        assertRows(
            "a multi-line field: a line a step, up" to { assertEquals(listOf(Line.Up, Line.Up), SpaceCursor.vertical(-2, multiLine = true, composing = false)) },
            "a multi-line field: a line a step, down" to { assertEquals(listOf(Line.Down), SpaceCursor.vertical(1, multiLine = true, composing = false)) },
            "no step, no line" to { assertEquals(emptyList<Line>(), SpaceCursor.vertical(0, multiLine = true, composing = false)) },
            "a single-line field has no lines to go to" to { assertEquals(emptyList<Line>(), SpaceCursor.vertical(-1, multiLine = false, composing = false)) },
            "while composing the move is the composition's" to { assertEquals(emptyList<Line>(), SpaceCursor.vertical(2, multiLine = true, composing = true)) },
        )
    }
}
