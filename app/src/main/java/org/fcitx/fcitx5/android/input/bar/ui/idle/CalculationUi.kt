/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar.ui.idle

import android.content.Context
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.input.bar.Calculation
import org.fcitx.fcitx5.android.input.keyboard.CustomGestureView
import org.fcitx.fcitx5.android.utils.rippleDrawable
import splitties.dimensions.dp
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.frameLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.wrapContent
import splitties.views.horizontalPadding

/** A sum's two results side by side: 「6」 in the sum's place, 「3+3=6」 after it. */
class CalculationUi(override val ctx: Context, private val theme: Theme) : Ui {

    private fun label() = textView {
        isSingleLine = true
        ellipsize = TextUtils.TruncateAt.MIDDLE
        textSize = 18f
        gravity = Gravity.CENTER
        setTextColor(theme.keyTextColor)
        horizontalPadding = dp(12)
        minWidth = dp(48)
    }

    private val resultText = label()
    private val writtenText = label()

    private fun item(text: View) = CustomGestureView(ctx).apply {
        add(text, lParams(wrapContent, matchParent))
        background = rippleDrawable(theme.keyPressHighlightColor)
    }

    val resultView = item(resultText)
    val writtenView = item(writtenText)

    private val divider = View(ctx).apply { setBackgroundColor(theme.dividerColor) }

    private val pair = SideBySide(ctx, resultView, divider, writtenView)

    fun show(worked: Calculation.Worked) {
        resultText.text = worked.result
        writtenText.text = worked.written
        resultView.contentDescription = ctx.getString(R.string.calculation_replaces, worked.result)
        writtenView.contentDescription = ctx.getString(R.string.calculation_appends, worked.written)
    }

    override val root = frameLayout {
        add(pair, lParams(wrapContent, matchParent, Gravity.CENTER))
    }

    /**
     * The result first, the sum after it shortened where both do not fit, down to [least]; the result only where it alone
     * has no room (as on iOS and HarmonyOS): the bar's middle may be two cells.
     */
    private class SideBySide(ctx: Context, private val result: View, private val divider: View, private val written: View) : ViewGroup(ctx) {
        private val gap = ctx.dp(4)
        private val line = ctx.dp(20)
        private val least = ctx.dp(48)

        init {
            addView(result)
            addView(divider)
            addView(written)
        }

        override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
            val room = if (MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED) Int.MAX_VALUE / 2 else MeasureSpec.getSize(widthMeasureSpec)
            val height = MeasureSpec.getSize(heightMeasureSpec)
            val tall = MeasureSpec.makeMeasureSpec(maxOf(0, height - 2 * gap), MeasureSpec.EXACTLY)
            divider.measure(MeasureSpec.makeMeasureSpec(1, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(minOf(line, height), MeasureSpec.EXACTLY))
            written.measure(MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED), tall)
            // what is shown of the result is what a tap types: shortened only where nothing else would fit
            val kept = minOf(written.measuredWidth, least)
            result.measure(MeasureSpec.makeMeasureSpec(maxOf(0, room - divider.measuredWidth - kept), MeasureSpec.AT_MOST), tall)
            val left = maxOf(0, room - result.measuredWidth - divider.measuredWidth)
            written.measure(MeasureSpec.makeMeasureSpec(left, MeasureSpec.AT_MOST), tall)
            setMeasuredDimension(resolveSize(result.measuredWidth + divider.measuredWidth + written.measuredWidth, widthMeasureSpec), height)
        }

        override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
            var x = 0
            for (v in listOf(result, divider, written)) {
                val y = (b - t - v.measuredHeight) / 2
                v.layout(x, y, x + v.measuredWidth, y + v.measuredHeight)
                x += v.measuredWidth
            }
        }
    }
}
