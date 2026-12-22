/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

import android.content.Context
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/** A dialog's item: [name] and, under it, [about]: what it is. */
data class TwoLineItem(val name: CharSequence, val about: CharSequence? = null) {
    override fun toString() = if (about.isNullOrEmpty()) name.toString() else "$name\n$about"
}

/**
 * Shows the dialog with [items] to pick one of. A name and its description in one text of setItems ran into the
 * next item: nothing stood between the items.
 */
fun AlertDialog.Builder.showTwoLineItems(items: List<TwoLineItem>, pick: (Int) -> Unit): AlertDialog =
    setAdapter(TwoLineItemAdapter(context, items)) { _, which -> pick(which) }.show().apply {
        // a list cut off between two rows looks whole: the bar stays while there is more
        listView.isScrollbarFadingEnabled = false
        listView.clipToPadding = false
        listView.updatePadding(bottom = context.dp(LIST_END))
    }

private class TwoLineItemAdapter(private val ctx: Context, private val items: List<TwoLineItem>) : BaseAdapter() {

    /** One stop of a screen reader: nothing in it takes focus, so the list's row is read, name then description. */
    private class Row(ctx: Context) : LinearLayout(ctx) {
        val name = line(NAME_SP, android.R.attr.textColorPrimary)
        val about = line(ABOUT_SP, android.R.attr.textColorSecondary)

        init {
            orientation = VERTICAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(MIN_HEIGHT)
            setPaddingRelative(dp(SIDE), dp(ABOVE_BELOW), dp(SIDE), dp(ABOVE_BELOW))
        }

        private fun line(sp: Float, color: Int) = TextView(context).apply {
            textSize = sp
            setTextColor(context.styledColor(color))
        }.also { addView(it, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT)) }
    }

    override fun getCount() = items.size

    override fun getItem(position: Int) = items[position]

    override fun getItemId(position: Int) = position.toLong()

    override fun getView(position: Int, convertView: View?, parent: ViewGroup): View =
        (convertView as? Row ?: Row(ctx)).apply {
            val item = items[position]
            name.text = item.name
            about.text = item.about
            about.isVisible = !item.about.isNullOrEmpty()
        }
}

private const val NAME_SP = 16f
private const val ABOUT_SP = 14f
private const val MIN_HEIGHT = 64
private const val ABOVE_BELOW = 12
private const val SIDE = 24
private const val LIST_END = 12
