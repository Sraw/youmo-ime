/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Youmo contributors
 */
package org.fcitx.fcitx5.android.input

import android.content.Context
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.ArrayAdapter
import android.widget.FrameLayout
import android.widget.ListPopupWindow
import android.widget.TextView
import androidx.annotation.DrawableRes
import androidx.core.content.ContextCompat
import androidx.core.view.doOnPreDraw
import kotlin.math.max
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/**
 * A menu of icons and names over the keyboard. Not a PopupMenu: one takes the window focus from the editor, and some
 * then finish composing (an English word is composed in the field) or start their input again, which puts the panel
 * away. Not focusable, its back and outside touches come to the keyboard, whose [InputView] hands them to its owner.
 */
class IconMenu(private val anchor: View, private val rows: List<Row>, private val onPick: (Int) -> Unit) {

    class Row(val label: String, @field:DrawableRes val icon: Int, val enabled: Boolean = true)

    fun show(onDismiss: (ListPopupWindow) -> Unit): ListPopupWindow {
        val ctx = anchor.context
        val adapter = Adapter(ctx, rows)
        return ListPopupWindow(ctx, null, android.R.attr.popupMenuStyle).apply {
            isModal = false
            anchorView = anchor
            setAdapter(adapter)
            setContentWidth(max(adapter.widest(FrameLayout(ctx)), ctx.dp(MIN_WIDTH_DP)))
            setOnItemClickListener { _, _, position, _ ->
                dismiss()
                onPick(position)
            }
            setOnDismissListener { onDismiss(this) }
            show()
            // a window without the focus is not gone to by itself; nothing where no screen reader runs
            listView?.let { list ->
                list.doOnPreDraw { list.getChildAt(0)?.performAccessibilityAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null) }
            }
        }
    }

    private class Adapter(ctx: Context, private val rows: List<Row>) :
        ArrayAdapter<String>(ctx, android.R.layout.simple_list_item_1, rows.map { it.label }) {
        private val tint = ctx.styledColor(android.R.attr.colorControlNormal)

        override fun areAllItemsEnabled() = false
        override fun isEnabled(position: Int) = rows[position].enabled
        override fun getView(position: Int, convertView: View?, parent: ViewGroup): View =
            (super.getView(position, convertView, parent) as TextView).apply {
                val icon = ContextCompat.getDrawable(context, rows[position].icon)?.mutate()?.also { it.setTint(tint) }
                setCompoundDrawablesRelativeWithIntrinsicBounds(icon, null, null, null)
                compoundDrawablePadding = context.dp(ICON_GAP_DP)
                isEnabled = rows[position].enabled
            }

        fun widest(parent: ViewGroup): Int {
            val unspecified = View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED)
            return (0 until count).maxOf { i ->
                getView(i, null, parent).run {
                    // inherited, it is unknown outside a window, and the icon at the start then takes no width
                    layoutDirection = context.resources.configuration.layoutDirection
                    measure(unspecified, unspecified)
                    measuredWidth
                }
            }
        }
    }

    private companion object {
        const val MIN_WIDTH_DP = 196
        const val ICON_GAP_DP = 16
    }
}
