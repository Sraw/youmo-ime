/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.preedit

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustCodeRow
import splitties.dimensions.dp

/**
 * The code around the cursor, large, while a finger held on the code row moves it: the finger hides the row itself.
 * In the theme's popup colours, as a key's preview; nothing touches it.
 */
@SuppressLint("ViewConstructor", "AppCompatCustomView")
class CodeMagnifier(ctx: Context, private val theme: Theme) : TextView(ctx) {

    init {
        setTextSize(TypedValue.COMPLEX_UNIT_DIP, TEXT_DP)
        setTextColor(theme.popupTextColor)
        gravity = Gravity.CENTER
        isSingleLine = true
        includeFontPadding = false
        val padding = dp(PADDING_DP)
        setPadding(padding, padding / 2, padding, padding / 2)
        background = GradientDrawable().apply {
            cornerRadius = dp(CORNER_DP).toFloat()
            setColor(theme.popupBackgroundColor)
        }
        elevation = dp(ELEVATION_DP).toFloat()
        visibility = View.GONE
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    // a new text lays the whole input view out: not at every move of the finger
    private var around: Pair<String, String>? = null

    /** Shown with the finger at [x] (window pixels) over [row], in its parent no higher than [roomTop] (window pixels). */
    fun show(row: View, x: Int, before: String, after: String, roomTop: Int) {
        val parent = parent as View
        val at = IntArray(2).also(row::getLocationInWindow)
        val own = IntArray(2).also(parent::getLocationInWindow)
        val rowTop = at[1] - own[1]
        if (around != before to after) {
            around = before to after
            text = SpannableStringBuilder(before).apply {
                append(CURSOR)
                setSpan(ForegroundColorSpan(theme.accentKeyBackgroundColor), length - 1, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                append(after)
            }
            measure(MeasureSpec.UNSPECIFIED, MeasureSpec.UNSPECIFIED)
        }
        visibility = View.VISIBLE
        translationX = RustCodeRow.magnifierLeft(x - own[0], measuredWidth, parent.width).toFloat()
        translationY = RustCodeRow.magnifierTop(rowTop, rowTop + row.height, measuredHeight, dp(GAP_DP), roomTop - own[1]).toFloat()
    }

    /** Over [ui]'s row while a finger holds it, under [roomTop] (window pixels); [resized] as the row grows for editing or is back. */
    fun follow(ui: CodeRowUi, roomTop: () -> Int, resized: () -> Unit) {
        ui.onEnlarged = { resized() }
        ui.onMagnify = { x, before, after -> show(ui.root, x, before, after, roomTop()) }
        ui.onMagnified = ::hide
    }

    fun hide() {
        visibility = View.GONE
    }

    companion object {
        private const val TEXT_DP = 26f
        private const val PADDING_DP = 12
        private const val CORNER_DP = 12
        private const val ELEVATION_DP = 6
        private const val GAP_DP = 8
        private const val CURSOR = "|"
    }
}
