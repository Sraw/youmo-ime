/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.InsetDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustClipboardPages
import org.fcitx.fcitx5.android.scene.engine.PanelLooks
import splitties.dimensions.dp
import kotlin.math.max

/** 「全部 号码 链接 地址」 over the cards; a finger a little below it means it still. */
@SuppressLint("ViewConstructor")
class ClipboardFilterUi(
    context: Context,
    private val theme: Theme,
    private val look: PanelLooks.Clipboard,
    private val onChoose: (Int) -> Unit,
) : HorizontalScrollView(context) {

    private val sizes = RustClipboardPages.filterRow(0f)

    /** What the cards leave for it; more than its usual height where the font is large. */
    val rowHeight: Int

    private val chips: Map<Int, TextView>

    init {
        isHorizontalScrollBarEnabled = false
        isVisible = false
        val row = LinearLayout(context)
        chips = (mapOf(0 to R.string.clipboard_kind_all) + LABELS.mapKeys { it.key.bit }).mapValues { (bit, label) -> chip(bit, label) }
        val font = chips.getValue(0).paint.fontMetricsInt
        rowHeight = max(context.dp(sizes.height).toInt(), font.bottom - font.top + context.dp(2 * (INSET_DP + 2)))
        val height = rowHeight + context.dp(sizes.reach).toInt()
        row.setPadding(context.dp(SIDE_DP), 0, context.dp(SIDE_DP), 0)
        chips.values.forEach { row.addView(it, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, height)) }
        addView(row, ViewGroup.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, height))
    }

    private fun chip(bit: Int, label: Int) = TextView(context).apply {
        setText(label)
        textSize = TEXT_SP
        maxLines = 1
        gravity = Gravity.CENTER
        minWidth = dp(LEAST_WIDTH_DP)
        contentDescription = context.getString(R.string.clipboard_kind_description, context.getString(label))
        ViewCompat.setAccessibilityDelegate(this, object : AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = Button::class.java.name
            }
        })
        setOnClickListener { onChoose(bit) }
    }

    /** [offered]: the kinds there are, each a [ClipboardKind.bit]; with none there is no row. */
    fun show(offered: Int, chosen: Int) {
        isVisible = offered != 0
        for ((bit, chip) in chips) {
            chip.isVisible = bit == 0 || offered and bit != 0
            chip.isSelected = bit == chosen
            chip.setTextColor(if (bit == chosen) theme.genericActiveForegroundColor else look.color.value)
            val fill = GradientDrawable().apply {
                setColor(if (bit == chosen) theme.genericActiveBackgroundColor else look.fill.value)
                cornerRadius = rowHeight / 2f
            }
            val inset = dp(INSET_DP)
            chip.background = InsetDrawable(fill, inset, inset, inset, inset + dp(sizes.reach).toInt())
            // the background's insets are its padding too: the word stays amid what is drawn
            chip.setPadding(dp(TEXT_SIDE_DP), 0, dp(TEXT_SIDE_DP), dp(sizes.reach).toInt())
        }
    }

    companion object {
        private val LABELS = mapOf(
            ClipboardKind.Number to R.string.clipboard_kind_number,
            ClipboardKind.Link to R.string.clipboard_kind_link,
            ClipboardKind.Address to R.string.clipboard_kind_address,
        )
        private const val TEXT_SP = 14f
        private const val LEAST_WIDTH_DP = 52
        private const val TEXT_SIDE_DP = 16
        private const val SIDE_DP = 2
        private const val INSET_DP = 4
    }
}
