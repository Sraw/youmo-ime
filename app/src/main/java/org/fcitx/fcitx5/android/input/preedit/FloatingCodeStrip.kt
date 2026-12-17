/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.preedit

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.view.View
import android.widget.FrameLayout
import androidx.core.graphics.ColorUtils
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustNoticePlace
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.look.BoardBase
import splitties.dimensions.dp

/** Outside the keyboard's view, which floating clips to its outline (FloatingCorners). */
@SuppressLint("ViewConstructor")
class FloatingCodeStrip(ctx: Context, theme: Theme, content: View) : FrameLayout(ctx) {

    /** 0 for no cap. */
    private var maxWidth = 0
        set(value) {
            if (field == value) return
            field = value
            requestLayout()
        }

    private var below = false
        set(value) {
            if (field == value) return
            field = value
            round()
        }

    // away from the board, past a notice: round all over
    private var apart = false
        set(value) {
            if (field == value) return
            field = value
            round()
        }

    private val radius = dp(CORNER_DP).toFloat()
    private val at = IntArray(2)

    /** Outside the [board], in window pixels; past the [notice] it makes way for, if any, or hidden with no room there. */
    fun place(board: Box, room: Box, notice: Box?, gap: Int) {
        maxWidth = board.width
        val usual = RustNoticePlace.strip(board, room, width, height)
        val top = if (notice == null) usual.y else RustNoticePlace.labelTop(usual, width, height, notice, gap, room)
        visibility = if (top == null) INVISIBLE else VISIBLE
        if (top == null) return
        below = usual.below
        apart = top != usual.y
        (parent as View).getLocationInWindow(at)
        val x = (usual.x - at[0]).toFloat()
        val y = (top - at[1]).toFloat()
        if (translationX == x && translationY == y) return
        translationX = x
        translationY = y
        // the touchable region is worked out again on the next traversal (onComputeInsets)
        requestLayout()
    }

    /** Where it is in the window, if shown and laid out. */
    fun regionInWindow(out: Rect): Boolean {
        if (visibility != VISIBLE || !isLaidOut) return false
        getLocationInWindow(at)
        out.set(at[0], at[1], at[0] + width, at[1] + height)
        return true
    }

    // a theme's picture is not carried out to the strip. A see-through bar is the keyboard's colour seen through it:
    // made 90% opaque as it is, black text sat on black
    private val shape = GradientDrawable().apply {
        val look = ThemeManager.shownLook(theme)
        val picture = look.picture != null && look.base == BoardBase.Picture
        val bar = (SceneBar.of(ctx, theme).base as? BarLook.Base.Solid)?.color?.value
        val looks = if (bar == null || picture) theme.backgroundColor else ColorUtils.compositeColors(bar, theme.backgroundColor)
        setColor(ColorUtils.setAlphaComponent(looks, ALPHA))
    }

    init {
        background = shape
        round()
        addView(content, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.MATCH_PARENT))
        visibility = GONE
    }

    private fun round() {
        val r = radius
        val top = if (below && !apart) 0f else r
        val bottom = if (below || apart) r else 0f
        shape.cornerRadii = floatArrayOf(top, top, top, top, bottom, bottom, bottom, bottom)
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val size = MeasureSpec.getSize(widthMeasureSpec)
        val cap = if (maxWidth > 0 && (size == 0 || maxWidth < size)) maxWidth else size
        super.onMeasure(MeasureSpec.makeMeasureSpec(cap, MeasureSpec.AT_MOST), heightMeasureSpec)
    }

    companion object {
        const val CORNER_DP = 8

        const val ALPHA = 230
    }
}
