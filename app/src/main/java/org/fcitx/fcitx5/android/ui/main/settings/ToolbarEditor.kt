/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Rect
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.StyleSpan
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.ViewCompat
import com.google.android.material.R as MaterialR
import com.google.android.material.button.MaterialButton
import com.google.android.material.materialswitch.MaterialSwitch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Page
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Place
import org.fcitx.fcitx5.android.input.bar.ToolbarPlaces
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.utils.interpolator
import org.fcitx.fcitx5.android.utils.motionSettings
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/**
 * The bar shut and open, ⋯'s panel and the hidden buttons, each dragged to where it should be or tapped for the menu.
 * Draws what it is told and says where a held button is; what that means is the page's to work out.
 */
@SuppressLint("ViewConstructor")
class ToolbarEditor(context: Context, private val page: Actions) : FrameLayout(context) {

    /** Where the finger holding a button is. */
    sealed interface Over {
        /** [x] of the way along the bar, over the [open] one or the shut. */
        data class Bar(val open: Boolean, val x: Float) : Over
        data object Panel : Over
        data object Hidden : Over
    }

    interface Actions {
        fun tapped(button: ToolbarButton)
        fun fixedTapped()
        fun held(button: ToolbarButton, over: Over?)

        /** Whether it went somewhere: one that did not is seen going back. */
        fun dropped(button: ToolbarButton, over: Over?): Boolean
        fun undo()
        fun expandButton(shown: Boolean)
        fun evenSpacing(on: Boolean)
        fun fold(open: Boolean)
    }

    /** [page] as it is, or as it would be with [held] let go. */
    data class Shown(
        val page: Page,
        /** The arrow is on the bar: as [expand] has it, or for a screen reader. */
        val menu: Boolean,
        val expand: Boolean,
        /** As set, though it counts for nothing with [menu]. */
        val even: Boolean,
        val hiddenOpen: Boolean,
        /** On the bar with the phone turned. */
        val landscape: Set<ToolbarButton> = emptySet(),
        val held: ToolbarButton? = null,
        /** Where [held] would go; null: nowhere. */
        val goes: Place? = null,
        val displaced: List<ToolbarButton> = emptyList(),
        /** The place with no room for it. */
        val refused: Place? = null,
        /** [refused] for want of two slots. */
        val twoFree: Boolean = false,
    )

    private val compact = resources.configuration.let {
        it.orientation == Configuration.ORIENTATION_LANDSCAPE && it.screenHeightDp < COMPACT_DP
    }

    // little height left for the panel: the switch scrolls with it
    private val short = compact || resources.configuration.let { it.screenHeightDp / it.fontScale.coerceAtLeast(1f) < SHORT_DP }

    private val theme = ThemeManager.activeTheme

    private val shutTitle = title(R.string.toolbar_section_shut, R.string.toolbar_section_shut_note)
    private val openTitle = heading()
    private val shut = row()
    private val open = row()
    private val line = TextView(context).apply {
        textSize = LINE_SP
        gravity = Gravity.CENTER_VERTICAL
        accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_POLITE
    }
    private val undo = MaterialButton(context, null, androidx.appcompat.R.attr.borderlessButtonStyle).apply {
        setText(R.string.undo)
        setOnClickListener { page.undo() }
    }
    private val lineRow = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(if (compact) LINE_COMPACT_DP else LINE_DP)
        setPadding(dp(SIDE_DP), 0, dp(4), 0)
        addView(line, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        addView(undo, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
    }
    private val panel = ToolbarGrid(context)
    val hiddenTitle = TextView(context).apply {
        textSize = TITLE_SP
        gravity = Gravity.CENTER_VERTICAL
        minHeight = dp(HIDDEN_DP)
        setPadding(dp(SIDE_DP), 0, dp(SIDE_DP), 0)
        setTextColor(context.styledColor(android.R.attr.textColorPrimary))
        ViewCompat.setAccessibilityHeading(this, true)
    }
    private val hidden = ToolbarGrid(context)

    val expand = MaterialSwitch(context).apply { setOnCheckedChangeListener { _, on -> page.expandButton(on) } }
    val even = MaterialSwitch(context).apply { setOnCheckedChangeListener { _, on -> page.evenSpacing(on) } }
    private val evenNote = text(R.string.toolbar_even_spacing_summary, NOTE_SP, android.R.attr.textColorSecondary)
    private val evenRow = switchRow(even, R.string.toolbar_even_spacing, evenNote)

    private val footer = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, dp(4), 0, dp(4))
        addView(switchRow(expand, R.string.toolbar_expand_button, text(R.string.toolbar_expand_button_summary, NOTE_SP, android.R.attr.textColorSecondary)))
        addView(evenRow)
    }

    private fun switchRow(switch: MaterialSwitch, name: Int, note: View) = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(SIDE_DP), dp(4), dp(SIDE_DP), dp(4))
        val texts = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(name, FOOT_SP, android.R.attr.textColorPrimary))
            addView(note)
        }
        addView(texts, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginEnd = dp(12) })
        addView(switch)
        // one thing to a screen reader: the switch, named by the row
        texts.importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        switch.contentDescription = context.getString(name)
        setOnClickListener { switch.toggle() }
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    private val content = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        addView(LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(SIDE_DP), dp(8), dp(SIDE_DP), 0)
            addView(ImageView(context).apply {
                setImageResource(ToolbarButtonLooks.drawable(BarIcons.MORE.fallback))
                imageTintList = ColorStateList.valueOf(context.styledColor(android.R.attr.textColorPrimary))
            }, LinearLayout.LayoutParams(dp(DOTS_DP), dp(DOTS_DP)).apply { marginEnd = dp(8) })
            addView(title(R.string.toolbar_section_panel, R.string.toolbar_section_panel_note))
        })
        addView(panel, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(dp(GRID_DP), 0, dp(GRID_DP), 0) })
        addView(divider())
        addView(hiddenTitle, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        addView(hidden, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(dp(GRID_DP), 0, dp(GRID_DP), 0) })
        if (short) {
            addView(divider())
            addView(footer, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
    }

    private val scroll = ScrollView(context).apply { addView(content, LayoutParams(MATCH_PARENT, WRAP_CONTENT)) }

    private val column = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        fun full(v: View) = addView(v, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        if (!compact) full(shutTitle.apply { setPadding(dp(SIDE_DP), dp(8), dp(SIDE_DP), dp(8)) })
        full(shut)
        if (!compact) full(openTitle.apply { setPadding(dp(SIDE_DP), dp(12), dp(SIDE_DP), dp(8)) })
        addView(open, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { if (compact) topMargin = dp(4) })
        full(lineRow)
        addView(divider())
        addView(scroll, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        if (!short) {
            addView(divider())
            full(footer)
        }
    }

    private val tile = ImageView(context).apply {
        scaleType = ImageView.ScaleType.CENTER
        background = GradientDrawable().apply {
            setColor(context.styledColor(android.R.attr.colorPrimary))
            cornerRadius = dp(TILE_RADIUS_DP).toFloat()
        }
        imageTintList = ColorStateList.valueOf(context.styledColor(MaterialR.attr.colorOnPrimary))
        elevation = dp(TILE_UP_DP).toFloat()
        visibility = GONE
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    init {
        addView(column, LayoutParams(MATCH_PARENT, MATCH_PARENT))
        addView(tile, LayoutParams(dp(TILE_DP), dp(TILE_DP)))
        for (row in listOf(shut, open)) {
            row.onButton = { b, _ -> page.tapped(b) }
            row.onFixed = { page.fixedTapped() }
        }
        panel.onButton = { b, _ -> page.tapped(b) }
        hidden.onButton = { b, _ -> page.tapped(b) }
        hiddenTitle.setOnClickListener { page.fold(!shown.hiddenOpen) }
    }

    private var shown = Shown(Page(0, 0), menu = true, expand = true, even = false, hiddenOpen = false)

    // the last one shown with nothing held: the held one's own place among those that made way for it
    private var before = shown.page

    /** A button's view where it is now, and what is behind it. */
    fun viewOf(button: ToolbarButton): Pair<View, Int>? =
        (shut.view(button) ?: open.view(button))?.let { it to shut.fill }
            ?: (panel.view(button) ?: hidden.view(button))?.let { it to context.styledColor(android.R.attr.colorBackground) }

    fun say(text: CharSequence, strong: Boolean = false, error: Boolean = false, canUndo: Boolean = false) {
        line.text = text
        line.typeface = if (strong || error) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
        line.setTextColor(context.styledColor(if (error) androidx.appcompat.R.attr.colorError else if (strong) android.R.attr.colorPrimary else android.R.attr.textColorSecondary))
        undo.visibility = if (canUndo) VISIBLE else GONE
    }

    fun show(now: Shown) {
        shown = now
        if (now.held == null) before = now.page
        showBar(now)
        showPanel(now)
        openTitle.text = titled(R.string.toolbar_section_open, opensBy(now))
        if (expand.isChecked != now.expand) expand.isChecked = now.expand
        if (even.isChecked != now.even) even.isChecked = now.even
        val needs = context.getString(if (now.expand) R.string.toolbar_even_spacing_needs else R.string.toolbar_even_spacing_summary)
        evenNote.text = needs
        even.isEnabled = !now.expand
        evenRow.isEnabled = !now.expand
        (evenRow.getChildAt(0) as ViewGroup).getChildAt(0).alpha = if (now.expand) GREYED else 1f
        even.contentDescription = context.getString(R.string.toolbar_said_with, context.getString(R.string.toolbar_even_spacing), needs)
    }

    private fun opensBy(now: Shown) = when {
        now.page.toolbar.isEmpty() || now.menu && now.page.toolbar == listOf(ToolbarButton.More) -> R.string.toolbar_section_open_none
        now.menu -> R.string.toolbar_section_open_note
        else -> R.string.toolbar_section_open_swipe
    }

    private fun showBar(now: Shown) {
        val p = now.page
        // nothing on the toolbar, nothing to open; ⋯ alone there is in the arrow's place
        val menu = if (now.menu && p.toolbar.isNotEmpty()) 1 else 0
        val moreOnly = menu == 1 && p.toolbar == listOf(ToolbarButton.More)
        val buttons = if (moreOnly) emptyList() else p.toolbar
        val end = p.count - p.pinned.size
        fun slot(b: ToolbarButton, mine: Boolean) = if (b == now.held) ToolbarRow.Slot.Gap.takeIf { mine } else ToolbarRow.Slot.Button(b, mine)
        fun sides(mine: Boolean) = p.left.mapIndexed { i, b -> menu + i to slot(b, mine) } + p.pinned.mapIndexed { i, b -> end + i to slot(b, mine) }
        fun row(slots: List<Pair<Int, ToolbarRow.Slot?>>) = slots.mapNotNull { (at, s) -> s?.let { at to it } }.toMap()
        fun arrow(mine: Boolean) = if (menu == 0) emptyList() else listOf(0 to if (moreOnly) slot(ToolbarButton.More, mine) else ToolbarRow.Slot.Arrow)
        val free = menu + p.left.size
        val inOrder = (p.left + p.pinned).mapIndexed { i, b -> i to slot(b, mine = true) }
        val evenly = now.even && !now.menu && inOrder.isNotEmpty()
        shut.refuses(evenly && (now.refused == Place.Left || now.refused == Place.Right))
        if (evenly) shut.show(p.count, row(inOrder), emptyList(), open = false, p.left.size to p.pinned.size, ::placeSaid)
        else shut.show(p.count, row(arrow(mine = true) + sides(mine = true)), shutLabels(now, free, end), open = false, says = ::placeSaid)
        val openSlots = arrow(mine = false) + buttons.mapIndexed { i, b -> free + i to slot(b, true) } + sides(mine = false)
        open.show(p.count, row(openSlots), openLabels(now, free + buttons.size, end, buttons.none { it != ToolbarButton.More }), open = true, says = ::placeSaid)
    }

    private fun shutLabels(now: Shown, from: Int, to: Int): List<ToolbarRow.Label> {
        if (to <= from) return emptyList()
        if (now.held == null) return if (compact) listOf(ToolbarRow.Label("title", titled(R.string.toolbar_section_shut, R.string.toolbar_section_shut_note), from, to)) else emptyList()
        if (now.refused == Place.Left || now.refused == Place.Right) return refusal(R.string.toolbar_full, from, to)
        val half = (from + to + 1) / 2
        return listOf(
            ToolbarRow.Label("left", context.getString(R.string.toolbar_zone_left), from, half, zone = true),
            ToolbarRow.Label("right", context.getString(R.string.toolbar_zone_right), half, to, zone = true),
        ).filter { it.to > it.from }
    }

    private fun refusal(words: Int, from: Int, to: Int) =
        listOf(ToolbarRow.Label("full", context.getString(words), from, to, zone = true, refused = true))

    private fun openLabels(now: Shown, from: Int, to: Int, empty: Boolean): List<ToolbarRow.Label> = when {
        to <= from -> emptyList()
        now.refused == Place.Toolbar -> refusal(if (now.twoFree) R.string.toolbar_two_free else R.string.toolbar_full, from, to)
        // the arrow needs one of its own
        empty -> if (now.menu && to - from < 2) emptyList() else listOf(ToolbarRow.Label("empty", context.getString(R.string.toolbar_open_empty), from, to, slot = true))
        compact && to - from >= TITLE_SLOTS -> {
            listOf(ToolbarRow.Label("title", titled(R.string.toolbar_section_open, opensBy(now)), from, to))
        }
        else -> emptyList()
    }

    private fun showPanel(now: Shown) {
        val p = now.page
        fun items(buttons: List<ToolbarButton>, was: List<ToolbarButton>, place: Place): List<ToolbarGrid.Item> {
            val held = now.held
            val all = buttons.map {
                val kind = if (it != held) ToolbarGrid.Kind.Button else if (now.goes == place) ToolbarGrid.Kind.To else ToolbarGrid.Kind.From
                ToolbarGrid.Item(it, kind, made = it in now.displaced, badge = (place == Place.Panel && it in p.overflow || it == ToolbarButton.More) && it in now.landscape)
            }
            if (held == null || held in buttons || held !in was) return all
            // it left a hole here, after those that came in before it
            val at = (was.indexOf(held) + now.displaced.count { it in buttons && it !in was }).coerceAtMost(all.size)
            return all.take(at) + ToolbarGrid.Item(held, ToolbarGrid.Kind.From) + all.drop(at)
        }
        panel.show(items(p.overflow + p.panel, before.overflow + before.panel, Place.Panel), ::placeSaid)
        hidden.show(if (now.hiddenOpen) items(p.hidden, before.hidden, Place.Hidden) else emptyList(), ::placeSaid)
        val count = p.hidden.size
        hiddenTitle.text = SpannableStringBuilder(context.getString(R.string.toolbar_section_hidden, count)).append(noted("  " + context.getString(R.string.toolbar_section_hidden_note)))
        ViewCompat.setStateDescription(hiddenTitle, context.getString(if (now.hiddenOpen) R.string.settings_card_expanded else R.string.settings_card_collapsed))
        val fold = context.getDrawable(if (now.hiddenOpen) R.drawable.ic_baseline_expand_less_24 else R.drawable.ic_baseline_expand_more_24)!!.mutate()
        fold.setTint(context.styledColor(android.R.attr.textColorSecondary))
        hiddenTitle.setCompoundDrawablesRelativeWithIntrinsicBounds(null, null, fold, null)
        val target = now.held != null && now.goes == Place.Hidden
        hiddenTitle.background = if (target) context.styledColor(android.R.attr.colorPrimary).let {
            ToolbarCells.outline(context, it, ToolbarCells.veil(it), dp(TILE_RADIUS_DP).toFloat(), dashed = true)
        } else null
    }

    // 「剪贴板，展开后显示，第 4 个，共 4 个」
    private fun placeSaid(button: ToolbarButton): CharSequence {
        val p = shown.page
        val (place, all) = listOf(
            R.string.toolbar_place_left to p.left, R.string.toolbar_place_right to p.pinned, R.string.toolbar_place_open to p.toolbar,
            R.string.toolbar_place_panel to p.overflow + p.panel, R.string.toolbar_place_hidden to p.hidden,
        ).firstOrNull { button in it.second } ?: return ToolbarPlaces.name(context, button)
        return context.getString(R.string.toolbar_place_said, ToolbarPlaces.name(context, button), context.getString(place), all.indexOf(button) + 1, all.size)
    }

    // the finger: a bar's button is held as it moves off, one in the panel by a long press, for a move there scrolls
    private var pointer = 0
    private var downX = 0f
    private var downY = 0f
    private var x = 0f
    private var y = 0f
    private var under: ToolbarButton? = null
    private var underOnBar = false
    private var held: ToolbarButton? = null
    private val slop = ViewConfiguration.get(context).scaledTouchSlop
    private val lift = Runnable { lift() }

    val holding get() = held != null

    override fun dispatchTouchEvent(e: MotionEvent): Boolean {
        val action = e.actionMasked
        if (action == MotionEvent.ACTION_DOWN) {
            letGo()
            pointer = e.getPointerId(0)
            downX = e.x
            downY = e.y
            find(e.x, e.y)
            if (under != null) postDelayed(lift, ViewConfiguration.getLongPressTimeout().toLong())
        }
        val at = e.findPointerIndex(pointer)
        if (at >= 0) {
            x = e.getX(at)
            y = e.getY(at)
        }
        val moved = action == MotionEvent.ACTION_MOVE && maxOf(kotlin.math.abs(x - downX), kotlin.math.abs(y - downY)) > slop
        if (held == null && under != null && moved) {
            removeCallbacks(lift)
            if (underOnBar) lift() else under = null
        }
        if (held == null) {
            if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL || action == MotionEvent.ACTION_POINTER_DOWN) {
                removeCallbacks(lift)
                under = null
            }
            return super.dispatchTouchEvent(e)
        }
        when {
            action == MotionEvent.ACTION_CANCEL -> drop(null)
            action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP && e.getPointerId(e.actionIndex) == pointer -> drop(over())
            action == MotionEvent.ACTION_MOVE -> follow()
        }
        return true
    }

    private fun find(x: Float, y: Float) {
        under = null
        for (row in listOf(shut, open)) {
            val r = bounds(row)
            row.buttonAt(x - r.left, y - r.top)?.takeIf { r.contains(x.toInt(), y.toInt()) }?.let {
                under = it.first
                underOnBar = true
            }
        }
        if (under != null || !bounds(scroll).contains(x.toInt(), y.toInt())) return
        for (grid in listOf(panel, hidden)) {
            val r = bounds(grid)
            grid.buttonAt(x - r.left, y - r.top)?.let {
                under = it.first
                underOnBar = false
            }
        }
    }

    private fun bounds(v: View) = Rect(0, 0, v.width, v.height).also { offsetDescendantRectToMyCoords(v, it) }

    private fun lift() {
        val button = under ?: return
        removeCallbacks(lift)
        held = button
        // the views under the finger let go of it: no tap, no scroll
        val cancel = MotionEvent.obtain(0, 0, MotionEvent.ACTION_CANCEL, x, y, 0)
        super.dispatchTouchEvent(cancel)
        cancel.recycle()
        parent?.requestDisallowInterceptTouchEvent(true)
        performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        tile.animate().cancel()
        tile.setImageResource(ToolbarButtonLooks.drawable(BarIcons.of(button).fallback))
        tile.visibility = VISIBLE
        follow()
    }

    private fun follow() {
        val button = held ?: return
        tile.translationX = (x - tile.width.orTile() / 2f).coerceIn(0f, (width - tile.width.orTile()).coerceAtLeast(0).toFloat())
        // over the finger, which would hide it
        tile.translationY = (y - dp(TILE_OVER_DP) - tile.height.orTile() / 2f).coerceAtLeast(0f)
        page.held(button, over())
        if (!scrolling && scrollStep() != 0) {
            scrolling = true
            postOnAnimation(scroller)
        }
    }

    private fun Int.orTile() = if (this > 0) this else dp(TILE_DP)

    // a row takes its heading and the line under it too: the finger hides less of it from there
    private fun over(): Over? {
        val list = bounds(scroll)
        val hiddenTop = bounds(hiddenTitle).top
        val hiddenEnd = if (short) bounds(footer).top else Int.MAX_VALUE
        val line = bounds(lineRow)
        return when {
            y < 0 || y >= list.bottom -> null
            y < bounds(open).top - (if (compact) 0 else openTitle.height) -> Over.Bar(open = false, along())
            y < line.bottom -> Over.Bar(open = true, along())
            y < maxOf(hiddenTop, list.top) -> Over.Panel
            y < hiddenEnd -> Over.Hidden
            else -> null
        }
    }

    private fun along() = if (shut.width > 0) (x - bounds(shut).left) / shut.width else 0f

    // of the panel under a button held at its edge; 0, away from it or at the list's end
    private fun scrollStep(): Int {
        val list = bounds(scroll)
        val edge = dp(EDGE_DP)
        val by = when {
            y > list.bottom - edge && y < list.bottom -> dp(SCROLL_DP)
            y > list.top && y < list.top + edge -> -dp(SCROLL_DP)
            else -> 0
        }
        return if (scroll.canScrollVertically(by)) by else 0
    }

    private var scrolling = false

    // posted again by follow alone, while there is more to scroll
    private val scroller = Runnable {
        scrolling = false
        val by = scrollStep()
        if (held != null && by != 0) {
            scroll.scrollBy(0, by)
            follow()
        }
    }

    private fun drop(over: Over?) {
        val button = held ?: return
        held = null
        under = null
        removeCallbacks(scroller)
        scrolling = false
        if (page.dropped(button, over)) {
            tile.visibility = GONE
            return
        }
        val home = viewOf(button)?.first
        val ms = RustMotion.enter(Motion.Medium, motionSettings())
        if (home == null || ms <= 0) {
            tile.visibility = GONE
            return
        }
        val to = bounds(home)
        tile.animate().translationX(to.exactCenterX() - tile.width / 2f).translationY(to.exactCenterY() - tile.height / 2f)
            .setDuration(ms).setInterpolator(Motion.Curve.Move.interpolator).withEndAction { tile.visibility = GONE }
    }

    /** The page is going, or changed under the finger: the button stays where it is. */
    fun letGo() {
        removeCallbacks(lift)
        drop(null)
    }

    override fun onDetachedFromWindow() {
        letGo()
        super.onDetachedFromWindow()
    }

    private fun row() = ToolbarRow(context, theme)

    private fun text(said: Int, sp: Float, color: Int) = TextView(context).apply {
        setText(said)
        textSize = sp
        setTextColor(context.styledColor(color))
    }

    private fun heading() = TextView(context).apply {
        textSize = TITLE_SP
        setTextColor(context.styledColor(android.R.attr.textColorPrimary))
        ViewCompat.setAccessibilityHeading(this, true)
    }

    private fun title(name: Int, note: Int) = heading().apply { text = titled(name, note) }

    private fun titled(name: Int, note: Int): CharSequence = SpannableStringBuilder().apply {
        append(context.getString(name), StyleSpan(Typeface.BOLD), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        append(noted("  " + context.getString(note)))
    }

    private fun noted(note: String) = SpannableStringBuilder(note).apply {
        setSpan(ForegroundColorSpan(context.styledColor(android.R.attr.textColorSecondary)), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        setSpan(RelativeSizeSpan(NOTE_SIZE), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }

    private fun divider() = View(context).apply {
        setBackgroundColor(context.styledColor(MaterialR.attr.colorOutlineVariant))
        layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, 1)
    }

    private companion object {
        const val GREYED = 0.38f
        const val COMPACT_DP = 480
        const val SHORT_DP = 620
        const val SIDE_DP = 16
        const val GRID_DP = 8
        const val LINE_DP = 48
        const val LINE_COMPACT_DP = 36
        const val HIDDEN_DP = 52
        const val DOTS_DP = 20
        const val TITLE_SP = 15f
        const val LINE_SP = 14f
        const val FOOT_SP = 15f
        const val NOTE_SP = 13f
        const val NOTE_SIZE = 0.9f
        const val TITLE_SLOTS = 4
        const val TILE_DP = 46
        const val TILE_RADIUS_DP = 14
        const val TILE_UP_DP = 8
        const val TILE_OVER_DP = 44
        const val EDGE_DP = 48
        const val SCROLL_DP = 6
    }
}
