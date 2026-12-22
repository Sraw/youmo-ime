/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.view.View
import android.view.ViewGroup
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import splitties.dimensions.dp
import kotlin.math.abs

/**
 * The view's height less the bar kept under the keyboard: laid out, or the height it is being measured to, so the first
 * frame already has the window's own room. Null before either (KeyboardArea.predictedRoom then). Floating has none.
 */
internal class DockedRoom(
    private val view: View,
    private val kept: View,
    private val docked: () -> Boolean,
    private val relayout: () -> Unit,
) {
    // null: predicted
    private var used: Int? = null

    // a layout pass and the insets' coming in one frame post one, not two
    private var posted = false

    // the exact height being measured, till the layout that follows
    private var measuring = 0

    init {
        view.addOnLayoutChangeListener { _, _, top, _, bottom, _, oldTop, _, oldBottom ->
            measuring = 0
            if (bottom - top != oldBottom - oldTop) check()
        }
    }

    private fun now(): Int? = (measuring.takeIf { it > 0 } ?: view.height.takeIf { it > 0 })
        ?.let { it - (kept.layoutParams as ViewGroup.MarginLayoutParams).bottomMargin }

    /**
     * Before the view measures its children: the exact height kept till the layout, and true where the keys are to be worked
     * out first. Keys grown a frame after the window showed (the guess counts a status bar a full-screen app hides) covered
     * fields placed by the first height.
     */
    fun roomChangedBy(heightSpec: Int): Boolean {
        measuring = if (View.MeasureSpec.getMode(heightSpec) == View.MeasureSpec.EXACTLY) View.MeasureSpec.getSize(heightSpec) else 0
        if (measuring == 0) return false
        return docked() && moved()
    }

    private fun moved(): Boolean {
        val now = now() ?: return false
        val was = used
        return was == null || abs(now - was) > view.dp(1)
    }

    /** The system's bar under the window, 0 till [barTold]. */
    var bar = 0
        private set

    private var told = false

    fun barTold(px: Int) {
        if (told && px == bar) return
        told = true
        bar = px
        // floating, a window may be told of none (Android 14 and older: decorFitsSystemWindows)
        if (docked()) KeyboardArea.navReported(view.context, px)
        placeKept()
    }

    /** [kept] laid out for the setting and the [bar], before [take]; the part over the bar. */
    fun placeKept(): Int {
        val (under, over) = if (docked()) KeyboardArea.bottomSpace(KeyboardArea.screen(view.context).copy(imeNavPx = bar)) else 0 to 0
        val at = kept.layoutParams as ViewGroup.MarginLayoutParams
        if (at.bottomMargin != under || at.height != over) kept.updateLayoutParams<ViewGroup.MarginLayoutParams> {
            bottomMargin = under
            height = over
        }
        return over
    }

    fun take(): Int? = now().also { used = it }

    /** [relayout] after this layout, not in it: a layout param changed in a layout pass is lost or loops. */
    fun check() {
        if (!docked() || !moved()) return
        if (posted) return
        posted = true
        view.post {
            posted = false
            // the input view replaced meanwhile (detached, its listeners gone): nothing of it to lay out again
            if (docked() && view.isAttachedToWindow) relayout()
        }
    }
}
