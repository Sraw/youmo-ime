/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy.Display
import org.fcitx.fcitx5.android.input.keyboard.KeyHoldClock.Companion.NEVER

/**
 * What the bar with no input in progress has to choose from ([IdleUiPolicy]) and what it shows: a clip till its time is
 * up, a sum till the cursor moves, the toolbar as the user left it. Every change is followed by [decide] but
 * [menuTapped], which answers for itself.
 */
class IdleBar {

    var shown = Display.Empty
        private set

    /** Uptime ms the platform is to [dropClip] at, asked again after each call here; [NEVER] for none. */
    var wakeAt = NEVER
        private set

    var calculation: CalculationOffer? = null
        private set

    private var isClipboardFresh = false
    private var isInlineSuggestionPresent = false
    private var isPasswordField = false
    private var isNumberLayout = false
    private var isNumberRowAsked = false
    private var isToolbarManuallyToggled = false

    // a password's toolbar open by default: folded by the menu key, kept so till the next field
    private var isToolbarShut = false

    // the toolbar the user had open before folding a password's: open again from the next field on
    private var isToolbarOpenPastShut = false

    val offersNumberRow get() = IdleUiPolicy.offersNumberRow(isPasswordField, isNumberLayout)

    /** What to show instead, null for no change; [moreOnly]: nothing of the toolbar's to show ([ToolbarConfig.Layout.moreOnly]). */
    fun decide(moreOnly: Boolean): Display? {
        val display = IdleUiPolicy.decide(
            IdleUiPolicy.Inputs(
                isNumberRowAsked = isNumberRowAsked, isClipboardFresh = isClipboardFresh, isInlineSuggestionPresent = isInlineSuggestionPresent,
                isPasswordField = isPasswordField, isNumberLayout = isNumberLayout,
                isToolbarManuallyToggled = isToolbarManuallyToggled && !moreOnly,
                isCalculationPresent = calculation != null, isToolbarShut = isToolbarShut,
            )
        )
        if (display == shown) return null
        shown = display
        return display
    }

    /** Where the toolbar has buttons: else the menu key is ⋯. The [Display] as [decide]'s. */
    fun menuTapped(now: Long): Display? {
        val over = shown != Display.Empty && shown != Display.Toolbar
        if (shown == Display.Toolbar) {
            // the first fold only: a later one would take the user's expand in this field for one elsewhere
            if (offersNumberRow && !isToolbarShut) isToolbarOpenPastShut = isToolbarManuallyToggled
            isToolbarManuallyToggled = false
            isToolbarShut = true
        } else {
            isToolbarManuallyToggled = true
        }
        // let go, or the next evaluation would take the toolbar back to it; one under a calculation or the number row,
        // not yet seen, kept
        if (shown == Display.Clipboard) dropClip()
        // a clip not yet seen, its time anew
        if (wakeAt != NEVER) wakeAt = now + ClipboardHint.MS
        if (!over) return decide(moreOnly = false)
        shown = Display.Toolbar
        return shown
    }

    /** An [empty] one ends the hint before its time, which still runs out. */
    fun copied(empty: Boolean, now: Long) {
        isClipboardFresh = !empty
        if (!empty) wakeAt = now + ClipboardHint.MS
    }

    /** Its time up, used, or the hint turned off. */
    fun dropClip() {
        isClipboardFresh = false
        wakeAt = NEVER
    }

    fun fieldStarted(isPassword: Boolean) {
        isPasswordField = isPassword
        isInlineSuggestionPresent = false
        calculation = null
        isNumberRowAsked = false
        if (isToolbarShut && isToolbarOpenPastShut) isToolbarManuallyToggled = true
        isToolbarShut = false
        isToolbarOpenPastShut = false
    }

    fun layoutSwitched(isNumber: Boolean) {
        isNumberLayout = isNumber
    }

    /** The toolbar as a new bar's, folded or not as set. */
    fun keyboardsRemade() {
        isToolbarManuallyToggled = false
    }

    fun askNumberRow(asked: Boolean) {
        isNumberRowAsked = asked
    }

    fun inlineSuggestions(present: Boolean) {
        isInlineSuggestionPresent = present
    }

    /** Offered till the cursor leaves [at], the end of the sum's `=`. */
    fun offer(worked: Calculation.Worked, at: Int) {
        calculation = CalculationOffer(worked, at)
    }

    /** False where none was offered. */
    fun dropCalculation(): Boolean = (calculation != null).also { calculation = null }

    /** Whether a sum went with it. */
    fun cursorMoved(start: Int, end: Int): Boolean = calculation?.keeps(start, end) == false && dropCalculation()
}
