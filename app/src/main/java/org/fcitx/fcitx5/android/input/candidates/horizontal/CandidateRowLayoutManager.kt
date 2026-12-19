/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.candidates.horizontal

import android.graphics.Rect
import android.view.View
import android.view.View.MeasureSpec
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import kotlin.math.max
import kotlin.math.min
import org.fcitx.fcitx5.android.engine.rs.RustBar

/**
 * Placed as FlexboxLayoutManager's first line was (wrap, flex-start, stretch, every flexGrow 1): its sizes,
 * sharing, rounding and RTL, without its lines past the first or its caches.
 */
class CandidateRowLayoutManager : RecyclerView.LayoutManager() {

    /** English's words share the row in slots, each at least [minWidth]. */
    var english = false

    var minWidth = 0

    /** Of the list, with those behind ⌄; below 0 where not known. */
    var total = -1

    /** 候选栏最多显示几个词, 0 for as many as fit. */
    var most = 0

    var onLaidOut: (Int) -> Unit = {}

    private val decor = Rect()

    // kept between layouts: the bar is laid out at every key
    private var sizes = IntArray(0)

    override fun generateDefaultLayoutParams() =
        RecyclerView.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT)

    // as FlexboxLayoutManager: a bar not of an exact width is as wide as its row
    override fun isAutoMeasureEnabled() = true

    override fun onLayoutChildren(recycler: RecyclerView.Recycler, state: RecyclerView.State) {
        detachAndScrapAttachedViews(recycler)
        if (state.itemCount == 0) return
        val padH = paddingLeft + paddingRight
        // no width to fit (UNSPECIFIED): all in the row
        val room = if (widthMode == MeasureSpec.UNSPECIFIED) Int.MAX_VALUE else width - padH
        if (sizes.size < state.itemCount) sizes = IntArray(state.itemCount)
        var used = 0
        var trailing = 0
        var measured = 0
        var past: View? = null
        // no more words made than up to the first past the room
        while (measured < state.itemCount && used <= room) {
            val view = recycler.getViewForPosition(measured)
            val lp = view.layoutParams as RecyclerView.LayoutParams
            val margins = lp.leftMargin + lp.rightMargin
            view.measure(getChildMeasureSpec(width, widthMode, padH + margins, lp.width, false), heightSpec(lp))
            calculateItemDecorationsForChild(view, decor)
            trailing = margins + decor.left + decor.right
            sizes[measured] = view.measuredWidth
            used += max(view.measuredWidth, minWidth) + trailing
            if (measured++ > 0 && used > room) past = view else addView(view)
        }
        val fit = RustBar.row(sizes, measured, state.itemCount, total, room, trailing, minWidth, english, fills = widthMode == MeasureSpec.EXACTLY, most = most)
        past?.let(recycler::recycleView)
        val shown = min(fit, childCount)
        for (i in childCount - 1 downTo shown) removeAndRecycleViewAt(i, recycler)
        for (i in 0 until shown) {
            val view = getChildAt(i)!!
            if (view.measuredWidth != sizes[i]) view.measure(exactly(sizes[i]), heightSpec(view.layoutParams as RecyclerView.LayoutParams))
        }
        val rtl = layoutDirection == View.LAYOUT_DIRECTION_RTL
        var start = if (rtl) width - paddingRight else paddingLeft
        for (i in 0 until shown) {
            val view = getChildAt(i)!!
            val lp = view.layoutParams as RecyclerView.LayoutParams
            val top = paddingTop + getTopDecorationHeight(view) + lp.topMargin
            val w = view.measuredWidth
            if (rtl) {
                start -= lp.rightMargin + getRightDecorationWidth(view)
                view.layout(start - w, top, start, top + view.measuredHeight)
                start -= w + lp.leftMargin + getLeftDecorationWidth(view)
            } else {
                start += lp.leftMargin + getLeftDecorationWidth(view)
                view.layout(start, top, start + w, top + view.measuredHeight)
                start += w + lp.rightMargin + getRightDecorationWidth(view)
            }
        }
    }

    override fun onLayoutCompleted(state: RecyclerView.State?) {
        super.onLayoutCompleted(state)
        onLaidOut(childCount)
    }

    private fun heightSpec(lp: RecyclerView.LayoutParams) =
        getChildMeasureSpec(height, heightMode, paddingTop + paddingBottom + lp.topMargin + lp.bottomMargin, lp.height, false)

    private fun exactly(size: Int) = MeasureSpec.makeMeasureSpec(size, MeasureSpec.EXACTLY)
}
