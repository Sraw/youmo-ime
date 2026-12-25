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
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.view
import splitties.views.dsl.core.wrapContent
import splitties.views.gravityCenter
import splitties.views.imageDrawable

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

    val label = textView {
        textSize = 12f
        gravity = gravityCenter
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

        val content = constraintLayout {
            add(bkg, lParams(dp(48), dp(48)) {
                topOfParent(dp(4))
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
                below(bkg, dp(6))
                centerHorizontally()
            })
        }

        init {
            add(content, lParams(matchParent, matchParent))
            layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(96))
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

    private companion object {
        const val ICON_DP = 24
    }
}
