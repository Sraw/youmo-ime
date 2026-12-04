/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy.Display
import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy.Inputs
import org.junit.Assert.assertEquals
import org.junit.Test

class IdleUiPolicyTest {

    private val quiet = Inputs(
        isNumberRowAsked = false,
        isClipboardFresh = false,
        isInlineSuggestionPresent = false,
        isPasswordField = false,
        isNumberLayout = false,
        isToolbarManuallyToggled = false,
        isCalculationPresent = false,
        isToolbarShut = false,
    )

    private fun decide(change: Inputs.() -> Inputs) = IdleUiPolicy.decide(quiet.change())

    @Test
    fun whatTheIdleBarShows() = assertRows(
        "with nothing going on the toolbar is closed" to { assertEquals(Display.Empty, IdleUiPolicy.decide(quiet)) },
        "the toolbar opened shows" to { assertEquals(Display.Toolbar, decide { copy(isToolbarManuallyToggled = true) }) },
        "a number row asked for beats everything else" to {
            assertEquals(Display.NumberRow, decide { copy(isClipboardFresh = true, isInlineSuggestionPresent = true, isPasswordField = true, isNumberRowAsked = true) })
        },
        "a number row asked for shows even on a numeric layout" to { assertEquals(Display.NumberRow, decide { copy(isNumberRowAsked = true, isNumberLayout = true) }) },
        "a number row asked for comes before a sum's result" to { assertEquals(Display.NumberRow, decide { copy(isCalculationPresent = true, isNumberRowAsked = true) }) },
        "a sum's result comes before the clipboard" to { assertEquals(Display.Calculation, decide { copy(isCalculationPresent = true, isClipboardFresh = true) }) },
        "a sum's result comes before a password's toolbar" to { assertEquals(Display.Calculation, decide { copy(isCalculationPresent = true, isPasswordField = true) }) },
        "a fresh clipboard beats an inline suggestion" to { assertEquals(Display.Clipboard, decide { copy(isClipboardFresh = true, isInlineSuggestionPresent = true) }) },
        "an inline suggestion beats a password's toolbar" to { assertEquals(Display.InlineSuggestion, decide { copy(isInlineSuggestionPresent = true, isPasswordField = true) }) },
        // the number row is a button there, no longer over the toolbar
        "a password field opens the toolbar, not the number row" to { assertEquals(Display.Toolbar, decide { copy(isPasswordField = true) }) },
        "a password's toolbar folded there stays folded" to { assertEquals(Display.Empty, decide { copy(isPasswordField = true, isToolbarShut = true) }) },
        "folded in a password field, opened again it shows" to {
            assertEquals(Display.Toolbar, decide { copy(isPasswordField = true, isToolbarShut = true, isToolbarManuallyToggled = true) })
        },
        "a numeric password keeps the user's toolbar rule" to { assertEquals(Display.Empty, decide { copy(isPasswordField = true, isNumberLayout = true) }) },
        "a numeric password's toolbar opened shows" to {
            assertEquals(Display.Toolbar, decide { copy(isPasswordField = true, isNumberLayout = true, isToolbarManuallyToggled = true) })
        },
        "folding elsewhere changes nothing" to { assertEquals(Display.Empty, decide { copy(isToolbarShut = true) }) },
        "the number row swiped away leaves the password's toolbar" to { assertEquals(Display.Toolbar, decide { copy(isPasswordField = true, isNumberRowAsked = false) }) },
    )

    @Test
    fun theNumberRowIsOfferedInAPasswordFieldWithoutDigitKeys() {
        assertEquals(true, IdleUiPolicy.offersNumberRow(isPasswordField = true, isNumberLayout = false))
        assertEquals(false, IdleUiPolicy.offersNumberRow(isPasswordField = true, isNumberLayout = true))
        assertEquals(false, IdleUiPolicy.offersNumberRow(isPasswordField = false, isNumberLayout = false))
    }
}
