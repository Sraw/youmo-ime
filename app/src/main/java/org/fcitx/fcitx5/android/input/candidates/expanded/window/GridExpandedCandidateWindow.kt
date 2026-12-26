/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.candidates.expanded.window

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.ShapeDrawable
import android.graphics.drawable.shapes.RectShape
import android.util.DisplayMetrics
import android.view.Gravity
import android.view.View
import android.view.accessibility.AccessibilityManager
import androidx.paging.Pager
import androidx.paging.PagingConfig
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.LinearSmoothScroller
import androidx.recyclerview.widget.RecyclerView
import androidx.transition.Slide
import androidx.transition.Transition
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.daemon.launchOnReady
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.engine.rs.RustExpandedZones
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.broadcast.PreeditEmptyStateComponent
import org.fcitx.fcitx5.android.input.broadcast.ReturnKeyDrawableComponent
import org.fcitx.fcitx5.android.input.candidates.CandidateViewHolder
import org.fcitx.fcitx5.android.input.candidates.LiveCandidates
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.candidates.expanded.CandidatesPagingSource
import org.fcitx.fcitx5.android.input.candidates.expanded.ExpandedCandidateLayout
import org.fcitx.fcitx5.android.input.candidates.expanded.GridPagingCandidateViewAdapter
import org.fcitx.fcitx5.android.input.candidates.expanded.SpanHelper
import org.fcitx.fcitx5.android.input.candidates.expanded.decoration.GridDecoration
import org.fcitx.fcitx5.android.input.candidates.horizontal.HorizontalCandidateComponent
import org.fcitx.fcitx5.android.input.dependency.fcitx
import org.fcitx.fcitx5.android.input.dependency.imeScope
import org.fcitx.fcitx5.android.input.dependency.inputMethodService
import org.fcitx.fcitx5.android.input.dependency.inputView
import org.fcitx.fcitx5.android.input.dependency.theme
import org.fcitx.fcitx5.android.input.keyboard.CommonKeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.fcitx.fcitx5.android.utils.interpolator
import org.fcitx.fcitx5.android.utils.motionSettings
import org.mechdancer.dependency.manager.must
import splitties.dimensions.dp
import kotlin.math.max
import kotlin.math.min

class GridExpandedCandidateWindow :
    InputWindow.SimpleInputWindow<GridExpandedCandidateWindow>(), InputBroadcastReceiver {

    companion object {
        private const val TONE = "tone-"
        private const val STROKE = "stroke-"

        /** More where the window is 横屏, a wide one upright too. */
        fun spanCount(context: Context): Int = RustBar.columns(KeyboardArea.landscape(context))
    }

    private val imeScope by manager.imeScope()
    private val theme by manager.theme()
    private val fcitx by manager.fcitx()
    private val inputView by manager.inputView()
    private val commonKeyActionListener: CommonKeyActionListener by manager.must()
    private val bar: KawaiiBarComponent by manager.must()
    private val horizontalCandidate: HorizontalCandidateComponent by manager.must()
    private val windowManager: InputWindowManager by manager.must()
    private val returnKeyDrawable: ReturnKeyDrawableComponent by manager.must()
    private val preeditEmptyState: PreeditEmptyStateComponent by manager.must()
    private val service by manager.inputMethodService()
    private val prefs = AppPrefs.getInstance()

    // 移除动画 does not scale RecyclerView's scroller, as it does an animator
    private val animates: Boolean get() = RustMotion.animates(motionSettings())

    private lateinit var candidateLayout: ExpandedCandidateLayout

    private val barLook by lazy { SceneBar.of(context, theme) }

    private val dividerDrawable by lazy {
        ShapeDrawable(RectShape()).apply {
            val intrinsicSize = max(1, context.dp(1))
            intrinsicWidth = intrinsicSize
            intrinsicHeight = intrinsicSize
            // none drawn: its room kept
            paint.color = barLook.divider?.value ?: Color.TRANSPARENT
        }
    }

    private fun newDivider() = GridDecoration(dividerDrawable)

    private fun firstFullyVisible() = layoutManager.findFirstCompletelyVisibleItemPosition()

    private fun lastFullyVisible() = layoutManager.findLastCompletelyVisibleItemPosition()

    override fun enterAnimation(lastWindow: InputWindow): Transition = Slide(Gravity.TOP).apply {
        duration = RustMotion.enter(Motion.Long, motionSettings())
        interpolator = Motion.Curve.Enter.interpolator
    }

    override fun exitAnimation(nextWindow: InputWindow): Transition = Slide(Gravity.TOP).apply {
        duration = RustMotion.exit(Motion.Long, motionSettings())
        interpolator = Motion.Curve.Exit.interpolator
    }

    override fun onCreateView(): View {
        adapter.bar = barLook
        val filters = RustBar.filterBar(fcitx.cached { inputMethodEntryCached }.uniqueName)
        val textSp = ThemeManager.prefs.candidateTextSize.getValue()
        val row = context.dp(RustBar.heightDp(textSp, ReadingStyle.OFF, barLook.heightPercent))
        candidateLayout = ExpandedCandidateLayout(context, theme, barLook, filters, RustBar.filterBarHeight(row)).apply {
            recyclerView.apply {
                adapter = this@GridExpandedCandidateWindow.adapter
                layoutManager = this@GridExpandedCandidateWindow.layoutManager
                addItemDecoration(newDivider())
                addOnScrollListener(object : RecyclerView.OnScrollListener() {
                    override fun onScrolled(recyclerView: RecyclerView, dx: Int, dy: Int) {
                        val count = this@GridExpandedCandidateWindow.layoutManager.itemCount
                        embeddedKeyboard.showPages(up = firstFullyVisible() > 0, down = lastFullyVisible() < count - 1)
                    }
                })
                LiveCandidates(this, inputView.live, fcitx, imeScope)
            }
            filterBar?.tapped = ::filterTapped
            zones = zonesOf(filters, row)
            // ⌫ where the keyboard it opens over has it: on top for 九键
            embeddedKeyboard.underBackspaceOnTop = (windowManager.getEssentialWindow(KeyboardWindow) as KeyboardWindow).backspaceOnTop()
        }
        showFilters()
        return candidateLayout
    }

    // split while strokes or tones filter what is typed and 笔画筛选 draws on the keys; a screen reader's finger explores
    private fun zonesOf(filters: Int, row: Int): ExpandedCandidateLayout.Zones? {
        val reader = context.getSystemService(AccessibilityManager::class.java)?.isTouchExplorationEnabled == true
        val drawn = prefs.keyboard.keyDrawing.getValue() == KeyDrawing.StrokeFilter
        if (!RustExpandedZones.split(filters, EngineState.filter.value.typing, drawn, reader)) return null
        val line = RustExpandedZones.linePx(prefs.keyboard.strokeLift.getValue().name, row.toFloat(), context.resources.displayMetrics.density)
        return ExpandedCandidateLayout.Zones(line, { filters == RustBar.FILTER_TONES || tonesShown }, ::filterTapped)
    }

    // the first time the page opens split: its two parts named, once more where touched away at once
    private fun showZonesHint() {
        val zones = candidateLayout.zones ?: return
        val seen = prefs.internal.expandedZonesHintSeen
        val stored = seen.getValue()
        if (!RustExpandedZones.hintDue(stored)) return
        seen.setValue(RustExpandedZones.hintShown(stored, -1))
        val under = barLook.panel?.value ?: theme.barColor
        val colors = RustExpandedZones.hintColors(theme.accentKeyBackgroundColor, theme.keyBackgroundColor, under) ?: return
        candidateLayout.showMask(colors, zones.tones(), animates) { after -> if (after >= 0) seen.setValue(RustExpandedZones.hintShown(stored, after)) }
    }

    private val tonesShown: Boolean get() = prefs.internal.expandedFilterKind.getValue() != AppPrefs.FILTER_STROKE

    private fun showFilters() {
        val f = EngineState.filter.value
        candidateLayout.filterBar?.show(f.typing, f.singles, tonesShown)
    }

    // each to the engine as a key of the host's own: the filter is the session's
    private fun filterTapped(id: String) {
        val code = when {
            // drawn as the engine answers: a tap it does not take changes nothing
            id == "singles" -> KeyAction.SymAction.singlesKey()
            id == "kind" -> {
                prefs.internal.expandedFilterKind.setValue(if (tonesShown) AppPrefs.FILTER_STROKE else AppPrefs.FILTER_TONE)
                null
            }
            id == "clear" -> Keyboard.FILTER_CLEAR
            id.startsWith(TONE) -> id.removePrefix(TONE).toIntOrNull()?.let { Keyboard.FILTER_TONES.elementAtOrNull(it - 1) }
            id.startsWith(STROKE) -> StrokeKeys.STROKES.indexOf(id.removePrefix(STROKE).singleOrNull() ?: ' ').takeIf { it >= 0 }
                ?.let { Keyboard.FILTER_STROKES.first + it }
            else -> null
        }
        showFilters()
        code ?: return
        commonKeyActionListener.listener.onKeyAction(KeyAction.SymAction(KeySym(UNICODE + code)), KeyActionListener.Source.Keyboard)
    }

    private val keyActionListener = KeyActionListener { it, source ->
        if (it is KeyAction.LayoutSwitchAction) {
            when (it.act) {
                ExpandedCandidateLayout.Keyboard.UpBtnLabel -> prevPage()
                ExpandedCandidateLayout.Keyboard.DownBtnLabel -> nextPage()
            }
        } else {
            commonKeyActionListener.listener.onKeyAction(it, source)
        }
    }

    val adapter by lazy {
        object : GridPagingCandidateViewAdapter(theme) {
            override fun onBindViewHolder(holder: CandidateViewHolder, position: Int) {
                super.onBindViewHolder(holder, position)
                bindCandidateUiViewHolder(holder)
            }

            override fun onViewRecycled(holder: CandidateViewHolder) {
                recycleCandidateViewHolder(holder)
                super.onViewRecycled(holder)
            }
        }
    }

    val layoutManager by lazy {
        object : GridLayoutManager(context, spanCount(context)) {
            // a finger on the split page's left draws
            override fun canScrollVertically() = !(::candidateLayout.isInitialized && candidateLayout.holdsList) && super.canScrollVertically()
        }.apply {
            spanSizeLookup = SpanHelper(adapter, this)
        }
    }

    private var offsetJob: Job? = null
    private var filterJob: Job? = null

    private val candidatesPager by lazy {
        Pager(
            config = PagingConfig(
                pageSize = 48,
                enablePlaceholders = false
            ),
            pagingSourceFactory = {
                CandidatesPagingSource(
                    fcitx,
                    total = horizontalCandidate.adapter.total,
                    offset = adapter.offset,
                    marks = inputView.service.markOffers.words,
                )
            }
        )
    }
    private var candidatesSubmitJob: Job? = null

    private fun prevPage() = smoothScrollTo(max(firstFullyVisible() - 1, 0), LinearSmoothScroller.SNAP_TO_END)

    private fun nextPage() {
        val count = layoutManager.itemCount
        // the first page not loaded yet (Down is enabled till then): -1 would throw
        if (count == 0) return
        smoothScrollTo(min(lastFullyVisible() + 1, count - 1), LinearSmoothScroller.SNAP_TO_START)
    }

    private fun smoothScrollTo(position: Int, snap: Int) {
        layoutManager.startSmoothScroll(object : LinearSmoothScroller(context) {
            override fun getVerticalSnapPreference() = snap
            override fun calculateSpeedPerPixel(dm: DisplayMetrics?) =
                if (!animates) Float.MIN_VALUE else super.calculateSpeedPerPixel(dm)
        }.apply { targetPosition = position })
    }

    override fun onAttached() {
        bar.expandButton.attached()
        candidateLayout.embeddedKeyboard.also {
            it.onReturnDrawableUpdate(returnKeyDrawable.appearance)
            it.keyActionListener = keyActionListener
        }
        offsetJob = imeScope.launch {
            horizontalCandidate.expandedCandidateOffset.collect {
                // filtered all away, pinyin typed still: the page stays, its bar or ⌫ takes the filter back
                if (it <= 0 && (preeditEmptyState.isEmpty || candidateLayout.filterBar == null)) {
                    windowManager.attachWindow(KeyboardWindow)
                } else {
                    candidateLayout.showNothingLeft(it <= 0)
                    candidateLayout.resetPosition()
                    adapter.lead = horizontalCandidate.adapter.lead
                    adapter.refreshWithOffset(max(it, 0))
                }
            }
        }
        candidatesSubmitJob = imeScope.launch {
            candidatesPager.flow.collectLatest {
                adapter.submitData(it)
            }
        }
        filterJob = imeScope.launch { EngineState.filter.collect { showFilters() } }
        showZonesHint()
    }

    fun bindCandidateUiViewHolder(holder: CandidateViewHolder) {
        holder.itemView.setOnClickListener {
            if (!inputView.service.markOffers.pick(holder.idx)) fcitx.launchOnReady(holder.pick())
        }
        holder.itemView.setOnLongClickListener {
            candidateLayout.heldForMenu()
            inputView.showCandidateActionMenu(holder.idx, holder.candidate.text, holder.ui.root)
            true
        }
    }

    fun recycleCandidateViewHolder(holder: CandidateViewHolder) {
        holder.itemView.setOnClickListener(null)
        holder.itemView.setOnLongClickListener(null)
    }

    override fun onDetached() {
        bar.expandButton.detached(empty = horizontalCandidate.adapter.total == adapter.offset)
        candidatesSubmitJob?.cancel()
        offsetJob?.cancel()
        filterJob?.cancel()
        candidateLayout.embeddedKeyboard.keyActionListener = null
    }

    override fun onPreeditEmptyStateUpdate(empty: Boolean) {
        if (empty) {
            windowManager.attachWindow(KeyboardWindow)
        }
    }

}