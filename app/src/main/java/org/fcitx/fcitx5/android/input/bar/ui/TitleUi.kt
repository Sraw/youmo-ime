/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar.ui

import android.content.Context
import android.graphics.Typeface
import android.text.TextUtils
import android.view.View
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import splitties.dimensions.dp
import splitties.views.dsl.constraintlayout.after
import splitties.views.dsl.constraintlayout.bottomOfParent
import splitties.views.dsl.constraintlayout.centerHorizontally
import splitties.views.dsl.constraintlayout.centerVertically
import splitties.views.dsl.constraintlayout.constraintLayout
import splitties.views.dsl.constraintlayout.endOfParent
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.matchConstraints
import splitties.views.dsl.constraintlayout.startOfParent
import splitties.views.dsl.constraintlayout.topOfParent
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.wrapContent
import splitties.views.gravityVerticalCenter

class TitleUi(override val ctx: Context, theme: Theme) : Ui {

    private val backButton = ToolButton(ctx, R.drawable.ic_baseline_arrow_back_24, theme).apply {
        contentDescription = ctx.getString(R.string.back_to_keyboard)
        fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
    }

    private val titleText = textView {
        typeface = Typeface.defaultFromStyle(Typeface.BOLD)
        setTextColor(theme.altKeyTextColor)
        gravity = gravityVerticalCenter
        textSize = 16f
        setSingleLine()
        ellipsize = TextUtils.TruncateAt.END
    }

    private var extension: View? = null

    // as tall as the bar, so nothing is cut at a small size; the button never narrower than a 40 dp touch target
    private val barHeight = ctx.dp(KawaiiBarComponent.heightDp(ctx))
    private val buttonWidth = ctx.dp(KawaiiBarComponent.buttonWidthDp(ctx))

    override val root = constraintLayout {
        add(backButton, lParams(buttonWidth, barHeight) {
            topOfParent()
            startOfParent()
            bottomOfParent()
        })
        add(titleText, lParams(wrapContent, barHeight) {
            topOfParent()
            after(backButton, dp(8))
            bottomOfParent()
        })
    }

    fun setReturnButtonDescription(description: String) {
        backButton.contentDescription = description
    }

    fun setReturnButtonOnClickListener(block: () -> Unit) {
        backButton.setOnClickListener {
            block()
        }
    }

    fun setTitle(title: String) {
        titleText.text = title
        // a window before may have hidden them with an extension of its own
        backButton.isVisible = true
        titleText.isVisible = true
    }

    /** [inTitle]: from the back button to the end, in the title's place (the clipboard's page tabs). */
    fun addExtension(view: View, showTitle: Boolean, inTitle: Boolean = false) {
        if (extension != null) {
            throw IllegalStateException("TitleBar extension is already present")
        }
        backButton.isVisible = showTitle || inTitle
        titleText.isVisible = showTitle && !inTitle
        extension = view
        root.run {
            add(view, lParams(matchConstraints, barHeight) {
                centerVertically()
                when {
                    inTitle -> {
                        after(backButton)
                        endOfParent(dp(5))
                    }
                    showTitle -> endOfParent(dp(5))
                    else -> centerHorizontally()
                }
            })
        }
        // what the extension leaves is the title's: large text cuts it, not runs it under the buttons
        if (view.id == View.NO_ID) view.id = View.generateViewId()
        if (showTitle && !inTitle) titleText.updateLayoutParams<ConstraintLayout.LayoutParams> {
            width = 0
            endToStart = view.id
        }
    }

    fun removeExtension() {
        extension?.let {
            root.removeView(it)
            extension = null
            titleText.updateLayoutParams<ConstraintLayout.LayoutParams> {
                width = ConstraintLayout.LayoutParams.WRAP_CONTENT
                endToStart = ConstraintLayout.LayoutParams.UNSET
            }
        }
    }
}
