/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.status

import android.content.Context
import android.util.AttributeSet
import android.view.ViewGroup
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.RecyclerView

/**
 * ⋯'s panel, four across: the rows as high as they always were where all of them fit, lower down to
 * [StatusAreaEntryUi.minHeight] to fit, else as ever and scrolled.
 */
class StatusAreaGrid(private val context: Context) : GridLayoutManager(context, COLUMNS) {

    private fun cellHeight(): Int {
        val most = StatusAreaEntryUi.height(context)
        val rows = (itemCount + COLUMNS - 1) / COLUMNS
        val each = if (rows == 0) most else (height - paddingTop - paddingBottom) / rows
        return if (each in StatusAreaEntryUi.minHeight(context) until most) each else most
    }

    private fun cell() = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, cellHeight())

    override fun generateDefaultLayoutParams(): RecyclerView.LayoutParams = cell()

    override fun generateLayoutParams(c: Context?, attrs: AttributeSet?): RecyclerView.LayoutParams = cell()

    override fun generateLayoutParams(lp: ViewGroup.LayoutParams?): RecyclerView.LayoutParams = cell()

    override fun checkLayoutParams(lp: RecyclerView.LayoutParams?) = super.checkLayoutParams(lp) && lp?.height == cellHeight()

    private companion object {
        const val COLUMNS = 4
    }
}
