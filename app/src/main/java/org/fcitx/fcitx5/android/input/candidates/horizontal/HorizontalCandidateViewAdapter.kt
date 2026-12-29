/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2024 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.candidates.horizontal

import android.annotation.SuppressLint
import android.view.View
import android.view.ViewGroup
import androidx.annotation.CallSuper
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.input.bar.CandidateSpacing
import org.fcitx.fcitx5.android.input.candidates.CandidateItemUi
import org.fcitx.fcitx5.android.input.candidates.CandidateViewHolder
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.scene.engine.BarLook
import splitties.dimensions.dp
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.wrapContent

open class HorizontalCandidateViewAdapter(val theme: Theme, val bar: BarLook) :
    RecyclerView.Adapter<CandidateViewHolder>() {

    init {
        setHasStableIds(true)
    }

    var candidates: List<CandidateWord> = emptyList()
        private set

    var total = -1
        private set

    // drawn as the first: what space commits, -1 none
    var lead = 0
        private set

    @SuppressLint("NotifyDataSetChanged")
    fun updateCandidates(data: List<CandidateWord>, total: Int, lead: Int = 0) {
        this.candidates = data
        this.total = total
        this.lead = lead
        notifyDataSetChanged()
    }

    // told later (空格上屏联想词's first 0.3 s): only the two items drawn anew
    fun lead(lead: Int) {
        val was = this.lead
        this.lead = lead
        if (was in candidates.indices) notifyItemChanged(was)
        if (lead in candidates.indices) notifyItemChanged(lead)
    }

    override fun getItemCount() = candidates.size

    override fun getItemId(position: Int) = candidates.getOrNull(position).hashCode().toLong()

    // one-handed or floating, the bar narrower or wider: the long ones cut anew without waiting for a key
    private val resized = View.OnLayoutChangeListener { v, left, _, right, _, oldLeft, _, oldRight, _ ->
        if (right - left != oldRight - oldLeft) v.post { notifyItemRangeChanged(0, itemCount) }
    }

    override fun onAttachedToRecyclerView(recyclerView: RecyclerView) {
        super.onAttachedToRecyclerView(recyclerView)
        recyclerView.addOnLayoutChangeListener(resized)
        recyclerView.recycledViewPool.setMaxRecycledViews(0, CandidateViewHolder.SPARE)
    }

    override fun onDetachedFromRecyclerView(recyclerView: RecyclerView) {
        recyclerView.removeOnLayoutChangeListener(resized)
        super.onDetachedFromRecyclerView(recyclerView)
    }

    @CallSuper
    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): CandidateViewHolder {
        val ui = CandidateItemUi(parent.context, theme, bar)
        ui.barWidth = { parent.width.takeIf { it > 0 } ?: parent.resources.displayMetrics.widthPixels }
        ui.root.apply {
            minimumWidth = dp(CandidateSpacing.TOUCH_FLOOR_DP)
            SceneBar.padding(context, ui.bar).let { (left, right) -> setPadding(left, 0, right, 0) }
            layoutParams = RecyclerView.LayoutParams(wrapContent, matchParent)
        }
        return CandidateViewHolder(ui)
    }

    @CallSuper
    override fun onBindViewHolder(holder: CandidateViewHolder, position: Int) {
        holder.update(position, candidates[position], lit = position == lead)
    }

    @CallSuper
    override fun onViewRecycled(holder: CandidateViewHolder) {
        holder.clear()
    }

}
