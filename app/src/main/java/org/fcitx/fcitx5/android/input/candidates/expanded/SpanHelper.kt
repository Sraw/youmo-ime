/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.candidates.expanded

import androidx.recyclerview.widget.GridLayoutManager
import kotlin.math.min
import org.fcitx.fcitx5.android.engine.rs.RustBar

class SpanHelper(
    private val adapter: GridPagingCandidateViewAdapter,
    private val manager: GridLayoutManager
) : GridLayoutManager.SpanSizeLookup() {

    data class ItemLayout(val spanIndex: Int, val spanSize: Int, val groupIndex: Int)

    private val layout = ArrayList<ItemLayout>()

    private var ems = FloatArray(0)
    private var spans = IntArray(0)

    private fun invalidate() {
        layout.clear()
    }

    override fun invalidateSpanIndexCache() {
        invalidate()
        super.invalidateSpanIndexCache()
    }

    private fun layoutItem(position: Int): ItemLayout {
        if (layout.size > position) return layout[position]
        val spanCount = manager.spanCount
        var span = 0
        var group = 0
        layout.lastOrNull()?.also { last ->
            val lastSpan = last.spanIndex + last.spanSize
            if (lastSpan == spanCount) {
                // the last known item is at the end of its group
                group = last.groupIndex + 1
            } else {
                span = lastSpan
                group = last.groupIndex
            }
        }
        val itemCount = adapter.itemCount
        // layout a row of items each time
        val batchEnd = min(spanCount * (position / spanCount + 1), itemCount)
        val from = layout.size
        // the next is measured too: an item it does not fit beside is stretched to the line's end
        val end = min(batchEnd + 1, itemCount)
        if (ems.size < end - from) {
            ems = FloatArray(end - from)
            spans = IntArray(end - from)
        }
        for (i in from until end) ems[i - from] = adapter.measureWidth(i)
        RustBar.cells(spanCount, span, ems, end - from, ends = batchEnd == itemCount, spans)
        for (i in from until batchEnd) {
            val size = spans[i - from]
            layout.add(ItemLayout(span, size, group))
            span += size
            if (span == spanCount) {
                span = 0
                group++
            }
        }
        return layout[position]
    }

    override fun getSpanIndex(position: Int, spanCount: Int): Int {
        return layoutItem(position).spanIndex
    }

    override fun getSpanGroupIndex(adapterPosition: Int, spanCount: Int): Int {
        return layoutItem(adapterPosition).groupIndex
    }

    override fun getSpanSize(position: Int): Int {
        return layoutItem(position).spanSize
    }
}