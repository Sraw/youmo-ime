/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar.ui

import android.content.Context
import android.view.View
import androidx.constraintlayout.widget.ConstraintLayout
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import splitties.dimensions.dp
import splitties.views.dsl.constraintlayout.centerVertically
import splitties.views.dsl.constraintlayout.constraintLayout
import splitties.views.dsl.constraintlayout.endOfParent
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.startOfParent
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add

class CandidateUi(override val ctx: Context, theme: Theme, private val horizontalView: View) : Ui {

    val expandButton = ToolButton(ctx, BarIcons.CANDIDATES_EXPAND, theme).apply {
        id = R.id.expand_candidate_btn
        visibility = View.INVISIBLE
        fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
    }

    // shown with 联想's words alone
    val dropPredictionsButton = ToolButton(ctx, BarIcons.PREDICTIONS_CLOSE, theme).apply {
        id = R.id.drop_predictions_btn
        visibility = View.GONE
        contentDescription = ctx.getString(R.string.drop_predictions)
        fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
    }

    // turned off from here as a character is written; greyed where it does not write, as the toolbar's
    val handwritingButton = ToolButton(ctx, BarIcons.HANDWRITING, theme).apply {
        id = R.id.candidate_handwriting_btn
        visibility = View.GONE
        contentDescription = ctx.getString(R.string.handwriting)
        fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
    }

    private var layout: ToolbarConfig.Layout? = null

    /** The idle bar's: 手写 put in the slot it has there, so it never moves as the words come and go. */
    fun arrange(layout: ToolbarConfig.Layout) {
        if (layout == this.layout) return
        this.layout = layout
        place()
    }

    fun showCross(shown: Boolean) {
        val v = if (shown) View.VISIBLE else View.GONE
        if (dropPredictionsButton.visibility == v) return
        dropPredictionsButton.visibility = v
        place()
    }

    /** [View.INVISIBLE] keeps its slot, the × not moving. */
    fun showHandwriting(visibility: Int) {
        if (handwritingButton.visibility == visibility) return
        handwritingButton.visibility = visibility
        place()
    }

    // each from the bar's end by whole slots, not chained: a gone button in a chain collapses and the next one moves
    private fun place() {
        val width = root.width
        val slots = layout?.slots(width, ctx.dp(KawaiiBarComponent.buttonWidthDp(ctx)))
        val cell = slots?.cellPx?.takeIf { width > 0 } ?: ctx.dp(KawaiiBarComponent.buttonWidthDp(ctx))
        val pinned = layout?.pinned.orEmpty()
        // ⌄ takes the last slot: 手写 there on the idle bar goes just before it
        val written = (pinned.size - 1 - pinned.indexOf(ToolbarButton.Handwriting)).takeIf { ToolbarButton.Handwriting in pinned }
            ?.coerceAtLeast(1) ?: 1
        val cross = if (handwritingButton.visibility == View.GONE) 1 else written + 1
        val words = if (dropPredictionsButton.visibility == View.GONE) cross else cross + 1
        set(expandButton, cell, 0)
        set(handwritingButton, cell, written * cell)
        set(dropPredictionsButton, cell, cross * cell)
        set(horizontalView, null, words * cell)
        val icon = minOf(ctx.dp(KawaiiBarComponent.ICON_DP), cell - ctx.dp(IdleUi.ICON_MARGIN_DP)).coerceAtLeast(1)
        listOf(expandButton, handwritingButton, dropPredictionsButton).forEach { it.fixIconSize(icon) }
    }

    private fun set(view: View, width: Int?, end: Int) {
        val p = view.layoutParams as ConstraintLayout.LayoutParams
        if ((width == null || p.width == width) && p.marginEnd == end) return
        if (width != null) p.width = width
        p.marginEnd = end
        view.layoutParams = p
    }

    // never narrower than a 40 dp touch target; slots of the idle bar's width once arranged
    override val root = ctx.constraintLayout {
        val size = dp(KawaiiBarComponent.heightDp(ctx))
        val width = dp(KawaiiBarComponent.buttonWidthDp(ctx))
        add(expandButton, lParams(width, size) {
            centerVertically()
            endOfParent()
        })
        add(handwritingButton, lParams(width, size) {
            centerVertically()
            endOfParent(width)
        })
        add(dropPredictionsButton, lParams(width, size) {
            centerVertically()
            endOfParent(width)
        })
        add(horizontalView, lParams {
            centerVertically()
            startOfParent()
            endOfParent(width)
        })
        addOnLayoutChangeListener { _, left, _, right, _, oldLeft, _, oldRight, _ ->
            if (right - left != oldRight - oldLeft) post { place() }
        }
    }
}
