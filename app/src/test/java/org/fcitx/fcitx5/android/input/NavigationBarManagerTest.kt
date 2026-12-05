/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.NavigationBarManager.Bar
import org.fcitx.fcitx5.android.input.NavigationBarManager.Placing
import org.junit.Assert.assertEquals
import org.junit.Test

/** The board placed or the insets changed: whether the bar is evaluated again, its colour only updated, or nothing. */
class NavigationBarManagerTest {

    private val hidden = Bar(shown = false, roomUnderKeys = true)
    private val shown = Bar(shown = true, roomUnderKeys = true)
    private val gestures = Bar(shown = true, roomUnderKeys = false)

    @Test
    fun aBarReadAnewIsEvaluatedOnlyAfterAnEvaluation() = assertRows(
        // whether the system paints the bar follows shown and room: kept from before, the colour sat on a bar now gone
        "hidden, then shown: evaluated again" to {
            assertEquals(Placing.Evaluate, NavigationBarManager.placing(hidden, shown, evaluated = true, placementChanged = false))
        },
        "buttons, then gestures (no room under the keys): evaluated again" to {
            assertEquals(Placing.Evaluate, NavigationBarManager.placing(shown, gestures, evaluated = true, placementChanged = true))
        },
        "room under the keys changed, the board placed as it was: evaluated again" to {
            assertEquals(Placing.Evaluate, NavigationBarManager.placing(shown, gestures, evaluated = true, placementChanged = false))
        },
        "nothing changed: left alone" to {
            assertEquals(Placing.None, NavigationBarManager.placing(shown, shown, evaluated = true, placementChanged = false))
        },
        // the first evaluation reads the bar itself
        "changed before the first evaluation: not evaluated" to {
            assertEquals(Placing.None, NavigationBarManager.placing(hidden, shown, evaluated = false, placementChanged = false))
        },
        "changed before the first evaluation, the board placed elsewhere: the colour updated" to {
            assertEquals(Placing.Update, NavigationBarManager.placing(hidden, shown, evaluated = false, placementChanged = true))
        },
        "the board placed elsewhere, the bar as it was: the colour updated" to {
            assertEquals(Placing.Update, NavigationBarManager.placing(shown, shown, evaluated = true, placementChanged = true))
        },
    )
}
