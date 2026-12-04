/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

/** What the bar shows with no input in progress; [decide] is the priority order. */
object IdleUiPolicy {

    enum class Display { Empty, Toolbar, Clipboard, NumberRow, InlineSuggestion, Calculation }

    data class Inputs(
        /** Asked for (the toolbar's 数字行, ⌄ swiped sideways) and not swiped away since. */
        val isNumberRowAsked: Boolean,
        val isClipboardFresh: Boolean,
        val isInlineSuggestionPresent: Boolean,
        val isPasswordField: Boolean,
        val isNumberLayout: Boolean,
        /** Opened by the user this session. */
        val isToolbarManuallyToggled: Boolean,
        /** Offered till the cursor moves. */
        val isCalculationPresent: Boolean,
        /** Folded by the user in this field. */
        val isToolbarShut: Boolean,
    )

    /**
     * The number row asked for, a sum's result, a fresh clip, an inline suggestion, a password field's toolbar (open
     * unless folded there, the number row a button on it; not on a numeric layout), the user's toolbar, nothing.
     */
    fun decide(inputs: Inputs): Display = when {
        inputs.isNumberRowAsked -> Display.NumberRow
        inputs.isCalculationPresent -> Display.Calculation
        inputs.isClipboardFresh -> Display.Clipboard
        inputs.isInlineSuggestionPresent -> Display.InlineSuggestion
        inputs.isPasswordField && !inputs.isNumberLayout && !inputs.isToolbarShut -> Display.Toolbar
        !inputs.isToolbarManuallyToggled -> Display.Empty
        else -> Display.Toolbar
    }

    /** The toolbar's 数字行 button: in a password field, unless its keyboard has the digits already. */
    fun offersNumberRow(isPasswordField: Boolean, isNumberLayout: Boolean) = isPasswordField && !isNumberLayout
}
