/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import android.content.Context
import android.view.View
import android.view.accessibility.AccessibilityManager
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.keyboard.HandwritingMode

/** The bar's 手写: lit while on, greyed in its place where the keys shown are not written on, its tap saying why. */
class HandwritingButton(
    private val context: Context,
    private val open: ManagedPreference.PBool,
    private val im: () -> String,
    private val password: () -> Boolean,
    private val say: (Int) -> Unit,
    /** [writable] changed. */
    private val changed: () -> Unit,
) {
    /** ⋯'s panel, while shown: 手写 is lit or greyed there too. */
    var alsoChanged: (() -> Unit)? = null

    /** The keyboard shown has letters to write on. */
    var letters = true
        set(value) = change(value != field) { field = value }

    /** [HandwritingMode.tempMode]. */
    var tempMode = false
        set(value) = change(value != field) { field = value }

    /** The symbols or emoji are over the keyboard. */
    var picking = false
        set(value) = change(value != field) { field = value }

    private val accessibility = context.getSystemService(AccessibilityManager::class.java)
    private var exploring = accessibility?.isTouchExplorationEnabled == true
        set(value) = change(value != field) { field = value }
    private val onExploring = AccessibilityManager.TouchExplorationStateChangeListener { exploring = it }

    /** The bar shown or gone: a screen reader is told whatever is over the keys. */
    fun watch(shown: Boolean) {
        if (shown) {
            accessibility?.addTouchExplorationStateChangeListener(onExploring)
            exploring = accessibility?.isTouchExplorationEnabled == true
        } else {
            accessibility?.removeTouchExplorationStateChangeListener(onExploring)
        }
    }

    private fun change(differs: Boolean, set: () -> Unit) {
        set()
        if (!differs) return
        changed()
        alsoChanged?.invoke()
    }

    private val offered get() = HandwritingMode.offered(im(), password())

    val writable get() = HandwritingMode.writable(im(), password(), tempMode, letters && !picking, exploring)

    val lit get() = writable && open.getValue()

    val said: String
        get() = context.getString(R.string.handwriting).let { if (writable) it else context.getString(R.string.handwriting_unavailable, it) }

    /** Turned off, the character being written ends and what it read stays typed. */
    fun tap() = when {
        writable -> open.setValue(!open.getValue())
        !offered -> say(R.string.handwriting_not_here)
        exploring -> say(R.string.handwriting_not_exploring)
        else -> say(R.string.handwriting_not_on_these)
    }

    /** The candidates' own, left of ⌄ (联想's × left of it): there while handwriting is on where the toolbar offers it. */
    fun show(candidates: ToolButton) {
        candidates.visibility = if (open.getValue() && offered) View.VISIBLE else View.GONE
        candidates.setOn(writable)
        candidates.available = writable
        candidates.contentDescription = said
    }
}
