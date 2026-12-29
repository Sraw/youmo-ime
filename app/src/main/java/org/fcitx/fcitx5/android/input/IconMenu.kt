/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Youmo contributors
 */
package org.fcitx.fcitx5.android.input

import android.content.Context
import android.os.Build
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.ArrayAdapter
import android.widget.CheckedTextView
import android.widget.FrameLayout
import android.widget.ListPopupWindow
import android.widget.TextView
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import androidx.annotation.DrawableRes
import androidx.core.content.ContextCompat
import androidx.core.view.doOnPreDraw
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/**
 * A menu of names, with icons or ticks, over the keyboard. Not a PopupMenu: one takes the window focus from the editor, and some
 * then finish composing (an English word is composed in the field) or start their input again, which puts the panel
 * away. Not focusable, its back and outside touches come to the keyboard, whose [InputView] hands them to its owner.
 */
class IconMenu(private val anchor: View, private val rows: List<Row>, private val onPick: (Int) -> Unit) {

    /** [checked]: whether it is the one in use; null for a line that is no choice. */
    class Row(val label: CharSequence, @field:DrawableRes val icon: Int? = null, val enabled: Boolean = true, val checked: Boolean? = null)

    fun show(onDismiss: (ListPopupWindow) -> Unit): ListPopupWindow {
        val ctx = anchor.context
        val adapter = Adapter(ctx, rows)
        val widest = adapter.widest(FrameLayout(ctx))
        val room = ctx.resources.displayMetrics.widthPixels - ctx.dp(EDGE_DP)
        adapter.wraps = widest > room
        return ListPopupWindow(ctx, null, android.R.attr.popupMenuStyle).apply {
            isModal = false
            anchorView = anchor
            setAdapter(adapter)
            setContentWidth(widest.coerceAtLeast(ctx.dp(MIN_WIDTH_DP)).coerceAtMost(room))
            setOnItemClickListener { _, _, position, _ ->
                dismiss()
                onPick(position)
            }
            var letBack = {}
            setOnDismissListener {
                letBack()
                onDismiss(this)
            }
            show()
            letBack = takeBack(anchor)
            // a window without the focus is not gone to by itself; nothing where no screen reader runs
            listView?.let { list ->
                list.doOnPreDraw { list.getChildAt(0)?.performAccessibilityAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null) }
            }
        }
    }

    private class Adapter(ctx: Context, private val rows: List<Row>) :
        ArrayAdapter<CharSequence>(
            ctx,
            if (rows.any { it.checked != null }) android.R.layout.simple_list_item_single_choice else android.R.layout.simple_list_item_1,
            rows.map { it.label },
        ) {
        private val tint = ctx.styledColor(android.R.attr.colorControlNormal)

        // the popup's list lets a row that is a TextView run on sideways, cut off, instead of wrapping: one in a frame wraps
        var wraps = false

        override fun areAllItemsEnabled() = false

        // a line without the mark is not used again as one with it
        override fun getViewTypeCount() = 2
        override fun getItemViewType(position: Int) = if (rows[position].checked == null) 0 else 1
        override fun isEnabled(position: Int) = rows[position].enabled
        override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
            if (!wraps) return row(position, convertView, parent)
            val frame = convertView as? FrameLayout ?: FrameLayout(context)
            val row = row(position, frame.getChildAt(0), frame)
            if (row.parent == null) frame.addView(row)
            return frame
        }

        private fun row(position: Int, convertView: View?, parent: ViewGroup): View =
            (super.getView(position, convertView, parent) as TextView).apply {
                val icon = rows[position].icon?.let { ContextCompat.getDrawable(context, it) }?.mutate()?.also { it.setTint(tint) }
                setCompoundDrawablesRelativeWithIntrinsicBounds(icon, null, null, null)
                (this as? CheckedTextView)?.run {
                    isChecked = rows[position].checked == true
                    if (rows[position].checked == null) checkMarkDrawable = null
                }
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
        const val EDGE_DP = 32
        const val ICON_GAP_DP = 16
    }
}

/**
 * Back closes the menu alone. From Android 16 the system puts the keyboard away itself, an app targeting 36, and the service
 * hears no KEYCODE_BACK, which closes it before. Call what it returns once the menu goes.
 */
internal fun ListPopupWindow.takeBack(anchor: View): () -> Unit {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.BAKLAVA) return {}
    val dispatcher = anchor.findOnBackInvokedDispatcher() ?: return {}
    val close = OnBackInvokedCallback { dismiss() }
    dispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, close)
    return { dispatcher.unregisterOnBackInvokedCallback(close) }
}

/** The [IconMenu] a place has up, one at a time. */
class OpenMenu {

    var shown: ListPopupWindow? = null
        private set
    private var closedAt = 0L

    fun show(menu: IconMenu) {
        close()
        shown = menu.show { if (it === shown) closed() }
    }

    /** True where one was up. */
    fun close(): Boolean {
        val open = shown ?: return false
        closed()
        open.dismiss()
        return true
    }

    private fun closed() {
        shown = null
        closedAt = SystemClock.uptimeMillis()
    }

    /** A touch gone down at [downTime] closes the menu, or closed it before it came here, and does nothing else. */
    fun takes(downTime: Long): Boolean = close() || downTime <= closedAt
}
