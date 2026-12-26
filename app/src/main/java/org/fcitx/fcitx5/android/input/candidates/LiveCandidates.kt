/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.view.View
import android.view.ViewTreeObserver
import androidx.core.view.children
import androidx.recyclerview.widget.RecyclerView
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.input.LiveVariables

/**
 * The candidates of variables in sight in [list]: as one's value changes its cell alone says the new one, in the room it
 * has. The host is asked for it, whose texts are not all as the variables say them (a rewritten or a cut one).
 */
class LiveCandidates(
    private val list: RecyclerView,
    private val live: LiveVariables,
    private val fcitx: HostConnection,
    private val scope: CoroutineScope,
) : RecyclerView.OnScrollListener(), View.OnAttachStateChangeListener, ViewTreeObserver.OnGlobalLayoutListener {
    /** A list's holder of a candidate. */
    interface Cell {
        /** As the host counts it; -1 for none. */
        val at: Int
        val word: CandidateWord

        /** [word], its [CandidateWord.now] another. */
        fun current(word: CandidateWord)
    }

    // while [list] is in a window: each opening of one makes another list
    private var source: LiveVariables.Source? = null

    // the cells of variables, by place, and what they are of
    private var seen = emptyList<Pair<Int, CandidateWord>>()
    private var asking: Job? = null

    init {
        list.addOnAttachStateChangeListener(this)
        list.addOnScrollListener(this)
        if (list.isAttachedToWindow) onViewAttachedToWindow(list)
    }

    override fun onViewAttachedToWindow(v: View) {
        source = live.source(::ask)
        list.viewTreeObserver.addOnGlobalLayoutListener(this)
    }

    override fun onViewDetachedFromWindow(v: View) {
        list.viewTreeObserver.removeOnGlobalLayoutListener(this)
        // the list still says attached and shown here
        source?.close()
        source = null
        seen = emptyList()
        asking?.cancel()
    }

    override fun onScrolled(recyclerView: RecyclerView, dx: Int, dy: Int) = look()

    // after every layout, of which a new list or the list shown and hidden is one
    override fun onGlobalLayout() = look()

    private fun cells(): List<Cell> = if (!list.isShown || !list.isAttachedToWindow) emptyList() else {
        list.children.mapNotNull { v -> (list.getChildViewHolder(v) as? Cell)?.takeIf { it.at >= 0 && it.word.now != null } }.toList()
    }

    private fun look() {
        val source = source ?: return
        val now = cells().map { it.at to it.word }
        if (now == seen) return
        val more = !seen.containsAll(now)
        seen = now
        source.show(now.mapNotNull { (_, word) -> word.now?.template })
        // read some time before it came in sight
        if (more) ask()
    }

    private fun ask() {
        val asked = seen
        asking?.cancel()
        if (asked.isEmpty()) return
        asking = scope.launch {
            val said = fcitx.runOnReady { asked.map { (at, _) -> candidateNow(at) } }
            val cells = cells().associateBy { it.at }
            asked.forEachIndexed { i, (at, word) ->
                val cell = cells[at]?.takeIf { it.word == word } ?: return@forEachIndexed
                val text = said[i]?.takeIf { it != word.shown } ?: return@forEachIndexed
                live.quietly { cell.current(word.copy(now = word.now?.copy(text = text))) }
            }
            seen = cells().map { it.at to it.word }
        }
    }
}
