/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.text.SpannableStringBuilder
import android.text.TextUtils
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.graphics.ColorUtils
import androidx.core.view.isVisible
import androidx.paging.Pager
import androidx.paging.PagingConfig
import androidx.paging.PagingDataAdapter
import androidx.paging.PagingSource
import androidx.paging.PagingState
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.daemon.launchOnReady
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustQuickList
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.broadcast.InputBroadcastReceiver
import org.fcitx.fcitx5.android.input.candidates.expanded.CandidatesPagingSource
import org.fcitx.fcitx5.android.input.candidates.horizontal.HorizontalCandidateComponent
import org.fcitx.fcitx5.android.input.clipboard.ClipboardEntryUi
import org.fcitx.fcitx5.android.input.clipboard.SpacesItemDecoration
import org.fcitx.fcitx5.android.input.dependency.fcitx
import org.fcitx.fcitx5.android.input.dependency.imeScope
import org.fcitx.fcitx5.android.input.dependency.inputView
import org.fcitx.fcitx5.android.input.dependency.theme
import org.fcitx.fcitx5.android.input.keyboard.KeyboardWindow
import org.fcitx.fcitx5.android.input.keyboard.canvas.ScenePanels
import org.fcitx.fcitx5.android.input.theme.ThemeColors
import org.fcitx.fcitx5.android.input.wm.InputWindow
import org.fcitx.fcitx5.android.input.wm.InputWindowManager
import org.mechdancer.dependency.manager.must
import splitties.dimensions.dp
import splitties.views.backgroundColor
import splitties.views.dsl.core.add
import splitties.views.dsl.core.frameLayout
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.view
import splitties.views.dsl.core.wrapContent
import splitties.views.dsl.recyclerview.recyclerView
import splitties.views.setPaddingDp

/**
 * 快速输入's phrases one to a row in place of the keys, as the clipboard's panel lists its entries; a tap commits one.
 * Where they are in more than one folder, a row of tabs over them shows one folder's at a time (全部 all of them), as
 * the host tells them.
 */
class QuickPhraseListWindow : InputWindow.ExtendedInputWindow<QuickPhraseListWindow>(), InputBroadcastReceiver {

    private val theme by manager.theme()
    private val fcitx by manager.fcitx()
    private val imeScope by manager.imeScope()
    private val inputView by manager.inputView()
    private val windowManager: InputWindowManager by manager.must()
    private val horizontalCandidate: HorizontalCandidateComponent by manager.must()

    // the host's count, read anew at each refresh: the list opens before 快速输入's candidates come
    private var total = 0

    private var quick = true
    private var typedEmpty = true

    // the host's, read anew with the candidates; null: 全部, else the folder chosen while it has any
    private var folders = emptyList<String>()
    private var folder: String? = null
    private var rows: List<Int>? = null

    private class Row(val ui: ClipboardEntryUi) : RecyclerView.ViewHolder(ui.root), LiveCandidates.Cell {
        var index = -1
        var candidate = CandidateWord.Empty

        override val at get() = index
        override val word get() = candidate

        override fun current(word: CandidateWord) {
            candidate = word
            ui.textView.text = row(word, ui.textView.currentTextColor)
            ui.root.contentDescription = word.textWithComment()
        }
    }

    private val look by lazy { ScenePanels.clipboard(context, theme) }

    private val adapter by lazy {
        object : PagingDataAdapter<Pair<Int, CandidateWord>, Row>(SAME) {
            override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) =
                Row(ClipboardEntryUi(parent.context, theme, look, ScenePanels.clipboardRadius(context, look))).apply {
                    // a list's default is as wide as its content, which is the card's own width: none
                    ui.root.layoutParams = RecyclerView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
                    ui.root.setOnClickListener {
                        val (at, text) = index to candidate.text
                        if (at >= 0) fcitx.launchOnReady { it.select(at, text) }
                    }
                    ui.root.setOnLongClickListener {
                        if (index >= 0) inputView.showCandidateActionMenu(index, candidate.text, ui.root)
                        true
                    }
                }

            override fun onBindViewHolder(holder: Row, position: Int) {
                val (index, word) = getItem(position) ?: (-1 to CandidateWord.Empty)
                holder.index = index
                holder.current(word)
            }
        }
    }

    private val pager by lazy {
        Pager(PagingConfig(pageSize = 48, enablePlaceholders = false)) { Source(rows, total) }
    }

    // each candidate with its place in the whole list, which a tap and a long press go by: of [rows] alone where given
    private inner class Source(private val rows: List<Int>?, private val total: Int) : PagingSource<Int, Pair<Int, CandidateWord>>() {
        override suspend fun load(params: LoadParams<Int>): LoadResult<Int, Pair<Int, CandidateWord>> {
            val start = params.key ?: 0
            val size = params.loadSize
            val words = fcitx.runOnReady {
                rows?.drop(start)?.take(size)?.let { wordsAt(it) }
                    ?: getCandidates(start, size).mapIndexed { i, w -> start + i to w }
            }
            val next = if (rows == null) CandidatesPagingSource.nextKey(start, words.size, size, total) else (start + size).takeIf { it < rows.size }
            return LoadResult.Page(words, null, next)
        }

        // a run of rows asked at once: each call waits on the host's thread
        private suspend fun HostApi.wordsAt(rows: List<Int>): List<Pair<Int, CandidateWord>> = buildList {
            var from = 0
            while (from < rows.size) {
                var to = from + 1
                while (to < rows.size && rows[to] == rows[to - 1] + 1) to++
                getCandidates(rows[from], to - from).forEachIndexed { i, word -> add(rows[from] + i to word) }
                from = to
            }
        }

        override fun getRefreshKey(state: PagingState<Int, Pair<Int, CandidateWord>>) = null
    }

    // the clipboard's tabs' colours, the emoji panel's
    private val tabLook by lazy { ScenePanels.picker(context, theme, side = false) }

    private val tabs by lazy { context.horizontalLayout { setPaddingDp(4, 0, 4, 0) } }

    private val tabRow by lazy {
        context.view(::HorizontalScrollView) {
            isHorizontalScrollBarEnabled = false
            add(tabs, lParams(wrapContent, matchParent))
            visibility = View.GONE
        }
    }

    private fun tab(name: String, of: String?) = context.textView {
        text = name
        textSize = 15f
        gravity = Gravity.CENTER
        maxLines = 1
        ellipsize = TextUtils.TruncateAt.END
        maxWidth = dp(140)
        setPaddingDp(12, 0, 12, 0)
        tag = of ?: ALL
        setOnClickListener { choose(of) }
    }

    private fun showTabs(now: List<String>) {
        if (now != folders) {
            folders = now
            tabs.removeAllViews()
            for (f in listOf<String?>(null) + now) {
                val name = when (f) {
                    null -> context.getString(R.string.quick_phrase_all)
                    "" -> context.getString(R.string.quick_phrase_unfiled)
                    else -> f
                }
                tabs.addView(tab(name, f), LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT))
            }
            tabRow.isVisible = now.isNotEmpty()
        }
        for (i in 0 until tabs.childCount) {
            val t = tabs.getChildAt(i) as TextView
            val on = t.tag == (folder ?: ALL)
            t.setTextColor((if (on) tabLook.selected else tabLook.categories).color.value)
            t.typeface = if (on) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
            t.background = tabLook.selected.fill?.takeIf { on }?.let { ColorDrawable(it.value) }
            t.isSelected = on
        }
    }

    private fun choose(of: String?) {
        if (of == folder) return
        folder = of
        reload(toTop = true)
    }

    private var reloadJob: Job? = null

    // the folders and the chosen one's rows asked again, then the list
    private fun reload(toTop: Boolean = false) {
        reloadJob?.cancel()
        reloadJob = imeScope.launch {
            val wanted = folder
            val (now, chosenRows) = fcitx.runOnReady {
                val now = quickListFolders()
                quickListShown(wanted?.takeIf { it in now })
                now to wanted?.takeIf { it in now }?.let { quickListRows(it) }
            }
            folder = wanted?.takeIf { it in now }
            rows = chosenRows
            showTabs(now)
            // not read before the first answer, which would read it again
            if (submitJob == null) submitJob = imeScope.launch { pager.flow.collectLatest { adapter.submitData(it) } } else adapter.refresh()
            if (toTop) list.scrollToPosition(0)
        }
    }

    private var submitJob: Job? = null

    private val list by lazy {
        context.recyclerView {
            layoutManager = LinearLayoutManager(context)
            addItemDecoration(SpacesItemDecoration(dp(4)))
            adapter = this@QuickPhraseListWindow.adapter
        }.also { LiveCandidates(it, inputView.live, fcitx, imeScope) }
    }

    private val empty by lazy {
        context.textView {
            setText(R.string.host_quick_phrase_hint)
            gravity = Gravity.CENTER
            textSize = 15f
            setTextColor(look.color.value)
            setPaddingDp(16, 16, 16, 16)
        }
    }

    override fun onCreateView(): View = context.frameLayout {
        ThemeColors.panel(ThemeManager.shownLook(theme).palette, ThemeManager.shownLook(theme).keys)?.let { backgroundColor = it }
        add(
            verticalLayout {
                add(tabRow, lParams(matchParent, dp(TAB_ROW_DP)))
                add(list, lParams(matchParent, 0) { weight = 1f })
            },
            lParams(matchParent, matchParent),
        )
        add(empty, lParams(matchParent, wrapContent) { gravity = Gravity.CENTER })
    }

    private fun showEmpty() {
        empty.isVisible = total <= 0
    }

    override fun onAttached() {
        total = horizontalCandidate.adapter.total
        showEmpty()
        // each time opened on 全部
        folder = null
        rows = null
        reload()
    }

    override fun onDetached() {
        submitJob?.cancel()
        submitJob = null
        forgetFolder()
    }

    // the view replaced while the list is up: its windows are never detached
    override fun onFinishInput() {
        if (windowManager.isAttached(this)) forgetFolder()
    }

    // the bar's ＋添加 adds to no folder. Not in imeScope, which ends with the view
    private fun forgetFolder() {
        reloadJob?.cancel()
        fcitx.launchOnReady { it.quickListShown(null) }
    }

    override fun onCandidateUpdate(data: HostEvent.Candidates) {
        total = data.total
        showEmpty()
        reload()
    }

    override fun onInputPanelUpdate(data: HostEvent.InputPanel) {
        quick = data.quickPhrase
        backToKeys()
    }

    override fun onPreeditEmptyStateUpdate(empty: Boolean) {
        typedEmpty = empty
        backToKeys()
    }

    private fun backToKeys() {
        if (windowManager.isAttached(this) && RustQuickList.closes(quick, typedEmpty)) windowManager.attachWindow(KeyboardWindow)
    }

    override val title: String by lazy { context.getString(R.string.quick_phrases) }

    private companion object {
        const val TAB_ROW_DP = 40

        // a tab's tag for 全部: a folder's own is its name, "" 未分类's
        const val ALL = "\u0000"

        // rebound each time, its index kept up to date
        val SAME = object : DiffUtil.ItemCallback<Pair<Int, CandidateWord>>() {
            override fun areItemsTheSame(oldItem: Pair<Int, CandidateWord>, newItem: Pair<Int, CandidateWord>) = false
            override fun areContentsTheSame(oldItem: Pair<Int, CandidateWord>, newItem: Pair<Int, CandidateWord>) = false
        }
    }
}

// the note (or the keyword) a small line above: two phrases of one keyword told apart, as in the bar
private fun row(word: CandidateWord, color: Int): CharSequence {
    if (word.comment.isBlank()) return word.shown
    return SpannableStringBuilder().apply {
        append(word.comment, RelativeSizeSpan(0.8f), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        setSpan(ForegroundColorSpan(ColorUtils.setAlphaComponent(color, 0xA0)), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        append('\n')
        append(word.shown)
    }
}
