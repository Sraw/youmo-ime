/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2024 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates.expanded

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.view.Gravity
import android.view.LayoutInflater
import android.view.MotionEvent
import android.widget.TextView
import androidx.constraintlayout.widget.ConstraintLayout
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.keyboard.BaseKeyboard
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.engine.rs.RustExpandedZones
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.SceneKeyDef
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneEnvs
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayout
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.look.ThemeLook
import org.fcitx.fcitx5.android.utils.singleSideBorderDrawable
import splitties.dimensions.dp
import splitties.views.backgroundColor
import splitties.views.dsl.constraintlayout.bottomOfParent
import splitties.views.dsl.constraintlayout.bottomToTopOf
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.matchConstraints
import splitties.views.dsl.constraintlayout.leftOfParent
import splitties.views.dsl.constraintlayout.leftToRightOf
import splitties.views.dsl.constraintlayout.rightOfParent
import splitties.views.dsl.constraintlayout.rightToLeftOf
import splitties.views.dsl.constraintlayout.topOfParent
import splitties.views.dsl.core.add
import kotlin.math.hypot

@SuppressLint("ViewConstructor")
/**
 * [filters]: what the bar under the list and the keys filters by ([RustBar.filterBar]), none without it; [filterBarHeight]
 * its height in px.
 */
class ExpandedCandidateLayout(
    context: Context,
    private val theme: Theme,
    bar: BarLook = SceneBar.of(context, theme),
    filters: Int = RustBar.FILTER_NONE,
    filterBarHeight: Int = 0,
) : ConstraintLayout(context) {

    class Keyboard(context: Context, theme: Theme) : BaseKeyboard(context, theme) {
        companion object {
            const val UpBtnLabel = "U"
            const val DownBtnLabel = "D"

            const val UP_KEY = "page-up"
            const val DOWN_KEY = "page-down"

            const val LAYOUT = "expanded-side"

            private val PAGES = mapOf(UP_KEY to KeyAction.LayoutSwitchAction(UpBtnLabel), DOWN_KEY to KeyAction.LayoutSwitchAction(DownBtnLabel))
        }

        private var upEnabled = true
        private var downEnabled = true

        /** The key faded and taking no touch where not. */
        fun showPages(up: Boolean, down: Boolean) {
            if (up == upEnabled && down == downEnabled) return
            upEnabled = up
            downEnabled = down
            canvas?.invalidateScene()
        }

        /** Set before it is shown: the page is made anew at each opening. */
        var underBackspaceOnTop = false

        override val sceneTable: SceneKeyDef.Table get() = Pages

        private object Pages : SceneKeyDef.Table {
            override fun action(name: String, node: KeyNode): KeyAction? = PAGES[name]
        }

        // laid on the panel's colour and its divider, not a keyboard's fill
        override val sceneDrawsBase: Boolean get() = false

        override fun sceneEnv(look: ThemeLook, layout: SceneLayout, width: Int, height: Int): Env {
            val texts = Texts().withReturn()
            val env = SceneEnvs.of(this, look, theme.isDark, width, height, Input(underBackspaceOnTop = underBackspaceOnTop), texts = texts, marks = keyMarks(layout))
            val disabled = listOfNotNull(UP_KEY.takeIf { !upEnabled }, DOWN_KEY.takeIf { !downEnabled })
            return if (disabled.isEmpty()) env else env.copy(states = disabled.associateWith { setOf(KeyState.Disabled) })
        }

        // last: the scene reads the keyboard's state
        init {
            drawKeysWithScene(LAYOUT)
        }
    }


    /**
     * Lone characters, then tones or strokes, the 调/笔 key between them where both are: what [tapped] names; [filters]
     * as [RustBar.filterBar] gives them.
     */
    class FilterBar(context: Context, theme: Theme, val filters: Int) : BaseKeyboard(context, theme) {
        companion object {
            const val LAYOUT = "expanded-bottom"

            private val SAID = mapOf(
                "a11y_filter_singles_off" to R.string.a11y_filter_singles_off,
                "a11y_filter_singles_on" to R.string.a11y_filter_singles_on,
                "a11y_filter_tones" to R.string.a11y_filter_tones,
                "a11y_filter_strokes" to R.string.a11y_filter_strokes,
                "a11y_filter_tone_1" to R.string.a11y_filter_tone_1,
                "a11y_filter_tone_2" to R.string.a11y_filter_tone_2,
                "a11y_filter_tone_3" to R.string.a11y_filter_tone_3,
                "a11y_filter_tone_4" to R.string.a11y_filter_tone_4,
                "a11y_filter_clear" to R.string.a11y_filter_clear,
                "a11y_key_stroke_h" to R.string.a11y_key_stroke_h,
                "a11y_key_stroke_s" to R.string.a11y_key_stroke_s,
                "a11y_key_stroke_p" to R.string.a11y_key_stroke_p,
                "a11y_key_stroke_n" to R.string.a11y_key_stroke_n,
                "a11y_key_stroke_z" to R.string.a11y_key_stroke_z,
            )
        }

        /** By the key's id: `singles`, `kind`, `clear`, `tone-1`…`tone-4`, `stroke-h`…`stroke-z`. */
        var tapped: (String) -> Unit = {}

        private val kinds = filters == RustBar.FILTER_TONES
        private var typing = false
        private var singles = false
        private var showsTones = kinds

        /** No key while nothing is [typing] (联想); [singles] lone characters only, [tones] beside the 调/笔 key. */
        fun show(typing: Boolean, singles: Boolean, tones: Boolean) {
            val t = tones && kinds
            if (typing == this.typing && singles == this.singles && t == showsTones) return
            this.typing = typing
            this.singles = singles
            showsTones = t
            canvas?.invalidateScene()
        }

        override val sceneTable: SceneKeyDef.Table = object : SceneKeyDef.Table {
            override fun action(name: String, node: KeyNode): KeyAction = KeyAction.LayoutSwitchAction(name)
        }

        override val sceneDrawsBase: Boolean get() = false

        override fun sceneString(name: String): String? = SAID[name]?.let(context::getString)

        override fun sceneEnv(look: ThemeLook, layout: SceneLayout, width: Int, height: Int): Env {
            val input = Input(
                composing = typing,
                filterKinds = kinds,
                filterStrokes = filters != RustBar.FILTER_SINGLES,
                filterTones = showsTones,
                filterSingles = singles,
            )
            return SceneEnvs.of(this, look, theme.isDark, width, height, input, texts = Texts(), marks = keyMarks(layout))
        }

        init {
            keyActionListener = KeyActionListener { action, _ -> (action as? KeyAction.LayoutSwitchAction)?.let { tapped(it.act.removePrefix("filter-")) } }
            drawKeysWithScene(LAYOUT)
        }
    }

    // inflated as splitties' recyclerView {} is, its scrollbars' style and all
    val recyclerView = (LayoutInflater.from(context).inflate(R.layout.expanded_list, null, false) as RecyclerView).apply {
        // disable item cross-fade animation
        itemAnimator = null
        isVerticalScrollBarEnabled = false
    }

    val embeddedKeyboard = Keyboard(context, theme)

    val filterBar: FilterBar? = if (filters == RustBar.FILTER_NONE) null else FilterBar(context, theme, filters)

    // filtered all away, the page stays for the bar or ⌫ to take the filter back: said so, not a blank page
    private val nothingLeft = TextView(context).apply {
        setText(R.string.expanded_nothing_left)
        setTextColor(theme.altKeyTextColor)
        gravity = Gravity.CENTER
        visibility = GONE
    }

    init {
        id = R.id.expanded_candidate_view

        val landscape = KeyboardArea.landscape(context)
        val keys = ThemeManager.shownLook(theme).keys
        val inset = dp(if (landscape) keys.gap.vLand else keys.gap.v)
        bar.panel?.let {
            backgroundColor = it.value
            bar.divider?.let { line ->
                embeddedKeyboard.background = singleSideBorderDrawable(dp(1), line.value, Gravity.LEFT, inset)
                filterBar?.background = singleSideBorderDrawable(dp(1), line.value, Gravity.TOP, inset)
            }
        }

        add(recyclerView, lParams {
            topOfParent()
            leftOfParent()
            rightToLeftOf(embeddedKeyboard)
            if (filterBar != null) bottomToTopOf(filterBar) else bottomOfParent()
        })
        add(embeddedKeyboard, lParams {
            matchConstraintPercentWidth = 0.15f
            topOfParent()
            leftToRightOf(recyclerView)
            rightOfParent()
            if (filterBar != null) bottomToTopOf(filterBar) else bottomOfParent()
        })
        filterBar?.let {
            add(it, lParams(height = filterBarHeight) {
                leftOfParent()
                rightOfParent()
                bottomOfParent()
            })
        }
        // over the list, where it is
        add(nothingLeft, lParams(matchConstraints, matchConstraints) {
            topOfParent()
            leftOfParent()
            rightToLeftOf(embeddedKeyboard)
            if (filterBar != null) bottomToTopOf(filterBar) else bottomOfParent()
        })
    }

    /**
     * The page split ([RustExpandedZones.split]): a finger down on its left part draws past [linePx] rather than scroll the
     * list, the line given to [drawn] as the bar's key of its filter; [tones] the page's 筛选方式 as shown.
     */
    class Zones(val linePx: Float, val tones: () -> Boolean, val drawn: (String) -> Unit)

    var zones: Zones? = null

    /** A finger on the left part: the list does not scroll under it (the window's layout manager asks). */
    var holdsList = false
        private set

    // a menu opened under the finger: it draws nothing till it lifts
    private var menu = false
    private var drawing = false
    private var path = FloatArray(PATH_START)
    private var count = 0
    private val trail = Path()
    private val trailPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = dp(TRAIL_DP).toFloat()
    }
    private val border = Paint().apply {
        strokeWidth = dp(1).toFloat()
        pathEffect = DashPathEffect(floatArrayOf(dp(4).toFloat(), dp(4).toFloat()), 0f)
    }
    private val drawColor = theme.accentKeyBackgroundColor
    private val toneColor = theme.keyTextColor
    private var mask: ExpandedZonesMask? = null

    private fun add(x: Float, y: Float) {
        if (count + 2 > path.size) path = path.copyOf(path.size * 2)
        path[count++] = x
        path[count++] = y
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) mask?.touched()
        return super.dispatchTouchEvent(ev)
    }

    override fun onInterceptTouchEvent(ev: MotionEvent): Boolean {
        val z = zones ?: return false
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                count = 0
                menu = false
                holdsList = ev.y < recyclerView.bottom && RustExpandedZones.draws(ev.x, width.toFloat())
                if (holdsList) {
                    add(ev.x, ev.y)
                    // a list still flinging takes the whole touch for its drag: stopped, the touch is the line's alone
                    if (recyclerView.scrollState != RecyclerView.SCROLL_STATE_IDLE) {
                        recyclerView.stopScroll()
                        return true
                    }
                }
            }
            MotionEvent.ACTION_MOVE -> if (holdsList && !menu) {
                add(ev.x, ev.y)
                if (hypot(ev.x - path[0], ev.y - path[1]) >= z.linePx) {
                    drawing = true
                    // the cell under it cancelled: no pick, no long press
                    return true
                }
            }
            MotionEvent.ACTION_POINTER_DOWN -> holdsList = false
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> holdsList = false
        }
        return false
    }

    // here once the line began, or from the down where no cell took it (the list's empty part)
    override fun onTouchEvent(ev: MotionEvent): Boolean {
        val z = zones
        if (z == null || !holdsList && !drawing) return super.onTouchEvent(ev)
        if (ev.actionMasked != MotionEvent.ACTION_DOWN) add(ev.x, ev.y)
        when (ev.actionMasked) {
            MotionEvent.ACTION_MOVE -> if (hypot(ev.x - path[0], ev.y - path[1]) >= z.linePx) drawing = true
            MotionEvent.ACTION_UP -> {
                if (drawing) RustExpandedZones.drawn(z.tones(), path, count)?.let(z.drawn)
                endLine()
            }
            MotionEvent.ACTION_CANCEL, MotionEvent.ACTION_POINTER_DOWN -> endLine()
        }
        invalidate()
        return true
    }

    /** The cell under the finger opened its menu: a drift before the lift is no line. */
    fun heldForMenu() {
        menu = true
    }

    private fun endLine() {
        drawing = false
        holdsList = false
        count = 0
    }

    override fun dispatchDraw(canvas: Canvas) {
        super.dispatchDraw(canvas)
        val z = zones ?: return
        val x = width * RustExpandedZones.times.share
        border.color = theme.dividerColor
        border.alpha = BORDER_ALPHA
        canvas.drawLine(x, 0f, x, recyclerView.bottom.toFloat(), border)
        if (!drawing || count < 4) return
        trail.rewind()
        trail.moveTo(path[0], path[1])
        for (k in 2 until count step 2) trail.lineTo(path[k], path[k + 1])
        trailPaint.color = if (z.tones()) toneColor else drawColor
        trailPaint.alpha = TRAIL_ALPHA
        canvas.drawPath(trail, trailPaint)
    }

    /** The mask over the list and the keys beside it; [gone] as [ExpandedZonesMask]'s. */
    fun showMask(colors: IntArray, tones: Boolean, animates: Boolean, gone: (Long) -> Unit) {
        val m = ExpandedZonesMask(context, colors, tones, animates) { after ->
            mask = null
            gone(after)
        }
        mask = m
        add(m, lParams(matchConstraints, matchConstraints) {
            topOfParent()
            leftOfParent()
            rightOfParent()
            if (filterBar != null) bottomToTopOf(filterBar) else bottomOfParent()
        })
        m.show()
    }

    fun resetPosition() {
        recyclerView.scrollToPosition(0)
    }

    fun showNothingLeft(shown: Boolean) {
        nothingLeft.visibility = if (shown) VISIBLE else GONE
    }

    private companion object {
        const val PATH_START = 64
        const val TRAIL_DP = 6
        const val TRAIL_ALPHA = 0xB0
        // a faint line where the two parts meet
        const val BORDER_ALPHA = 0x60
    }
}