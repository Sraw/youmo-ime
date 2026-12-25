/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.status

import android.content.Context
import android.graphics.Typeface
import android.graphics.drawable.ShapeDrawable
import android.graphics.drawable.shapes.OvalShape
import android.icu.text.BreakIterator
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.ImageView
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.input.AutoScaleTextView
import org.fcitx.fcitx5.android.input.bar.BarIconDrawables
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.keyboard.CustomGestureView
import org.fcitx.fcitx5.android.input.keyboard.canvas.PackIcons
import splitties.dimensions.dp
import splitties.resources.drawable
import splitties.views.dsl.constraintlayout.above
import splitties.views.dsl.constraintlayout.below
import splitties.views.dsl.constraintlayout.centerHorizontally
import splitties.views.dsl.constraintlayout.centerOn
import splitties.views.dsl.constraintlayout.constraintLayout
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.topOfParent
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.frameLayout
import splitties.views.dsl.core.imageView
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.view
import splitties.views.dsl.core.wrapContent
import splitties.views.imageDrawable
import kotlin.math.ceil

class StatusAreaEntryUi(override val ctx: Context, private val theme: Theme) : Ui {

    private val bkgDrawable = ShapeDrawable(OvalShape())

    val bkg = frameLayout {
        background = bkgDrawable
    }

    val icon = imageView {
        scaleType = ImageView.ScaleType.CENTER_INSIDE
    }

    val textIcon = view(::AutoScaleTextView) {
        setTextSize(TypedValue.COMPLEX_UNIT_DIP, 20f)
        // keep original typeface, apply textStyle only
        // 600 = Semi Bold, 700 = Bold which is too heavy
        typeface = Typeface.create(typeface, 600, false)
    }

    // one line, a long name smaller: the second line of one was cut by the next row
    val label = view(::AutoScaleTextView) {
        scaleMode = AutoScaleTextView.Mode.Proportional
        textSize = LABEL_SP
        setTextColor(theme.keyTextColor)
    }

    private var checked: Boolean? = null

    override val root = object : CustomGestureView(ctx) {
        // as the bar's buttons are said (ToolButton)
        override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(info)
            checked?.let {
                info.isCheckable = true
                info.isChecked = it
            }
        }

        // a row made lower to fit (StatusAreaGrid): a smaller circle, nearer its name
        override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
            val low = MeasureSpec.getSize(heightMeasureSpec) < roomy(ctx)
            val side = dp(if (low) LOW_CIRCLE_DP else CIRCLE_DP)
            if (bkg.layoutParams.height != side) {
                bkg.updateLayoutParams<ConstraintLayout.LayoutParams> {
                    width = side
                    height = side
                    topMargin = dp(if (low) LOW_GAP_DP else TOP_DP)
                }
                label.updateLayoutParams<ConstraintLayout.LayoutParams> { topMargin = dp(if (low) LOW_GAP_DP else GAP_DP) }
            }
            super.onMeasure(widthMeasureSpec, heightMeasureSpec)
        }

        val content = constraintLayout {
            add(bkg, lParams(dp(CIRCLE_DP), dp(CIRCLE_DP)) {
                topOfParent(dp(TOP_DP))
                centerHorizontally()
                above(label)
            })
            add(icon, lParams {
                centerOn(bkg)
            })
            add(textIcon, lParams(wrapContent, wrapContent) {
                centerOn(bkg)
            })
            add(label, lParams(wrapContent, wrapContent) {
                below(bkg, dp(GAP_DP))
                centerHorizontally(dp(LABEL_SIDE_DP))
                constrainedWidth = true
            })
        }

        init {
            add(content, lParams(matchParent, matchParent))
            layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, height(ctx))
        }
    }

    private val icons = PackIcons.of(theme)

    // a theme's icon read after it was bound again draws nothing of it
    private var shown: StatusAreaEntry? = null

    fun setEntry(entry: StatusAreaEntry) {
        val contentColor =
            if (entry.active) theme.genericActiveForegroundColor else theme.keyTextColor
        shown = entry
        val named = entry.named
        if (named != null) {
            icon.visibility = View.VISIBLE
            textIcon.visibility = View.GONE
            icon.imageDrawable = BarIconDrawables.of(ctx, icons, named, contentColor, ctx.dp(ICON_DP)) { if (shown === entry) setEntry(entry) }
        } else if (entry.icon != 0) {
            icon.visibility = View.VISIBLE
            textIcon.visibility = View.GONE
            icon.imageDrawable = ctx.drawable(entry.icon)!!.apply {
                setTint(contentColor)
            }
        } else {
            icon.visibility = View.GONE
            textIcon.visibility = View.VISIBLE
            textIcon.text = getFirstCharacter(entry.label)
            textIcon.setTextColor(contentColor)
        }
        bkgDrawable.paint.color =
            if (entry.active) theme.genericActiveBackgroundColor else theme.keyBackgroundColor
        label.text = entry.label
        root.contentDescription = entry.said?.let(ctx::getString)
        checked = entry.checked
        root.alpha = if (entry.available) 1f else ToolButton.UNAVAILABLE_ALPHA
    }

    private fun getFirstCharacter(s: String): String {
        if (s.isEmpty()) return ""
        val iterator = BreakIterator.getCharacterInstance()
        iterator.setText(s)
        return s.substring(iterator.first(), iterator.next())
    }

    companion object {
        private const val ICON_DP = 24
        private const val CIRCLE_DP = 48
        private const val TOP_DP = 4
        private const val GAP_DP = 6
        private const val LOW_CIRCLE_DP = 40
        private const val LOW_GAP_DP = 2
        private const val LABEL_SP = 12f
        private const val LABEL_SIDE_DP = 2

        fun height(ctx: Context) = ctx.dp(96)

        private fun line(ctx: Context) =
            ceil(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, LABEL_SP * 1.4f, ctx.resources.displayMetrics)).toInt()

        /** One line of its name under the smaller circle, clear of the next row. */
        fun minHeight(ctx: Context) = ctx.dp(LOW_CIRCLE_DP + 3 * LOW_GAP_DP) + line(ctx)

        private fun roomy(ctx: Context) = ctx.dp(CIRCLE_DP + 2 * TOP_DP + GAP_DP) + line(ctx)
    }
}
