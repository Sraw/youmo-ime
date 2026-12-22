/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.annotation.ColorInt
import androidx.appcompat.widget.AppCompatTextView
import com.google.android.material.R as MaterialR
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ToolbarPlaces
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.utils.interpolator
import org.fcitx.fcitx5.android.utils.motionSettings
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/** Views kept by what they stand for: one shown again elsewhere slides there. */
abstract class ToolbarCells(context: Context) : ViewGroup(context) {

    /** Under [key] always the same view. */
    protected class Cell(val key: Any, val view: View, val place: Rect)

    private var cells = emptyList<Cell>()

    private val was = HashMap<View, Rect>()

    protected fun show(now: List<Cell>) {
        val kept = now.mapTo(HashSet()) { it.view }
        cells.filter { it.view !in kept }.forEach {
            was.remove(it.view)
            removeView(it.view)
        }
        now.forEach { if (it.view.parent == null) addView(it.view) }
        cells = now
        requestLayout()
    }

    /** From [Cell.place], in cells or px as the group has it, to px. */
    protected abstract fun place(cell: Rect): Rect

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val ms = RustMotion.enter(Motion.Medium, motionSettings())
        for (cell in cells) {
            val to = place(cell.place)
            val v = cell.view
            v.measure(MeasureSpec.makeMeasureSpec(to.width(), MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(to.height(), MeasureSpec.EXACTLY))
            v.layout(to.left, to.top, to.right, to.bottom)
            val from = was.put(v, to)
            // a rotation or a new width is no move
            val still = changed || ms <= 0
            if (from == null || from == to || still) continue
            v.translationX += from.left - to.left
            v.translationY += from.top - to.top
            v.animate().translationX(0f).translationY(0f).setDuration(ms).setInterpolator(Motion.Curve.Move.interpolator)
        }
    }

    companion object {
        fun outline(context: Context, @ColorInt stroke: Int, @ColorInt fill: Int, radius: Float?, dashed: Boolean) = GradientDrawable().apply {
            shape = if (radius == null) GradientDrawable.OVAL else GradientDrawable.RECTANGLE
            radius?.let { cornerRadius = it }
            setColor(fill)
            if (dashed) setStroke(context.dp(STROKE_DP), stroke, context.dp(DASH_DP).toFloat(), context.dp(DASH_DP).toFloat())
            else setStroke(context.dp(STROKE_DP), stroke)
        }

        fun veil(@ColorInt color: Int) = (color and RGB) or (VEIL shl ALPHA)

        private const val STROKE_DP = 2
        private const val DASH_DP = 3
        private const val RGB = 0xFFFFFF
        private const val VEIL = 0x1F
        private const val ALPHA = 24
    }
}

/** The keyboard's bar in its theme, shut or open, a slot a cell of the whole width. */
class ToolbarRow(context: Context, theme: Theme) : ToolbarCells(context) {

    sealed interface Slot {
        /** [mine]: moved from here, else drawn faint to say its slot is taken. */
        data class Button(val button: ToolbarButton, val mine: Boolean) : Slot

        data object Arrow : Slot

        /** Where the held one would go. */
        data object Gap : Slot
    }

    /**
     * [text] over the empty slots [from] until [to]; a drop zone's outline where [zone], red where [refused]; an empty
     * slot in its place where [slot] and it has no room on one line.
     */
    data class Label(
        val key: String, val text: CharSequence, val from: Int, val to: Int,
        val zone: Boolean = false, val refused: Boolean = false, val slot: Boolean = false,
    )

    /** Its words whole or none, never cut; read out either way. */
    class LabelView(context: Context) : AppCompatTextView(context) {
        /** Drawn at the first free slot, that wide, where the words are not. */
        var slot: Drawable? = null
        var slotPx = 0

        val whole: Boolean get() = layout.let {
            it != null && it.lineCount <= maxLines && it.height <= height && (0 until it.lineCount).none { n -> it.getEllipsisCount(n) > 0 }
        }

        override fun onDraw(canvas: Canvas) {
            if (whole) return super.onDraw(canvas)
            slot?.run {
                setBounds(0, 0, minOf(slotPx, width), height)
                draw(canvas)
            }
        }
    }

    var onButton: ((ToolbarButton, View) -> Unit)? = null
    var onFixed: (() -> Unit)? = null

    private val look = SceneBar.of(context, theme)
    private val theme = theme

    private val buttons = HashMap<ToolbarButton, ToolButton>()
    private val labels = HashMap<String, LabelView>()
    private val gap = View(context)
    private var arrow: ToolButton? = null

    private var count = 1

    // how many at the left and at the right: the slots are then theirs in order, evenly spaced
    private var even: Pair<Int, Int>? = null
    private var spots = emptyList<ToolbarConfig.Spot>()

    private val accent = context.styledColor(android.R.attr.colorPrimary)
    private val refusal = context.styledColor(androidx.appcompat.R.attr.colorError)

    init {
        background = SceneBar.background(look) ?: android.graphics.drawable.ColorDrawable(theme.barColor)
        layoutDirection = LAYOUT_DIRECTION_LTR
    }

    @ColorInt
    val fill: Int = theme.barColor

    /** The whole row red: evenly spaced it has no free part to say so in. */
    fun refuses(on: Boolean) {
        foreground = if (on) outline(context, refusal, veil(refusal), dp(RADIUS_DP).toFloat(), dashed = true) else null
    }

    fun view(button: ToolbarButton): View? = buttons[button]?.takeIf { it.parent != null && it.isEnabled }

    fun buttonAt(x: Float, y: Float): Pair<ToolbarButton, View>? = buttons.entries.firstOrNull { (_, v) ->
        v.parent != null && v.isEnabled && x >= v.left && x < v.right && y >= v.top && y < v.bottom
    }?.let { it.key to it.value }

    /** [open]: the arrow turned as it is over the open toolbar. [even]: so many at the left and the right spread over the row, [slots] in their order. */
    @Suppress("LongParameterList")
    fun show(count: Int, slots: Map<Int, Slot>, labels: List<Label>, open: Boolean, even: Pair<Int, Int>? = null, says: (ToolbarButton) -> CharSequence) {
        this.count = count.coerceAtLeast(1)
        this.even = even
        show(slots.map { (at, slot) ->
            when (slot) {
                is Slot.Button -> Cell(slot.button, button(slot, says), Rect(at, 0, at + 1, 1))
                Slot.Arrow -> Cell(slot, arrow(open), Rect(at, 0, at + 1, 1))
                Slot.Gap -> Cell(slot, gap.also { it.background = outline(context, accent, veil(accent), dp(RADIUS_DP).toFloat(), dashed = true) }, Rect(at, 0, at + 1, 1))
            }
        } + labels.map { Cell(it.key, label(it), Rect(it.from, 0, it.to, 1)) })
    }

    private fun button(slot: Slot.Button, says: (ToolbarButton) -> CharSequence) = buttons.getOrPut(slot.button) {
        sized(ToolButton(context, BarIcons.of(slot.button), theme, look.toolbar))
    }.apply {
        alpha = if (slot.mine) 1f else FAINT
        isEnabled = slot.mine
        importantForAccessibility = if (slot.mine) IMPORTANT_FOR_ACCESSIBILITY_YES else IMPORTANT_FOR_ACCESSIBILITY_NO
        contentDescription = says(slot.button)
        setOnClickListener(if (slot.mine) OnClickListener { onButton?.invoke(slot.button, it) } else null)
        chooses(this)
    }

    private fun arrow(open: Boolean) = arrow ?: fixed(BarIcons.menu(open), if (open) R.string.hide_toolbar else R.string.expand_toolbar).also {
        it.iconRotation = if (open) QUARTER else -QUARTER
        arrow = it
    }

    private fun fixed(icon: BarIcons.Icon, name: Int) = sized(ToolButton(context, icon, theme, look.toolbar)).apply {
        iconAlpha = FIXED
        contentDescription = context.getString(R.string.toolbar_fixed_said, context.getString(name))
        setOnClickListener { onFixed?.invoke() }
    }

    private fun sized(button: ToolButton) = button.apply { fixIconSize(dp(KawaiiBarComponent.ICON_DP)) }

    private fun label(l: Label) = labels.getOrPut(l.key) {
        LabelView(context).apply {
            gravity = Gravity.CENTER
            ellipsize = TextUtils.TruncateAt.END
        }
    }.apply {
        maxLines = if (l.slot) 1 else 2
        slot = if (l.slot) emptySlot() else null
        val color = if (l.refused) refusal else accent
        text = l.text
        textSize = LABEL_SP
        setTextColor(if (l.zone) color else look.toolbar.icon.value)
        setPadding(dp(PAD_DP), 0, dp(PAD_DP), 0)
        background = if (l.zone) outline(context, color, veil(color), dp(RADIUS_DP).toFloat(), dashed = true) else null
    }

    private fun emptySlot(): Drawable {
        val ink = look.toolbar.icon.value
        val plus = context.getDrawable(R.drawable.ic_baseline_plus_24)!!.mutate().apply { setTint(ink) }
        return LayerDrawable(arrayOf(outline(context, ink, 0, dp(RADIUS_DP).toFloat(), dashed = true), plus)).apply {
            setLayerGravity(1, Gravity.CENTER)
            setLayerSize(1, dp(KawaiiBarComponent.ICON_DP), dp(KawaiiBarComponent.ICON_DP))
        }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        labels.values.forEach { it.slotPx = width / count }
        spots = even?.let { (left, right) -> RustBarRules.spread(width, width / count, left, right) }.orEmpty()
        setMeasuredDimension(width, dp(KawaiiBarComponent.heightDp(context)))
    }

    override fun place(cell: Rect): Rect {
        spots.getOrNull(cell.left)?.let { return Rect(it.at, 0, it.at + width / count, height) }
        // zones and the gap stand off the row's edges and each other
        val inset = if (cell.width() > 1) dp(ZONE_INSET_DP) else 0
        return Rect(cell.left * width / count + inset, inset, cell.right * width / count - inset, height - inset)
    }

    private companion object {
        const val FAINT = 0.3f
        const val FIXED = 0.55f
        const val QUARTER = 90f
        const val RADIUS_DP = 10
        const val PAD_DP = 8
        const val ZONE_INSET_DP = 3
        const val LABEL_SP = 13f
    }
}

/** A button's place is chosen by a tap: said so to a screen reader. */
internal fun chooses(view: View) = androidx.core.view.ViewCompat.replaceAccessibilityAction(
    view, androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat.ACTION_CLICK,
    view.context.getString(R.string.toolbar_choose_place), null,
)

/** Buttons off the bar, an icon over its name, as many to a line as their names have room for. */
class ToolbarGrid(context: Context) : ToolbarCells(context) {

    /** [from]: where the held one came from. [to]: where it would go. */
    enum class Kind { Button, From, To }

    /** [made]: sent here by the held one. */
    data class Item(val button: ToolbarButton, val kind: Kind = Kind.Button, val made: Boolean = false, val badge: Boolean = false)

    var onButton: ((ToolbarButton, View) -> Unit)? = null

    private val views = HashMap<ToolbarButton, ButtonCell>()
    private var items = emptyList<Item>()
    private var says: (ToolbarButton) -> CharSequence = { "" }
    private var rows = IntArray(0)
    private var columns = 1

    fun view(button: ToolbarButton): View? = views[button]?.takeIf { it.parent != null }

    fun buttonAt(x: Float, y: Float): Pair<ToolbarButton, View>? = views.entries.firstOrNull { (_, v) ->
        v.parent != null && x >= v.left && x < v.right && y >= v.top && y < v.bottom
    }?.let { it.key to it.value }

    fun show(items: List<Item>, says: (ToolbarButton) -> CharSequence) {
        this.items = items
        this.says = says
        show(items.mapIndexed { i, item ->
            Cell(item.button, views.getOrPut(item.button) { ButtonCell(item.button) }.also { it.dress(item) }, Rect(i, 0, i + 1, 1))
        })
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val names = resources.configuration.fontScale.coerceAtLeast(1f)
        val fit = (width / resources.displayMetrics.density / (CELL_DP * names)).toInt()
        // as the keyboard's panel, four, while the screen is a phone's upright
        columns = fit.coerceIn(2, if (width >= dp(WIDE_DP)) MOST else PANEL_COLUMNS)
        val cell = MeasureSpec.makeMeasureSpec(width / columns, MeasureSpec.EXACTLY)
        rows = items.chunked(columns).map { line ->
            line.maxOf { i -> views.getValue(i.button).also { it.measure(cell, MeasureSpec.UNSPECIFIED) }.measuredHeight }
        }.toIntArray()
        setMeasuredDimension(width, rows.sum())
    }

    override fun place(cell: Rect): Rect {
        val (line, at) = cell.left / columns to cell.left % columns
        val top = rows.take(line).sum()
        val w = width / columns
        return Rect(at * w, top, (at + 1) * w, top + rows[line])
    }

    private inner class ButtonCell(val button: ToolbarButton) : FrameLayout(context) {
        private val circle = ImageView(context).apply { scaleType = ImageView.ScaleType.CENTER }
        private val name = TextView(context).apply {
            textSize = NAME_SP
            gravity = Gravity.CENTER_HORIZONTAL
            maxLines = 2
            ellipsize = TextUtils.TruncateAt.END
            text = ToolbarPlaces.name(context, button)
            setTextColor(context.styledColor(android.R.attr.textColorPrimary))
        }
        private val badge = TextView(context).apply {
            setText(R.string.toolbar_on_bar_landscape)
            // no larger where the letters are, or it hides the picture
            setTextSize(TypedValue.COMPLEX_UNIT_DIP, BADGE_SP * minOf(resources.configuration.fontScale, BADGE_SCALE))
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.END
            setPadding(dp(6), dp(1), dp(6), dp(1))
            setTextColor(context.styledColor(MaterialR.attr.colorOnPrimary))
            background = GradientDrawable().apply {
                setColor(context.styledColor(android.R.attr.colorPrimary))
                cornerRadius = dp(BADGE_RADIUS_DP).toFloat()
            }
        }

        init {
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(dp(4), dp(8), dp(4), dp(8))
                addView(circle, LinearLayout.LayoutParams(dp(CIRCLE_DP), dp(CIRCLE_DP)))
                addView(name, LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT).apply { topMargin = dp(5) })
            }, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
            // over the circle's top right, short of its picture
            addView(badge, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.END))
            isFocusable = true
            setOnClickListener { onButton?.invoke(button, this) }
            chooses(this)
        }

        private fun said(button: ToolbarButton) =
            context.getString(R.string.toolbar_said_with, says(button), context.getString(R.string.toolbar_on_bar_landscape_said))

        fun dress(item: Item) {
            val held = item.kind != Kind.Button
            val accent = context.styledColor(android.R.attr.colorPrimary)
            circle.background = when {
                item.kind == Kind.From -> outline(context, context.styledColor(android.R.attr.textColorSecondary), 0, null, dashed = true)
                item.kind == Kind.To -> outline(context, accent, veil(accent), null, dashed = true)
                item.made -> outline(context, accent, context.styledColor(MaterialR.attr.colorSurfaceContainerHigh), null, dashed = false)
                else -> GradientDrawable().apply {
                    shape = GradientDrawable.OVAL
                    setColor(context.styledColor(MaterialR.attr.colorSurfaceContainerHigh))
                }
            }
            circle.setImageResource(if (held) 0 else ToolbarButtonLooks.drawable(BarIcons.of(button).fallback))
            circle.imageTintList = ColorStateList.valueOf(context.styledColor(android.R.attr.textColorPrimary))
            name.visibility = if (held) INVISIBLE else VISIBLE
            badge.visibility = if (item.badge && !held) VISIBLE else GONE
            contentDescription = if (item.badge) said(button) else says(button)
        }
    }

    private companion object {
        const val CELL_DP = 78
        const val PANEL_COLUMNS = 4
        const val MOST = 12
        const val WIDE_DP = 560
        const val CIRCLE_DP = 40
        const val NAME_SP = 12f
        const val BADGE_SP = 10f
        const val BADGE_SCALE = 1.2f
        const val BADGE_RADIUS_DP = 9
    }
}
