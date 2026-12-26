/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2024-2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.candidates

import androidx.recyclerview.widget.RecyclerView
import kotlinx.coroutines.CoroutineScope
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.HostApi

class CandidateViewHolder(val ui: CandidateItemUi) : RecyclerView.ViewHolder(ui.root), LiveCandidates.Cell {
    var idx = -1
        private set

    var candidate: CandidateWord = CandidateWord.Empty
        private set

    private var lit = false

    // let go of: what it still draws is no candidate's, whatever it is bound to next
    private var cleared = false

    fun update(newIndex: Int, newCandidate: CandidateWord, lit: Boolean = newIndex == 0) {
        // a holder bound again at another index draws again where that changes its look, not only its candidate
        // the bar's first is never cut: moving onto it or off it draws again
        val moved = this.lit != lit || (idx == 0) != (newIndex == 0) || ui.bar.labelStyle != null && idx != newIndex
        idx = newIndex
        this.lit = lit
        val another = cleared || candidate != newCandidate
        if (another || moved || ui.resized()) {
            cleared = false
            candidate = newCandidate
            ui.updateCandidate(newCandidate, newIndex, lit)
        }
    }

    override val at get() = idx

    override val word get() = candidate

    override fun current(word: CandidateWord) {
        candidate = word
        ui.current(word, idx, lit)
    }

    /** Its text is left as it is: nobody sees it, and laying out an empty one is work for nothing. */
    fun clear() {
        idx = -1
        candidate = CandidateWord.Empty
        cleared = true
    }

    /** Read on the tap, as the holder may be bound to another candidate before the job runs. */
    fun pick(): suspend CoroutineScope.(HostApi) -> Unit {
        val index = idx
        val text = candidate.text
        return { it.select(index, text) }
    }

    companion object {
        /**
         * Holders a row of candidates keeps spare: every key changes all of them, and the new ones are taken before the
         * old are given back. With RecyclerView's 5 the rest were made anew at each key.
         */
        const val SPARE = 24
    }
}
