/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import androidx.core.graphics.ColorUtils
import androidx.core.view.isVisible
import androidx.paging.Pager
import androidx.paging.PagingConfig
import androidx.paging.PagingDataAdapter
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CandidateWord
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
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.textView
import splitties.views.dsl.core.wrapContent
import splitties.views.dsl.recyclerview.recyclerView
import splitties.views.setPaddingDp

/** 快速输入's phrases one to a row in place of the keys, as the clipboard's panel lists its entries; a tap commits one. */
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

    private class Row(val ui: ClipboardEntryUi) : RecyclerView.ViewHolder(ui.root) {
        var index = -1
        var candidate = CandidateWord.Empty
    }

    private val look by lazy { ScenePanels.clipboard(context, theme) }

    private val adapter by lazy {
        object : PagingDataAdapter<CandidateWord, Row>(SAME) {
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
                val word = getItem(position) ?: CandidateWord.Empty
                holder.index = position
                holder.candidate = word
                holder.ui.textView.text = row(word, holder.ui.textView.currentTextColor)
                holder.ui.root.contentDescription = word.textWithComment()
            }
        }
    }

    // the note (or the keyword) a small line above: two phrases of one keyword told apart, as in the bar
    private fun row(word: CandidateWord, color: Int): CharSequence {
        if (word.comment.isBlank()) return word.text
        return SpannableStringBuilder().apply {
            append(word.comment, RelativeSizeSpan(0.8f), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            setSpan(ForegroundColorSpan(ColorUtils.setAlphaComponent(color, 0xA0)), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            append('\n')
            append(word.text)
        }
    }

    private val pager by lazy {
        Pager(PagingConfig(pageSize = 48, enablePlaceholders = false)) { CandidatesPagingSource(fcitx, total, offset = 0) }
    }

    private var submitJob: Job? = null

    private val list by lazy {
        context.recyclerView {
            layoutManager = LinearLayoutManager(context)
            addItemDecoration(SpacesItemDecoration(dp(4)))
            adapter = this@QuickPhraseListWindow.adapter
        }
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
        add(list, lParams(matchParent, matchParent))
        add(empty, lParams(matchParent, wrapContent) { gravity = Gravity.CENTER })
    }

    private fun showEmpty() {
        empty.isVisible = total <= 0
    }

    override fun onAttached() {
        total = horizontalCandidate.adapter.total
        showEmpty()
        submitJob = imeScope.launch { pager.flow.collectLatest { adapter.submitData(it) } }
    }

    override fun onDetached() {
        submitJob?.cancel()
    }

    override fun onCandidateUpdate(data: HostEvent.Candidates) {
        total = data.total
        showEmpty()
        adapter.refresh()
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
        // rebound each time, its index kept up to date
        val SAME = object : DiffUtil.ItemCallback<CandidateWord>() {
            override fun areItemsTheSame(oldItem: CandidateWord, newItem: CandidateWord) = false
            override fun areContentsTheSame(oldItem: CandidateWord, newItem: CandidateWord) = false
        }
    }
}
