/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar.ui.idle

import android.content.Context
import android.graphics.drawable.Drawable
import android.text.TextUtils
import androidx.annotation.VisibleForTesting
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.input.bar.BarIconDrawables
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.keyboard.CustomGestureView
import org.fcitx.fcitx5.android.input.keyboard.canvas.PackIcons
import org.fcitx.fcitx5.android.utils.rippleDrawable
import splitties.dimensions.dp
import splitties.views.dsl.constraintlayout.after
import splitties.views.dsl.constraintlayout.before
import splitties.views.dsl.constraintlayout.centerInParent
import splitties.views.dsl.constraintlayout.centerVertically
import splitties.views.dsl.constraintlayout.constraintLayout
import splitties.views.dsl.constraintlayout.endOfParent
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.matchConstraints
import splitties.views.dsl.constraintlayout.startOfParent
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.imageView
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.verticalMargin
import splitties.views.dsl.core.wrapContent
import splitties.views.imageDrawable

class ClipboardSuggestionUi(override val ctx: Context, private val theme: Theme) : Ui {

    private val icon = imageView()

    // the bar's others' size, in the same row
    private val iconPx = ctx.dp(KawaiiBarComponent.heightDp(ctx)).let { row ->
        val percent = SceneBar.iconPercent(SceneBar.of(ctx, theme).toolbar.sizes, BarIcons.CLIPBOARD.name)
        RustBar.iconSide(KawaiiBarComponent.ICON_DP, percent, row, row, ctx.resources.displayMetrics.density)
    }

    private fun drawIcon() {
        icon.imageDrawable = BarIconDrawables.of(ctx, PackIcons.of(theme), BarIcons.CLIPBOARD, theme.altKeyTextColor, iconPx) { drawIcon() }
    }

    init {
        drawIcon()
    }

    @get:VisibleForTesting
    internal val iconDrawable: Drawable? get() = icon.drawable

    val text = textView {
        isSingleLine = true
        maxWidth = dp(120)
        ellipsize = TextUtils.TruncateAt.END
        setTextColor(theme.altKeyTextColor)
    }

    private val layout = constraintLayout {
        val spacing = dp(4)
        add(icon, lParams(iconPx, iconPx) {
            startOfParent(spacing)
            before(text)
            centerVertically()
        })
        add(text, lParams(wrapContent, wrapContent) {
            constrainedWidth = true
            after(icon, spacing)
            endOfParent(spacing)
            centerVertically()
        })
    }

    val suggestionView = CustomGestureView(ctx).apply {
        add(layout, lParams(wrapContent, matchParent))
        background = rippleDrawable(theme.keyPressHighlightColor)
    }

    /** A long press opens 切词, said as such by a screen reader; off, it is not offered at all. */
    fun offerSplit(on: Boolean) {
        suggestionView.longPressEnabled = on
        suggestionView.isLongClickable = on
        val label = if (on) ctx.getString(R.string.clipboard_split) else null
        ViewCompat.replaceAccessibilityAction(suggestionView, AccessibilityActionCompat.ACTION_LONG_CLICK, label, null)
    }

    override val root = constraintLayout {
        // no wider than the room between the menu key and the right's (the narrowest floating bar's ~74 dp), shortened
        add(suggestionView, lParams(wrapContent, matchConstraints) {
            constrainedWidth = true
            centerInParent()
            verticalMargin = dp(4)
        })
    }
}
