/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar.ui

import android.content.Context
import android.content.res.ColorStateList
import android.transition.Slide
import android.transition.TransitionManager
import android.transition.TransitionSet
import android.annotation.SuppressLint
import android.util.SparseArray
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.animation.AlphaAnimation
import android.view.animation.AnimationSet
import android.view.animation.TranslateAnimation
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ViewAnimator
import androidx.constraintlayout.widget.ConstraintLayout
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.input.bar.BarIconDrawables
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy.Display
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ui.idle.ButtonsBarUi
import org.fcitx.fcitx5.android.input.bar.ui.idle.CalculationUi
import org.fcitx.fcitx5.android.input.bar.ui.idle.ClipboardSuggestionUi
import org.fcitx.fcitx5.android.input.bar.ui.idle.InlineSuggestionsUi
import org.fcitx.fcitx5.android.input.bar.ui.idle.NumberRow
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.keyboard.CommonKeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.canvas.PackIcons
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.input.popup.PopupComponent
import org.fcitx.fcitx5.android.utils.interpolator
import org.fcitx.fcitx5.android.utils.motionSettings
import splitties.dimensions.dp
import splitties.views.dsl.constraintlayout.after
import splitties.views.dsl.constraintlayout.before
import splitties.views.dsl.constraintlayout.centerVertically
import splitties.views.dsl.constraintlayout.endOfParent
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.matchConstraints
import splitties.views.dsl.constraintlayout.startOfParent
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.frameLayout
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.wrapContent
import splitties.views.imageResource
import timber.log.Timber
import java.util.EnumMap

class IdleUi(
    override val ctx: Context,
    private val theme: Theme,
    private val popup: PopupComponent,
    private val commonKeyActionListener: CommonKeyActionListener
) : Ui {

    var currentState = Display.Empty
        private set

    /** No suggestion nor the numbers in its place. */
    val bare: Boolean get() = currentState == Display.Empty || currentState == Display.Toolbar

    var onStateChanged: (() -> Unit)? = null

    private val translateDirection by lazy {
        if (ctx.resources.configuration.layoutDirection == View.LAYOUT_DIRECTION_LTR) 1f else -1f
    }

    private val packIcons = PackIcons.of(theme)

    // a theme's icon of either state has each state drawn as its own, none turned. As drawn, not as named: a
    // file that failed is the app's ⌄. Asked each time: a file not read yet counts as drawn
    private val menuTurns get() = BarIcons.menuStates.none { BarIconDrawables.drawsOwn(packIcons, it) }

    private val menuOpen get() = currentState == Display.Toolbar

    private fun menuRotation(open: Boolean): Float = when {
        BarIconDrawables.drawsOwn(packIcons, BarIcons.menu(open)) -> 0f
        open -> 90f * translateDirection
        else -> -90f * translateDirection
    }

    // worked out once for the bar's every button
    private val toolbar = SceneBar.of(ctx, theme).toolbar

    private var menuDrawnOpen = menuOpen

    // ⋯ (ToolbarConfig.Slots.moreOnly)
    private var menuDrawnMore = false

    /** Nothing to open: the menu key is ⋯, a tap opening its panel, or with ⋯ hidden there is none. */
    val moreOnly: Boolean get() = slots?.moreOnly == true

    /** The bar arranged or as wide as it is now has something to open, or no longer. */
    var onMoreOnlyChanged: (() -> Unit)? = null

    /** Whether the menu key is drawn as ⋯. */
    var onMenuKeyMore: ((Boolean) -> Unit)? = null

    /** Whether the empty bar has room for the address suggestions. */
    var onAddressRoom: ((Boolean) -> Unit)? = null

    /** Over the whole bar, both sides' buttons too: the first slot is the arrow back, and the right's last stays (idle_bar.rs covers). */
    val covered: Boolean get() = currentState == Display.Clipboard || currentState == Display.InlineSuggestion ||
        currentState == Display.Calculation || currentState == Display.Addresses

    val menuButton = ToolButton(ctx, BarIcons.menu(menuOpen), theme, toolbar).apply {
        backgroundMaxPx = ctx.dp(KawaiiBarComponent.heightDp(ctx))
        iconRotation = menuRotation(menuOpen)
        fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
    }

    init {
        // updateState keeps this current, but is not called for the initial state; without
        // this the button starts out unlabelled
        updateMenuButtonContentDescription()
        followMenuIcons()
    }

    // one that failed once read is turned for the state drawn now, not left upright till the next. A read pending
    // at a forget is followed anew; one in already is not told (PackIcons.forget tells the waiting alone)
    private fun followMenuIcons() {
        val px = ctx.dp(KawaiiBarComponent.ICON_DP)
        val side = BarIconDrawables.decodeSide(ctx, px)
        for (state in BarIcons.menuStates) packIcons.file(state.name)?.let { packIcons.icon(it, px, px, ::menuIconRead, side, side) }
    }

    private fun menuIconRead() {
        if (!menuDrawnMore) menuButton.iconRotation = menuRotation(menuDrawnOpen)
        followMenuIcons()
    }

    /** A button is made the first time it is placed or asked for, not with the bar: few open the toolbar. */
    var onButtonMade: ((ToolbarButton, ToolButton) -> Unit)? = null

    private val made = EnumMap<ToolbarButton, ToolButton>(ToolbarButton::class.java)

    fun button(button: ToolbarButton): ToolButton = made[button] ?: makeButton(button)

    /** One never made is nowhere on screen. */
    fun madeButton(button: ToolbarButton): ToolButton? = made[button]

    val madeButtons: Map<ToolbarButton, ToolButton> get() = made

    private fun makeButton(button: ToolbarButton): ToolButton {
        val looks = ToolbarButtonLooks.of(button)
        val view = ToolButton(ctx, looks.icon, theme, toolbar).apply {
            backgroundMaxPx = ctx.dp(KawaiiBarComponent.heightDp(ctx))
            contentDescription = ctx.getString(looks.label)
            fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
        }
        made[button] = view
        view.available = button !in arranged?.unavailable.orEmpty()
        // a long press on the comma was all there was, and nobody finds that. Opens the emoji or kaomoji, whichever was last
        if (button == ToolbarButton.Emoji) view.setOnClickListener {
            commonKeyActionListener.listener.onKeyAction(KeyAction.PickerSwitchAction(), KeyActionListener.Source.Keyboard)
        }
        onButtonMade?.invoke(button, view)
        return view
    }

    /** Pinned at either side, or on the toolbar while it is out. */
    fun onScreen(button: ToolbarButton): Boolean = made[button]?.parent.let {
        it === pinnedBar || it === leftBar || (it != null && currentState == Display.Toolbar)
    }

    private val pinnedBar = horizontalLayout()

    // after the menu key, or in its place where it is taken off
    private val leftBar = horizontalLayout()

    private var arranged: ToolbarConfig.Layout? = null

    // 按钮均匀排开, with no menu key: at rest the buttons stand over the whole bar
    private var even = false

    // the left ones, then the right ones, where they stand so now; else none
    private var spots = emptyList<ToolbarConfig.Spot>()

    private var slots: ToolbarConfig.Slots? = null

    // null while it holds an older arrangement's or none
    private var toolbarShown: List<ToolbarButton>? = null

    /** In ⋯'s panel. */
    val overflow: List<ToolbarButton> get() = slots?.overflow.orEmpty()

    private fun showToolbar() {
        val shown = slots?.toolbar ?: return
        if (shown == toolbarShown) return
        toolbarShown = shown
        buttonsUi.show(shown.map(::button))
    }

    /** The same ones but for which are greyed only greyed anew. */
    fun arrange(layout: ToolbarConfig.Layout, evenly: Boolean = false) {
        if (evenly != even) {
            even = evenly
            sizeCells()
        }
        if (layout == arranged) return
        val placed = arranged?.let { it.toolbar == layout.toolbar && it.pinned == layout.pinned && it.left == layout.left && it.menu == layout.menu && it.arranged == layout.arranged } == true
        arranged = layout
        made.forEach { (button, view) -> view.available = button !in layout.unavailable }
        if (placed) return
        // one made way for what covers the bar may go to the toolbar
        made.values.forEach {
            (it.parent as? ViewGroup)?.removeView(it)
            it.visibility = View.VISIBLE
        }
        // made and put on it as it is first opened
        toolbarShown = null
        val buttonWidth = ctx.dp(KawaiiBarComponent.buttonWidthDp(ctx))
        layout.pinned.forEach { pinnedBar.addView(button(it), LinearLayout.LayoutParams(buttonWidth, LinearLayout.LayoutParams.MATCH_PARENT)) }
        layout.left.forEach { leftBar.addView(button(it), LinearLayout.LayoutParams(buttonWidth, LinearLayout.LayoutParams.MATCH_PARENT)) }
        sizeCells()
    }

    // a pet in the bar's ends: how far in from the bar's edge it reaches, the menu key or the right's last button's slot among it
    private var petStartPx = 0
    private var petEndPx = 0

    /** The middle's slots that are the pet's. */
    var reserved = 0
        private set

    /** A slot's width, the menu key's and each of the right's; 0 till the bar is arranged. */
    val cellPx: Int get() = slots?.cellPx ?: 0

    /**
     * A pet in the bar reaching [startPx] in from its start edge or [endPx] from its end: the menu key and the right's last
     * button stay, the middle gives it whole slots, and all are narrower where it has too few.
     */
    fun petRoom(startPx: Int, endPx: Int) {
        if (startPx == petStartPx && endPx == petEndPx) return
        petStartPx = startPx
        petEndPx = endPx
        sizeCells()
    }

    // slots of one width: nothing moves nor changes width as the toolbar opens or shuts, nor as 中/英 switch;
    // narrower where the bar is narrow, every one at the right kept. An icon too big for its slot shrinks
    private fun sizeCells() {
        val layout = arranged ?: return
        val preferred = ctx.dp(KawaiiBarComponent.buttonWidthDp(ctx))
        val wasMoreOnly = moreOnly
        val s = slotsWithPet(layout, preferred)
        val cell = s.cellPx
        val start = cells(petStartPx - cell, cell) * cell
        val end = cells(petEndPx - cell, cell) * cell
        slots = s
        showDigits(s.digits)
        showMenuKey()
        onAddressRoom?.invoke(currentState == Display.Addresses || s.addresses && !even)
        buttonsUi.cellPx = cell
        (listOf<View>(menuButton) + (0 until pinnedBar.childCount).map(pinnedBar::getChildAt) + (0 until leftBar.childCount).map(leftBar::getChildAt)).forEach {
            if (it.layoutParams.width != cell) {
                it.layoutParams.width = cell
                it.requestLayout()
            }
        }
        spread(cell, end)
        val last = pinnedBar.childCount - 1
        val sides = (0 until last).map(pinnedBar::getChildAt) + (0 until leftBar.childCount).map(leftBar::getChildAt)
        sides.forEach { it.visibility = if (covered) View.GONE else View.VISIBLE }
        // none pinned to make way: the middle ends short of the end slot and the pet, as the numbers do
        val middleEnd = if (last < 0 && end > 0) cell + end else 0
        listOf(animator, workUi).forEach { margin(it, start, middleEnd) }
        margin(pinnedBar, if (spots.isEmpty()) start else 0)
        margin(numberRow, if (start > 0) cell + start else 0, if (end > 0) cell + end else 0)
        if (currentState == Display.Toolbar) showToolbar()
        val icon = minOf(ctx.dp(KawaiiBarComponent.ICON_DP), cell - ctx.dp(ICON_MARGIN_DP)).coerceAtLeast(1)
        (listOf(menuButton) + made.values).forEach { it.fixIconSize(icon) }
        if (moreOnly != wasMoreOnly) onMoreOnlyChanged?.invoke()
    }

    // each stands off the one before it: evenly, or the right's last alone off a pet of [end] at the bar's end
    private fun spread(cell: Int, end: Int) {
        val (left, right) = leftBar.childCount to pinnedBar.childCount
        // what is said of the dictionaries stands in the middle
        val spreads = even && currentState == Display.Empty && workShown == null && root.width > 0
        spots = if (spreads) RustBarRules.spread(root.width, cell, left, right, petStartPx, petEndPx) else emptyList()
        for (i in 0 until left) margin(leftBar.getChildAt(i), gapBefore(i, cell))
        for (i in 0 until right) {
            val before = when {
                spots.isEmpty() -> if (i == right - 1) end else 0
                i == 0 -> 0
                else -> gapBefore(left + i, cell)
            }
            margin(pinnedBar.getChildAt(i), before)
        }
    }

    // after the left's, where nothing of theirs moves for it
    private fun showDigits(on: Boolean) {
        val there = madeButton(ToolbarButton.NumberRow)?.parent === leftBar
        if (on == there) return
        val digits = button(ToolbarButton.NumberRow)
        (digits.parent as? ViewGroup)?.removeView(digits)
        toolbarShown = null
        digits.visibility = View.VISIBLE
        if (on) leftBar.addView(digits, LinearLayout.LayoutParams(ctx.dp(KawaiiBarComponent.buttonWidthDp(ctx)), LinearLayout.LayoutParams.MATCH_PARENT))
    }

    // the right's first stands off the left's last by the two layouts' own ends
    private fun gapBefore(i: Int, cell: Int) = if (i == 0 || spots.isEmpty()) 0 else spots[i].at - spots[i - 1].at - cell

    // narrower slots for the pet's may make it as many more
    private fun slotsWithPet(layout: ToolbarConfig.Layout, preferred: Int): ToolbarConfig.Slots {
        reserved = 0
        while (true) {
            val s = RustBarRules.slots(layout, root.width, preferred, reserved)
            val needed = cells(petStartPx - s.cellPx, s.cellPx) + cells(petEndPx - s.cellPx, s.cellPx)
            if (needed <= reserved || reserved >= MOST_PET_CELLS) return s
            reserved = needed
        }
    }

    private fun cells(px: Int, cell: Int) = if (px <= 0 || cell <= 0) 0 else (px + cell - 1) / cell

    private fun margin(v: View, start: Int, end: Int = 0) {
        val lp = v.layoutParams as? ViewGroup.MarginLayoutParams ?: return
        if (lp.marginStart == start && lp.marginEnd == end) return
        lp.marginStart = start
        lp.marginEnd = end
        // set anew, not requestLayout: a start margin changed in place is never turned into a left one again
        v.layoutParams = lp
    }

    // the address suggestions, when there are
    val emptyBar = FrameLayout(ctx)

    val buttonsUi = ButtonsBarUi(ctx, theme)

    val clipboardUi = ClipboardSuggestionUi(ctx, theme)

    val calculationUi = CalculationUi(ctx, theme)

    // made anew with the keys for the settings they read (InputView.remakeKeyboards)
    var numberRow = newNumberRow()
        private set

    private fun newNumberRow() = NumberRow(ctx, theme).apply {
        visibility = View.GONE
        onCollapseListener = numberRowCollapsed
    }

    /** Kept for the one made anew. */
    var numberRowCollapsed: (() -> Unit)? = null
        set(value) {
            field = value
            numberRow.onCollapseListener = value
        }

    fun remakeNumberRow() {
        val old = numberRow
        val at = root.indexOfChild(old)
        numberRow = newNumberRow().apply {
            visibility = old.visibility
            if (currentState == Display.NumberRow) {
                keyActionListener = commonKeyActionListener.listener
                popupActionListener = popup.listener
            }
        }
        old.keyActionListener = null
        old.popupActionListener = null
        root.removeView(old)
        root.addView(numberRow, at, old.layoutParams)
    }

    val inlineSuggestionsBar = InlineSuggestionsUi(ctx)

    /** A swipe across the empty bar or the open toolbar ([swipesHere]): the menu key's tap, so the toolbar opens with that key taken off. */
    var onSwipedAcross: (() -> Unit)? = null

    // an address suggestion's strip scrolls sideways itself
    private val swipesHere get() = currentState == Display.Toolbar ||
        currentState == Display.Empty && (0 until emptyBar.childCount).none { emptyBar.getChildAt(it).visibility == View.VISIBLE }

    private fun across(x: Float, y: Float) =
        RustBarRules.swipedAcross(x, y, cellPx.toFloat().coerceAtLeast(ctx.dp(SWIPE_DP).toFloat()))

    private val animator = object : ViewAnimator(ctx) {
        private var downX = 0f
        private var downY = 0f

        // no swipe once a second finger is down: with the first lifted, the other would be measured from where it began
        private var alone = false

        private fun across(e: MotionEvent) = alone && across(e.x - downX, e.y - downY)

        override fun dispatchTouchEvent(e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = e.x
                    downY = e.y
                    alone = true
                }
                MotionEvent.ACTION_POINTER_DOWN -> alone = false
            }
            return super.dispatchTouchEvent(e)
        }

        // taken from a button it began on once it is a swipe across: the button gets a cancel, no tap
        override fun onInterceptTouchEvent(e: MotionEvent) =
            onSwipedAcross != null && swipesHere && e.actionMasked == MotionEvent.ACTION_MOVE && across(e)

        @SuppressLint("ClickableViewAccessibility")
        override fun onTouchEvent(e: MotionEvent): Boolean {
            if (onSwipedAcross == null || !swipesHere) return false
            if (e.actionMasked == MotionEvent.ACTION_UP && across(e)) onSwipedAcross?.invoke()
            return true
        }
    }.apply {
        add(emptyBar, lParams(matchParent, matchParent))
        add(buttonsUi.root, lParams(matchParent, matchParent))
        add(clipboardUi.root, lParams(matchParent, matchParent))
        add(inlineSuggestionsBar.root, lParams(matchParent, matchParent))
        add(calculationUi.root, lParams(matchParent, matchParent))
    }

    private val workText = textView {
        isSingleLine = true
        textSize = 14f
        setTextColor(theme.altKeyTextColor)
        gravity = Gravity.CENTER
    }

    private val workBar = ProgressBar(ctx, null, android.R.attr.progressBarStyleHorizontal).apply {
        max = 100
        progressTintList = ColorStateList.valueOf(theme.accentKeyBackgroundColor)
    }

    // a long job the keyboard waits on without stopping typing (the dictionaries' format upgraded)
    private val workUi = frameLayout {
        visibility = View.GONE
        add(workText, lParams(matchParent, matchParent))
        add(workBar, lParams(matchParent, dp(WORK_BAR_DP)) { gravity = Gravity.BOTTOM })
    }

    private var workShown: String? = null

    /** Said only while the bar is empty: the toolbar, a clipboard or autofill suggestion keep their place. */
    fun showWork(text: String?, percent: Int) {
        val shows = (text == null) != (workShown == null)
        workShown = text
        workBar.progress = percent
        if (shows) sizeCells()
        layOutWork()
    }

    private fun layOutWork() {
        val text = workShown
        val alone = text != null && currentState == Display.Empty
        workUi.visibility = if (text == null) View.GONE else View.VISIBLE
        workText.visibility = if (alone) View.VISIBLE else View.INVISIBLE
        animator.visibility = if (alone) View.INVISIBLE else View.VISIBLE
        if (text != null) workText.text = text
    }

    // animation may have been turned off or on since
    private val inAnimation by lazy {
        AnimationSet(true).apply {
            interpolator = Motion.Curve.Enter.interpolator
            addAnimation(AlphaAnimation(0f, 1f))
            // 2 stands for Animation.RELATIVE_TO_PARENT
            addAnimation(TranslateAnimation(2, -0.3f * translateDirection, 2, 0f, 0, 0f, 0, 0f))
        }
    }

    private val outAnimation by lazy {
        AnimationSet(true).apply {
            interpolator = Motion.Curve.Exit.interpolator
            addAnimation(AlphaAnimation(1f, 0f))
            addAnimation(TranslateAnimation(2, 0f, 2, -0.3f * translateDirection, 0, 0f, 0, 0f))
        }
    }

    /**
     * On the evenly spaced bar a touch between two buttons is the nearer's, slid onto it, and a swipe across may begin on
     * any of them, there being no empty middle; but not on 收起 itself, whose swipe is its own, nor on ← / →, which move the
     * cursor. With a second finger down there is none.
     */
    private inner class Body : ConstraintLayout(ctx) {
        // by its id, how far each finger is slid
        private val slides = SparseArray<Float>()
        private var slid = 0f
        private var downX = 0f
        private var downY = 0f
        private var swipes = false

        override fun dispatchTouchEvent(e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> began(e)
                MotionEvent.ACTION_POINTER_DOWN -> {
                    slides.put(e.getPointerId(e.actionIndex), slide(e.getX(e.actionIndex)))
                    // once the first lifts, the other would be measured from where the first began
                    swipes = false
                }
            }
            if (e.pointerCount > 1) return slidApart(e).run { super.dispatchTouchEvent(this).also { recycle() } }
            val by = slides[e.getPointerId(0)] ?: 0f
            e.offsetLocation(by, 0f)
            return super.dispatchTouchEvent(e).also { e.offsetLocation(-by, 0f) }
        }

        private fun slidApart(e: MotionEvent): MotionEvent {
            val fingers = Array(e.pointerCount) { i -> MotionEvent.PointerProperties().also { e.getPointerProperties(i, it) } }
            val places = Array(e.pointerCount) { i ->
                MotionEvent.PointerCoords().also { e.getPointerCoords(i, it); it.x += slides[fingers[i].id] ?: 0f }
            }
            return MotionEvent.obtain(
                e.downTime, e.eventTime, e.action, e.pointerCount, fingers, places, e.metaState, e.buttonState,
                e.xPrecision, e.yPrecision, e.deviceId, e.edgeFlags, e.source, e.flags,
            )
        }

        private fun began(e: MotionEvent) {
            downX = e.x
            downY = e.y
            slid = slide(e.x)
            slides.clear()
            slides.put(e.getPointerId(0), slid)
            val button = spotAt(e.x).takeIf { it >= 0 }?.let {
                (if (it < leftBar.childCount) leftBar.getChildAt(it) else pinnedBar.getChildAt(it - leftBar.childCount)) as ToolButton
            }
            // an arrow held is stepping
            swipes = onSwipedAcross != null && button != null && !button.repeatEnabled && (slid != 0f || !button.swipeEnabled)
        }

        private fun fromStart(x: Float) = if (layoutDirection == LAYOUT_DIRECTION_RTL) width - x else x

        private fun spotAt(x: Float) = fromStart(x).let { at -> spots.indexOfFirst { at >= it.from && at < it.to } }

        // onto the button it is nearest
        private fun slide(x: Float): Float {
            val at = spots.getOrNull(spotAt(x))?.at?.toFloat() ?: return 0f
            val by = fromStart(x).let { it.coerceIn(at, at + cellPx - 1) - it }
            return if (layoutDirection == LAYOUT_DIRECTION_RTL) -by else by
        }

        private fun across(e: MotionEvent) = across(e.x - slid - downX, e.y - downY)

        override fun onInterceptTouchEvent(e: MotionEvent) = swipes && e.actionMasked == MotionEvent.ACTION_MOVE && across(e)

        @SuppressLint("ClickableViewAccessibility")
        override fun onTouchEvent(e: MotionEvent): Boolean {
            if (swipes && e.actionMasked == MotionEvent.ACTION_UP && across(e)) onSwipedAcross?.invoke()
            return swipes
        }
    }

    private val idleBody = Body().apply {
        // at a small 候选字号 still 40 dp wide, a finger's target
        val buttonWidth = dp(KawaiiBarComponent.buttonWidthDp(ctx))
        add(menuButton, lParams(buttonWidth, matchParent) {
            startOfParent()
            centerVertically()
        })
        // never over the menu key, however many there are
        add(leftBar, lParams(wrapContent, matchParent) {
            after(menuButton)
            centerVertically()
        })
        add(pinnedBar, lParams(wrapContent, matchParent) {
            after(leftBar)
            endOfParent()
            horizontalBias = 1f
            constrainedWidth = true
            centerVertically()
        })
        add(animator, lParams(matchConstraints, matchParent) {
            after(leftBar)
            before(pinnedBar)
            centerVertically()
        })
        add(workUi, lParams(matchConstraints, matchParent) {
            after(leftBar)
            before(pinnedBar)
            centerVertically()
        })
    }

    override val root = frameLayout {
        add(idleBody, lParams(matchParent, matchParent))
        add(numberRow, lParams(matchParent, matchParent))
        addOnLayoutChangeListener { _, left, _, right, _, oldLeft, _, oldRight, _ ->
            if (right - left != oldRight - oldLeft) post { sizeCells() }
        }
    }

    private fun showMenuKey() {
        menuButton.visibility = if (covered || slots?.menu != false) View.VISIBLE else View.GONE
        val more = moreOnly && !covered
        if (more == menuDrawnMore) return
        menuDrawnMore = more
        onMenuKeyMore?.invoke(more)
        menuButton.apply {
            iconAnimate().cancel()
            iconAlpha = 1f
            if (more) {
                setIcon(BarIcons.MORE)
                iconRotation = 0f
            } else {
                menuDrawnOpen = menuOpen
                setIcon(BarIcons.menu(menuOpen))
                iconRotation = menuRotation(menuOpen)
            }
        }
        updateMenuButtonContentDescription()
    }

    private fun updateMenuButtonContentDescription() {
        menuButton.contentDescription = when {
            menuDrawnMore -> ctx.getString(R.string.toolbar_more)
            covered && moreOnly -> ctx.getString(R.string.toolbar_back)
            currentState == Display.Toolbar -> ctx.getString(R.string.hide_toolbar)
            else -> ctx.getString(R.string.expand_toolbar)
        }
    }

    private fun updateMenuButtonIcon(instant: Boolean = false) {
        if (menuDrawnMore) return
        val open = menuOpen
        if (!menuTurns) return crossfadeMenuButton(open, instant)
        val targetRotation = menuRotation(open)
        menuButton.apply {
            if (targetRotation == iconRotation) return
            iconAnimate().cancel()
            val ms = if (instant) 0L else RustMotion.enter(Motion.Medium, motionSettings())
            if (ms > 0L) {
                iconAnimate().setDuration(ms).setInterpolator(Motion.Curve.Move.interpolator).rotation(targetRotation)
            } else {
                iconRotation = targetRotation
            }
        }
    }

    // at once with 禁用动画
    private fun crossfadeMenuButton(open: Boolean, instant: Boolean) {
        if (open == menuDrawnOpen) return
        menuDrawnOpen = open
        menuButton.apply {
            iconAnimate().cancel()
            val show = {
                setIcon(BarIcons.menu(open))
                iconRotation = menuRotation(open)
            }
            val ms = if (instant) 0L else RustMotion.enter(Motion.Long, motionSettings())
            if (ms > 0L) {
                iconAnimate().setDuration(ms / 2).alpha(0f).withEndAction {
                    show()
                    iconAnimate().setDuration(ms / 2).alpha(1f)
                }
            } else {
                show()
                iconAlpha = 1f
            }
        }
    }

    private fun clearAnimation() {
        animator.inAnimation = null
        animator.outAnimation = null
    }

    private fun setAnimation(motion: Motion.Settings) {
        animator.inAnimation = inAnimation.apply { duration = RustMotion.enter(Motion.Medium, motion) }
        animator.outAnimation = outAnimation.apply { duration = RustMotion.exit(Motion.Medium, motion) }
    }

    private fun enableSlideTransition(inTarget: View, outTarget: View, inGravity: Int, outGravity: Int, motion: Motion.Settings) {
        val slideIn = Slide(inGravity).apply {
            duration = RustMotion.enter(Motion.Medium, motion)
            interpolator = Motion.Curve.Enter.interpolator
        }
        val slideOut = Slide(outGravity).apply {
            duration = RustMotion.exit(Motion.Medium, motion)
            interpolator = Motion.Curve.Exit.interpolator
        }
        slideIn.addTarget(inTarget)
        slideOut.addTarget(outTarget)
        val set = TransitionSet().apply {
            ordering = TransitionSet.ORDERING_TOGETHER
            addTransition(slideIn)
            addTransition(slideOut)
        }
        TransitionManager.beginDelayedTransition(root, set)
    }

    private fun skipsAnimation(state: Display, fromUser: Boolean, motion: Motion.Settings) =
        !fromUser || !RustMotion.animates(motion) || state.isUnanimated() || currentState.isUnanimated()

    private fun Display.isUnanimated() = this == Display.InlineSuggestion || this == Display.NumberRow

    fun updateState(state: Display, fromUser: Boolean = false) {
        Timber.d("Switch idle ui to $state")
        val motion = motionSettings()
        if (skipsAnimation(state, fromUser, motion)) {
            clearAnimation()
        } else {
            setAnimation(motion)
        }
        when (state) {
            Display.Empty, Display.Addresses -> animator.displayedChild = 0
            Display.Toolbar -> {
                showToolbar()
                animator.displayedChild = 1
            }
            Display.Clipboard -> animator.displayedChild = 2
            Display.NumberRow -> {}
            Display.InlineSuggestion -> animator.displayedChild = 3
            Display.Calculation -> animator.displayedChild = 4
        }
        if (state == Display.NumberRow) {
            numberRow.keyActionListener = commonKeyActionListener.listener
            numberRow.popupActionListener = popup.listener
            if (fromUser && RustMotion.animates(motion)) {
                enableSlideTransition(numberRow, idleBody, Gravity.END, Gravity.START, motion)
            }
            numberRow.visibility = View.VISIBLE
            idleBody.visibility = View.GONE
        } else if (currentState == Display.NumberRow) {
            if (fromUser && RustMotion.animates(motion)) {
                enableSlideTransition(idleBody, numberRow, Gravity.START, Gravity.END, motion)
            }
            idleBody.visibility = View.VISIBLE
            numberRow.visibility = View.GONE
            numberRow.keyActionListener = null
            numberRow.popupActionListener = null
            popup.dismissAll()
        }
        currentState = state
        sizeCells()
        layOutWork()
        updateMenuButtonContentDescription()
        updateMenuButtonIcon(instant = !fromUser)
        onStateChanged?.invoke()
    }

    companion object {
        private const val WORK_BAR_DP = 2

        // more than any pet is wide
        private const val MOST_PET_CELLS = 8

        // a swipe across the bar at least this, or a slot's width where that is more
        private const val SWIPE_DP = 40

        // a cell narrower than the icon and this shrinks the icon
        private const val ICON_MARGIN_DP = 6
    }
}
