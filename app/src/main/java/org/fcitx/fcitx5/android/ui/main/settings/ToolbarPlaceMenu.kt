/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.app.Dialog
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.annotation.ColorInt
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.drawToBitmap
import com.google.android.material.R as MaterialR
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Place
import org.fcitx.fcitx5.android.input.bar.ToolbarPlaces
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/**
 * Where a tapped button goes, everything a drag does and the only way for a screen reader. [anchor] and [menu] are asked
 * again after a step, which leaves it open: the button moved.
 */
class ToolbarPlaceMenu(
    private val context: Context,
    private val button: ToolbarButton,
    private val anchor: () -> Pair<View, Int>?,
    private val menu: () -> ToolbarConfig.Menu?,
    private val onPlace: (Place) -> Unit,
    private val onStep: (right: Boolean) -> Unit,
) {
    private val dialog = Dialog(context, R.style.Theme_ToolbarPlaceMenu)

    private val lit = ImageView(context).apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }

    private val steps = listOf(false, true).map(::step)

    private val card = ScrollView(context).apply {
        background = GradientDrawable().apply {
            setColor(context.styledColor(MaterialR.attr.colorSurfaceBright))
            cornerRadius = dp(RADIUS_DP).toFloat()
        }
        clipToOutline = true
        elevation = dp(ELEVATION_DP).toFloat()
        isClickable = true
    }

    private val root = object : FrameLayout(context) {
        override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
            super.onLayout(changed, left, top, right, bottom)
            place()
        }
    }

    val isShowing get() = dialog.isShowing

    fun dismiss() = dialog.dismiss()

    fun show() {
        val now = menu() ?: return
        card.addView(content(now))
        ViewCompat.setAccessibilityPaneTitle(card, ToolbarPlaces.name(context, button))
        val font = context.resources.configuration.fontScale.coerceAtLeast(1f)
        val width = minOf(context.dp((WIDTH_DP * font).toInt()), context.resources.displayMetrics.widthPixels - 2 * context.dp(MARGIN_DP))
        root.addView(lit, FrameLayout.LayoutParams(0, 0))
        root.addView(card, FrameLayout.LayoutParams(width, WRAP_CONTENT))
        root.setOnClickListener { dismiss() }
        root.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        // the menu stays off the system's bars, whose taps are not its own
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            insets
        }
        dialog.setContentView(root, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        dialog.window?.setLayout(MATCH_PARENT, MATCH_PARENT)
        dialog.setCanceledOnTouchOutside(true)
        refresh()
        dialog.show()
    }

    private fun refresh() {
        val now = menu() ?: return dismiss()
        steps[0].isEnabled = now.toLeft
        steps[1].isEnabled = now.toRight
        steps.forEach { it.alpha = if (it.isEnabled) 1f else OFF }
        anchor()?.let { (view, fill) ->
            if (view.width == 0) return@let
            lit.setImageBitmap(view.drawToBitmap())
            lit.background = GradientDrawable().apply {
                setColor(fill)
                cornerRadius = context.dp(RADIUS_DP).toFloat()
            }
            lit.layoutParams = lit.layoutParams.apply {
                width = view.width
                height = view.height
            }
        }
        root.requestLayout()
    }

    // under the button where there is room, else over it, else where all of it is on the screen
    private fun place() {
        val (view, _) = anchor() ?: return
        val (at, mine) = IntArray(2).also(view::getLocationOnScreen) to IntArray(2).also(root::getLocationOnScreen)
        val (x, y) = at[0] - mine[0] to at[1] - mine[1]
        lit.translationX = (x - root.paddingLeft).toFloat()
        lit.translationY = (y - root.paddingTop).toFloat()
        val gap = context.dp(GAP_DP)
        val margin = context.dp(MARGIN_DP)
        val below = y + view.height + gap
        val above = y - gap - card.height
        val end = root.height - root.paddingBottom
        val top = when {
            below + card.height + margin <= end -> below
            above >= root.paddingTop + margin -> above
            else -> (end - card.height - margin).coerceAtLeast(root.paddingTop)
        }
        val start = root.paddingLeft + margin
        val left = (x + (view.width - card.width) / 2).coerceIn(start, (root.width - root.paddingRight - card.width - margin).coerceAtLeast(start))
        card.translationX = (left - root.paddingLeft).toFloat()
        card.translationY = (top - root.paddingTop).toFloat()
    }

    private fun content(now: ToolbarConfig.Menu) = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, 0, 0, dp(6))
        addView(title())
        if (now.here in ON_BAR) {
            addView(LinearLayout(context).apply {
                setPadding(dp(8), 0, dp(8), dp(8))
                steps.forEach { addView(it, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f).apply { setMargins(dp(4), 0, dp(4), 0) }) }
            })
        }
        addView(View(context).apply { setBackgroundColor(context.styledColor(MaterialR.attr.colorOutlineVariant)) }, LinearLayout.LayoutParams(MATCH_PARENT, dp(1)))
        now.places.forEach { (place, fits) -> addView(line(now, place, fits)) }
    }

    private fun title() = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(LINE_DP)
        setPadding(dp(16), dp(10), dp(16), dp(10))
        addView(ImageView(context).apply {
            setImageResource(ToolbarButtonLooks.drawable(BarIcons.of(button).fallback))
            imageTintList = ColorStateList.valueOf(context.styledColor(android.R.attr.textColorPrimary))
        }, LinearLayout.LayoutParams(dp(ICON_DP), dp(ICON_DP)))
        addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(ToolbarPlaces.name(context, button), TITLE_SP, android.R.attr.textColorPrimary).apply {
                typeface = android.graphics.Typeface.DEFAULT_BOLD
                ViewCompat.setAccessibilityHeading(this, true)
            })
            note(button)?.let { addView(text(context.getString(it), NOTE_SP, android.R.attr.textColorSecondary)) }
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(16) })
    }

    private fun text(said: String, sp: Float, color: Int) = TextView(context).apply {
        text = said
        textSize = sp
        setTextColor(context.styledColor(color))
    }

    private fun step(right: Boolean) = TextView(context).apply {
        setText(if (right) R.string.toolbar_step_right else R.string.toolbar_step_left)
        textSize = STEP_SP
        gravity = Gravity.CENTER
        minimumHeight = dp(STEP_DP)
        setPadding(dp(8), dp(6), dp(8), dp(6))
        setTextColor(context.styledColor(android.R.attr.textColorPrimary))
        val arrow = context.getDrawable(if (right) R.drawable.ic_baseline_arrow_forward_24 else R.drawable.ic_baseline_arrow_back_24)!!.mutate()
        arrow.setTint(context.styledColor(android.R.attr.textColorPrimary))
        arrow.setBounds(0, 0, dp(ARROW_DP), dp(ARROW_DP))
        if (right) setCompoundDrawablesRelative(null, null, arrow, null) else setCompoundDrawablesRelative(arrow, null, null, null)
        compoundDrawablePadding = dp(4)
        background = ripple(rounded(context.styledColor(MaterialR.attr.colorSurfaceContainerHigh)))
        setOnClickListener {
            onStep(right)
            // the page lays the button out in its new slot first
            root.post(::refresh)
        }
    }

    private fun rounded(@ColorInt color: Int) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = context.dp(STEP_RADIUS_DP).toFloat()
    }

    private fun ripple(content: android.graphics.drawable.Drawable?) = android.graphics.drawable.RippleDrawable(
        ColorStateList.valueOf(context.styledColor(android.R.attr.colorControlHighlight)), content, ColorDrawable(-1).takeIf { content == null },
    )

    private fun line(now: ToolbarConfig.Menu, place: Place, fits: Boolean) = LinearLayout(context).apply {
        val here = place == now.here
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(LINE_DP)
        setPadding(dp(16), dp(6), dp(16), dp(6))
        background = ripple(null)
        val color = if (here) android.R.attr.colorPrimary else android.R.attr.textColorPrimary
        addView(ImageView(context).apply {
            setImageResource(R.drawable.ic_baseline_check_24)
            imageTintList = ColorStateList.valueOf(context.styledColor(android.R.attr.colorPrimary))
            visibility = if (here) View.VISIBLE else View.INVISIBLE
        }, LinearLayout.LayoutParams(dp(ICON_DP), dp(ICON_DP)))
        val name = text(context.getString(ToolbarPlaces.label(place)), LINE_SP, color)
        addView(name, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(16) })
        val note = when {
            !fits -> ToolbarPlaces.noRoom(now, place)
            place == Place.Left || place == Place.Right -> R.string.toolbar_always
            else -> null
        }?.let(context::getString)
        note?.let { addView(text(it, NOTE_SP, android.R.attr.textColorSecondary), LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(8) }) }
        contentDescription = note?.let { context.getString(R.string.toolbar_said_with, name.text, it) } ?: name.text
        isEnabled = fits
        alpha = if (fits) 1f else OFF
        accessibilityDelegate = object : View.AccessibilityDelegate() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.isCheckable = true
                info.isChecked = here
            }
        }
        setOnClickListener {
            dismiss()
            if (!here) onPlace(place)
        }
    }

    companion object {
        val ON_BAR = setOf(Place.Left, Place.Right, Place.Toolbar)

        /** Of a button not always there, why the keyboard may not show it. */
        fun note(button: ToolbarButton): Int? = when (button) {
            ToolbarButton.WordHint -> R.string.toolbar_note_english
            ToolbarButton.TradSimp, ToolbarButton.FullWidth, ToolbarButton.Punctuation -> R.string.toolbar_note_chinese
            ToolbarButton.Keyboard -> R.string.toolbar_note_keyboards
            ToolbarButton.OneHanded -> R.string.toolbar_note_one_handed
            ToolbarButton.Handwriting -> R.string.toolbar_note_handwriting
            ToolbarButton.Voice -> R.string.toolbar_note_voice
            else -> null
        }

        private const val WIDTH_DP = 232
        private const val MARGIN_DP = 12
        private const val GAP_DP = 8
        private const val RADIUS_DP = 12
        private const val ELEVATION_DP = 8
        private const val LINE_DP = 46
        private const val STEP_DP = 40
        private const val STEP_RADIUS_DP = 10
        private const val ICON_DP = 22
        private const val ARROW_DP = 18
        private const val TITLE_SP = 15f
        private const val LINE_SP = 15f
        private const val STEP_SP = 14f
        private const val NOTE_SP = 12f
        private const val OFF = 0.4f
    }
}
