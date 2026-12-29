/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

import android.content.Context
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.BaseAdapter
import android.widget.CheckBox
import android.widget.Checkable
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import androidx.core.view.updatePaddingRelative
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

/** A dialog's view of [items] to tick any of, [checked] kept as they are. */
fun tickedItems(context: Context, items: List<TwoLineItem>, checked: BooleanArray) = ListView(context).apply {
    choiceMode = ListView.CHOICE_MODE_MULTIPLE
    divider = null
    isScrollbarFadingEnabled = false
    clipToPadding = false
    updatePadding(top = context.dp(LIST_END), bottom = context.dp(LIST_END))
    adapter = TwoLineItemAdapter(context, items, ticked = true)
    checked.forEachIndexed { i, on -> setItemChecked(i, on) }
    setOnItemClickListener { _, _, position, _ -> checked[position] = isItemChecked(position) }
}

private class TwoLineItemAdapter(private val ctx: Context, private val items: List<TwoLineItem>, private val ticked: Boolean = false) : BaseAdapter() {

    /** A [Row] with a box at its end; the row is what is ticked and read, the box only drawn. */
    private class TickedRow(ctx: Context) : LinearLayout(ctx), Checkable {
        val row = Row(ctx)
        private val box = CheckBox(ctx).apply {
            isClickable = false
            isFocusable = false
            background = null
            importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        }

        init {
            gravity = Gravity.CENTER_VERTICAL
            row.updatePaddingRelative(end = dp(BESIDE_BOX))
            addView(row, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
            addView(box, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(BOX_SIDE) })
        }

        override fun isChecked() = box.isChecked

        override fun setChecked(checked: Boolean) {
            box.isChecked = checked
        }

        override fun toggle() = box.toggle()

        override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(info)
            info.className = CheckBox::class.java.name
            info.isCheckable = true
            info.isChecked = isChecked
        }
    }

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

    override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
        val item = items[position]
        val view = convertView ?: if (ticked) TickedRow(ctx) else Row(ctx)
        (if (view is TickedRow) view.row else view as Row).apply {
            name.text = item.name
            about.text = item.about
            about.isVisible = !item.about.isNullOrEmpty()
            // a list of bare names (模糊音's thirteen) keeps to a touch target's height
            minimumHeight = context.dp(if (ticked && !about.isVisible) BARE_HEIGHT else MIN_HEIGHT)
        }
        return view
    }
}

private const val NAME_SP = 16f
private const val ABOUT_SP = 14f
private const val MIN_HEIGHT = 64
private const val BARE_HEIGHT = 48
private const val ABOVE_BELOW = 12
private const val SIDE = 24
private const val BESIDE_BOX = 12
private const val BOX_SIDE = 16
private const val LIST_END = 12
