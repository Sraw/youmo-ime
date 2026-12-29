/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.view.View
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.constraintlayout.widget.ConstraintLayout.LayoutParams
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.keyboard.WideSide
import org.fcitx.fcitx5.android.input.keyboard.WideSideKeyboard
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard
import org.fcitx.fcitx5.android.utils.unset
import splitties.dimensions.dp
import kotlin.math.ceil

/** The input view's side area, laid over its split dock ([InputView.placeBoard]). */
internal class WideSidePlacing(
    private val parent: ConstraintLayout,
    private val bar: View,
    private val board: View,
    private val leftPadding: View,
    private val rightPadding: View,
    private val keyboards: KeyboardWindow,
    relayout: () -> Unit,
) {
    private var side: WideSideKeyboard? = null

    private val onChange = ManagedPreference.OnChangeListener<WideSide> { _, _ -> relayout() }

    // made at the first size update, which can come before the view is attached
    init {
        if (parent.isAttachedToWindow) ThemeManager.prefs.wideSide.registerOnChangeListener(onChange)
        parent.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) = ThemeManager.prefs.wideSide.registerOnChangeListener(onChange)
            override fun onViewDetachedFromWindow(v: View) = ThemeManager.prefs.wideSide.unregisterOnChangeListener(onChange)
        })
    }

    /** Only a split's dock: never one-handed nor floating. */
    fun decide(placement: SplitKeyboard.Placement?, oneHanded: Boolean, keyboardShown: Boolean, widthDp: Int, cutPx: Pair<Int, Int>): SplitKeyboard.Wide? {
        val narrow = keyboardShown && keyboards.narrowShown
        decided = if (placement == null || oneHanded) null
        else SplitKeyboard.wide(ThemeManager.prefs.wideSide.getValue().side, placement, narrow, widthDp, dpUp(cutPx.first) to dpUp(cutPx.second))
        return decided
    }

    private fun dpUp(px: Int) = ceil(px / parent.resources.displayMetrics.density).toInt()

    private var decided: SplitKeyboard.Wide? = null

    /**
     * A pad leaves the swap button's room between it and the board; columns centre the board, no button. [edges]: the
     * pixels left and right of the keys' [widthDp] (side padding, a cutout), which the side area's places start after.
     */
    fun place(placement: SplitKeyboard.Placement?, widthDp: Int, edges: Pair<Int, Int>, boardHeight: Int, theme: Theme, hideButtons: () -> Unit) {
        val wide = decided
        // the dock's own placing sets no margins: those of a side area before go first
        for (v in listOf(leftPadding, rightPadding, board)) {
            v.updateLayoutParams<LayoutParams> {
                leftMargin = 0
                rightMargin = 0
            }
        }
        if (wide != null && placement != null) dock(wide, placement, widthDp, edges, hideButtons)
        show(wide?.area, edges.first, boardHeight, theme)
    }

    private fun dock(wide: SplitKeyboard.Wide, placement: SplitKeyboard.Placement, widthDp: Int, edges: Pair<Int, Int>, hideButtons: () -> Unit) {
        val area = wide.area
        val (edgeLeft, edgeRight) = edges
        if (area?.kind == SplitKeyboard.AreaKind.PAD) {
            val far = if (placement.side == SplitKeyboard.Dock.LEFT) rightPadding else leftPadding
            far.updateLayoutParams<LayoutParams> {
                if (far === leftPadding) leftMargin = parent.dp(area.xDp + area.widthDp) + edgeLeft
                else rightMargin = parent.dp(widthDp - area.xDp) + edgeRight
            }
            return
        }
        hideButtons()
        val left = area?.xDp ?: wide.boardXDp
        val right = widthDp - (area?.let { it.xDp + it.widthDp } ?: (wide.boardXDp + placement.widthDp))
        listOf(Triple(leftPadding, left, edgeLeft), Triple(rightPadding, right, edgeRight)).forEach { (it, w, edge) ->
            val px = (if (w > 0) parent.dp(w) else 0) + edge
            it.visibility = if (px <= 0) View.GONE else View.VISIBLE
            it.updateLayoutParams<LayoutParams> {
                width = px
                leftToRight = unset
                rightToLeft = unset
            }
        }
        board.updateLayoutParams<LayoutParams> {
            leftToRight = unset
            rightToLeft = unset
            rightToRight = unset
            leftToLeft = LayoutParams.PARENT_ID
            leftMargin = parent.dp(wide.boardXDp) + edgeLeft
        }
    }

    private fun show(area: SplitKeyboard.Area?, edgeLeft: Int, boardHeight: Int, theme: Theme) {
        if (area == null) {
            side?.visibility = View.GONE
            return
        }
        val layout = if (area.kind == SplitKeyboard.AreaKind.PAD) WideSideKeyboard.PAD else WideSideKeyboard.COLUMNS
        val shown = side?.takeIf { it.layout == layout } ?: WideSideKeyboard(parent.context, theme, layout).also { made ->
            side?.let { parent.removeView(it) }
            keyboards.attachSide(made)
            // under the board (columns' middle is the board's, which takes the touches there), over the backgrounds
            parent.addView(made, parent.indexOfChild(board), LayoutParams(0, 0).apply { topToBottom = bar.id })
            side = made
        }
        shown.visibility = View.VISIBLE
        shown.updateLayoutParams<LayoutParams> {
            width = parent.dp(area.widthDp)
            height = boardHeight
            leftToLeft = LayoutParams.PARENT_ID
            leftMargin = parent.dp(area.xDp) + edgeLeft
        }
    }
}
