/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustMarkOffers
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy.Display
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent

/**
 * [RustMarkOffers] on the candidate bar, drawn as 联想 are. The engine knows nothing of them: no key picks one, and its own
 * candidates end them. [show]: the bar's candidates changed; [put]: a pick in place of the mark typed, [typed]
 * again once in.
 */
class MarkOffers(private val show: () -> Unit, private val put: (text: String, replacing: String, marks: Map<String, String>) -> Unit) {
    private val offers = RustMarkOffers()

    private var marks: Map<String, String> = emptyMap()

    var words: List<CandidateWord> = emptyList()
        private set

    /** The key typed [mark], in the field by now; [punctuation] as its keyboard had it. */
    fun typed(mark: String, punctuation: Map<String, String>) {
        marks = punctuation
        offers.typed(mark, AppPrefs.getInstance().internal.keyLists.getValue(), punctuation)
        words = offers.shown().map { CandidateWord("", it, "") }
        show()
    }

    /** False: none are offered, and the engine's is picked. */
    fun pick(index: Int): Boolean {
        if (words.isEmpty()) return false
        val picked = offers.pick(index) ?: return true
        put(picked.text, picked.replacing, marks)
        return true
    }

    /** Something else was pressed or written, or the cursor moved. False: none were offered. */
    fun end(): Boolean {
        if (words.isEmpty()) return false
        words = emptyList()
        offers.end()
        show()
        return true
    }

    /** What the bar shows for the engine's [told]. */
    fun over(told: HostEvent.Candidates): HostEvent.Candidates {
        if (words.isEmpty()) return told
        if (told.candidates.isEmpty()) return HostEvent.Candidates(words.size, words, predicting = true, lead = -1)
        words = emptyList()
        offers.end()
        return told
    }
}

/** A sum's result, the cursor still at its end [at], or what was just copied is on the bar. */
internal fun KawaiiBarComponent.suggests(at: Int): Boolean {
    // a sum typed on past goes before its report
    onSelectionUpdate(at, at)
    return idleUi.currentState == Display.Calculation || idleUi.currentState == Display.Clipboard
}
