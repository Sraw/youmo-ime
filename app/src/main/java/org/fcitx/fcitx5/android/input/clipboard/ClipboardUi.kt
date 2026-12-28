/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.content.Context
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.text.Layout
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.Space
import android.widget.TextView
import android.widget.ViewAnimator
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.isVisible
import androidx.recyclerview.widget.RecyclerView
import androidx.transition.Fade
import androidx.transition.TransitionManager
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustClipFolders
import org.fcitx.fcitx5.android.engine.rs.RustClipboardPages
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.keyboard.canvas.ScenePanels
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.input.theme.ThemeColors
import org.fcitx.fcitx5.android.utils.motionSettings
import org.fcitx.fcitx5.android.utils.rippleDrawable
import splitties.dimensions.dp
import splitties.views.backgroundColor
import splitties.views.dsl.coordinatorlayout.coordinatorLayout
import splitties.views.dsl.coordinatorlayout.defaultLParams
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.view
import splitties.views.dsl.core.wrapContent
import splitties.views.dsl.recyclerview.recyclerView
import splitties.views.setPaddingDp
import timber.log.Timber
import kotlin.math.ceil

class ClipboardUi(override val ctx: Context, private val theme: Theme, filterActs: ClipboardFilterUi.Acts? = null) : Ui {

    private fun list() = recyclerView {
        addItemDecoration(SpacesItemDecoration(dp(CARD_GAP_DP)))
    }

    val recentList = list()

    val favoritesList = list()

    val enableUi = ClipboardInstructionUi.Enable(ctx, theme)

    val emptyUi = ClipboardInstructionUi.Empty(ctx, theme)

    val favoritesEmptyUi = ClipboardInstructionUi.Empty(ctx, theme, favorites = true)

    val filter = ClipboardFilterUi(ctx, theme, ScenePanels.clipboard(ctx, theme), filterActs)

    val viewAnimator = view(::ViewAnimator) {
        for (v in listOf(recentList, favoritesList, emptyUi.root, favoritesEmptyUi.root, enableUi.root)) {
            add(v, lParams(matchParent, matchParent))
        }
    }

    override val root = coordinatorLayout {
        ThemeColors.panel(ThemeManager.shownLook(theme).palette, ThemeManager.shownLook(theme).keys)?.let { backgroundColor = it }
        add(viewAnimator, defaultLParams(matchParent, matchParent))
        add(filter, defaultLParams(matchParent, wrapContent))
        addOnLayoutChangeListener { _, _, top, _, bottom, _, oldTop, _, oldBottom ->
            if (bottom - top != oldBottom - oldTop) post(::placeFilter)
        }
    }

    init {
        for (list in listOf(recentList, favoritesList)) {
            list.clipToPadding = false
            list.addOnScrollListener(object : RecyclerView.OnScrollListener() {
                override fun onScrolled(recyclerView: RecyclerView, dx: Int, dy: Int) = moveFilter()
            })
        }
    }

    private var filterStays = true

    /** The cards begin under the row; in a panel too low for it and a card it goes up with them. */
    private fun placeFilter() {
        val height = root.height / ctx.resources.displayMetrics.density
        // what the font adds to the row the cards lack
        val more = (filter.rowHeight / ctx.resources.displayMetrics.density) - RustClipboardPages.filterRow(height).height
        filterStays = RustClipboardPages.filterRow(height - more).stays
        val room = if (filter.isVisible) filter.rowHeight else 0
        for (list in listOf(recentList, favoritesList)) {
            val atTop = !list.canScrollVertically(-1)
            (list.layoutParams as ViewGroup.MarginLayoutParams).topMargin = if (filterStays) room else 0
            list.setPadding(0, if (filterStays) 0 else room, 0, 0)
            list.requestLayout()
            if (atTop) list.scrollToPosition(0)
        }
        // its hint too, under the folders of an empty 收藏
        (favoritesEmptyUi.root.layoutParams as ViewGroup.MarginLayoutParams).topMargin = room
        favoritesEmptyUi.root.requestLayout()
        moveFilter()
    }

    private fun moveFilter() {
        val list = viewAnimator.getChildAt(viewAnimator.displayedChild) as? RecyclerView
        val first = list?.findViewHolderForAdapterPosition(0)?.itemView
        filter.translationY = when {
            // over a hint it has nothing to go up with
            filterStays || list?.canScrollVertically(-1) != true -> 0f
            first == null -> -filter.height.toFloat()
            else -> (first.top - ctx.dp(CARD_GAP_DP) - list.paddingTop).toFloat().coerceIn(-filter.height.toFloat(), 0f)
        }
    }

    /** None of [chips]: no row. */
    fun showFilter(chips: List<RustClipFolders.Chip>, chosen: ClipFilter) {
        val was = filter.isVisible
        filter.show(chips, chosen)
        if (was != filter.isVisible) placeFilter() else moveFilter()
    }

    // the emoji panel's category tabs' colours
    private val look = ScenePanels.picker(ctx, theme, side = false)

    private val tabRole = ctx.getString(R.string.a11y_tab)

    private fun tab(label: Int) = textView {
        setText(label)
        textSize = 16f
        typeface = Typeface.DEFAULT_BOLD
        gravity = Gravity.CENTER
        maxLines = 1
        ellipsize = TextUtils.TruncateAt.END
        maxWidth = dp(120)
        setPaddingDp(TAB_PADDING_DP, 0, TAB_PADDING_DP, 0)
        ViewCompat.setAccessibilityDelegate(this, object : AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.roleDescription = tabRole
            }
        })
    }

    val recentTab = tab(R.string.clipboard_recent)

    val favoritesTab = tab(R.string.clipboard_favorites)

    private val plain = rippleDrawable(theme.keyPressHighlightColor)

    val deleteAllButton = ToolButton(ctx, R.drawable.ic_baseline_delete_sweep_24, theme).apply {
        contentDescription = ctx.getString(R.string.delete_all_recent_description)
        fitIcon()
    }

    val searchButton = ToolButton(ctx, BarIcons.CLIPBOARD_SEARCH, theme).apply {
        contentDescription = ctx.getString(R.string.clipboard_search)
        fitIcon()
    }

    val lockButton = ToolButton(ctx, BarIcons.LOCK_OPEN, theme).apply {
        fitIcon()
    }

    val enterButton = ToolButton(ctx, R.drawable.ic_baseline_keyboard_return_24, theme).apply {
        contentDescription = ctx.getString(R.string.clipboard_new_line)
        fitIcon()
        visibility = View.GONE
    }

    // the tabs' side padding in px: set only when it changes, so a measure asks for no layout of its own
    private var tabPad = ctx.dp(TAB_PADDING_DP)

    // a narrow bar (one-handed, English labels) takes what it lacks from the tabs' sides, not the lock's place
    val extension = object : LinearLayout(ctx) {
        override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
            super.onMeasure(widthMeasureSpec, heightMeasureSpec)
            if (MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED) return
            val tabs = listOf(recentTab, favoritesTab)
            // the ⏎ comes and goes with the lock: counted wherever it may, the tabs keep their padding when it does
            val others = (0 until childCount).map(::getChildAt)
                .filter { (it.visibility != GONE || (it === enterButton && enterRoom)) && it !== recentTab && it !== favoritesTab && (it.layoutParams as LayoutParams).weight == 0f }
                .sumOf { if (it === enterButton) (it.layoutParams as LayoutParams).width else it.measuredWidth }
            val words = tabs.map { ceil(Layout.getDesiredWidth(it.text, it.paint)).toInt() }
            // a tab at its maxWidth stays that wide at any padding: only the others' sides give room
            fun width(pad: Int) = others + tabs.indices.sumOf { minOf(words[it] + 2 * pad, tabs[it].maxWidth) }
            val room = MeasureSpec.getSize(widthMeasureSpec)
            val tight = dp(TIGHT_TAB_PADDING_DP)
            val pad = (dp(TAB_PADDING_DP) downTo tight).firstOrNull { width(it) <= room } ?: tight
            if (pad == tabPad) return
            tabPad = pad
            for (tab in tabs) tab.setPadding(pad, 0, pad, 0)
            super.onMeasure(widthMeasureSpec, heightMeasureSpec)
        }
    }.apply {
        val height = dp(KawaiiBarComponent.heightDp(ctx))
        val width = dp(KawaiiBarComponent.buttonWidthDp(ctx))
        add(recentTab, lParams(wrapContent, height))
        add(favoritesTab, lParams(wrapContent, height))
        add(Space(ctx), lParams(0, height) { weight = 1f })
        // in the room the space leaves: the buttons after it keep their places
        add(enterButton, lParams(width, height))
        add(searchButton, lParams(width, height))
        add(deleteAllButton, lParams(width, height))
        add(lockButton, lParams(width, height))
    }

    /** Room for the ⏎ where it may come ([enterRoom]): a field of one line keeps the tabs' padding. */
    private var enterRoom = false

    /** As the symbol panel's lock: an open lock while a paste goes back to the keys, read as what a tap does. */
    fun showLock(shown: Boolean, locked: Boolean, enter: Boolean, enterRoom: Boolean = enter) {
        if (this.enterRoom != enterRoom) {
            this.enterRoom = enterRoom
            extension.requestLayout()
        }
        enterButton.visibility = if (enter) View.VISIBLE else View.GONE
        lockButton.visibility = if (shown) View.VISIBLE else View.GONE
        lockButton.setIcon(if (locked) BarIcons.LOCK else BarIcons.LOCK_OPEN)
        lockButton.contentDescription = ctx.getString(if (locked) R.string.clipboard_unlock else R.string.clipboard_lock)
    }

    /** None till first opened. */
    var search: ClipboardSearchUi? = null
        private set

    fun openSearch(onMade: (ClipboardSearchUi) -> Unit): ClipboardSearchUi = search ?: run {
        val look = ScenePanels.clipboard(ctx, theme)
        ClipboardSearchUi(ctx, theme, look, ScenePanels.clipboardRadius(ctx, look)).also {
            it.visibility = View.GONE
            with(root) { add(it, defaultLParams(matchParent, matchParent)) }
            search = it
            onMade(it)
        }
    }

    fun select(page: ClipboardPage) {
        for ((tab, active) in listOf(recentTab to (page == ClipboardPage.Recent), favoritesTab to (page == ClipboardPage.Favorites))) {
            (tab as TextView).setTextColor((if (active) look.selected else look.categories).color.value)
            tab.isSelected = active
            tab.background = look.selected.fill?.takeIf { active }?.let { ColorDrawable(it.value) } ?: plain.constantState?.newDrawable()?.mutate()
        }
    }

    /** [searching]: the search over the lists, which clears nothing. */
    fun show(page: ClipboardPage, shows: ClipboardShows, searching: Boolean = false) {
        Timber.d("Switch clipboard to $page $shows")
        val child = when (shows) {
            ClipboardShows.List -> if (page == ClipboardPage.Recent) 0 else 1
            ClipboardShows.Empty -> if (page == ClipboardPage.Recent) 2 else 3
            ClipboardShows.EnableListening -> 4
        }
        // none to clear on the favourites': they go one by one
        val clears = if (!searching && page == ClipboardPage.Recent && shows == ClipboardShows.List) View.VISIBLE else View.INVISIBLE
        // told at each page a list reads
        if (viewAnimator.displayedChild == child && deleteAllButton.visibility == clears) return
        val motion = motionSettings()
        if (RustMotion.animates(motion)) {
            val fade = Fade().apply {
                duration = RustMotion.enter(Motion.Medium, motion)
                // a card recycled meanwhile would be faded out in the overlay, its parent then: added again by the list, a crash
                for (list in listOf(recentList, favoritesList)) excludeChildren(list, true)
            }
            TransitionManager.beginDelayedTransition(root, fade)
        }
        viewAnimator.displayedChild = child
        deleteAllButton.visibility = clears
    }

    private companion object {
        const val CARD_GAP_DP = 4
        const val TAB_PADDING_DP = 10
        const val TIGHT_TAB_PADDING_DP = 4
    }
}
