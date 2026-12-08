/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.learning

import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningMenu
import org.fcitx.fcitx5.android.engine.learn.control.LearningMenu.Reason
import org.fcitx.fcitx5.android.engine.learn.control.LearningMenu.Row
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.Why

/** A held candidate's menu: its lines, what each says and what a tap on it does. Worded by the platform ([Words]). */
object CandidateMenu {

    /** Lowercased, the app's string resources' names, but [CANCEL], the system's. */
    enum class Words {
        LEARNING_DELETE, LEARNING_FORGET, LEARNING_BLOCK, LEARNING_PIN, LEARNING_UNPIN, LEARNING_DEMOTE, LEARNING_UNDEMOTE,
        LEARNING_DELETE_PHRASE, LEARNING_DELETE_COMMON_WORD, LEARNING_NO_PREDICT, LEARNING_WHY,
        LEARNING_DONE_DELETE, LEARNING_DONE_FORGET, LEARNING_DONE_BLOCK, LEARNING_DONE_PIN, LEARNING_DONE_UNPIN,
        LEARNING_DONE_DEMOTE, LEARNING_DONE_UNDEMOTE, LEARNING_DONE_DELETE_PHRASE, LEARNING_DONE_DELETE_COMMON_WORD,
        LEARNING_DONE_NO_PREDICT, LEARNING_NOT_DONE,
        LEARNING_BLOCK_EVERYWHERE, LEARNING_BLOCK_UNDER_CODE, LEARNING_BLOCK_CONFIRM, CANCEL,
        LEARNING_WHY_PINNED, LEARNING_WHY_DEMOTED, LEARNING_WHY_FIRST_HERE, LEARNING_WHY_ACROSS, LEARNING_WHY_ALONE,
        LEARNING_WHY_USED, LEARNING_WHY_FLOORED, LEARNING_WHY_LIFTED, LEARNING_WHY_MINE, LEARNING_WHY_IMPORTED,
        LEARNING_WHY_DICTIONARY, LEARNING_WHY_PREDICTION, LEARNING_WHY_PHRASE, LEARNING_WHY_REMEMBERED, LEARNING_WHY_LONG,
        LEARNING_WHY_UNKNOWN, LEARNING_COPY_REPORT, LEARNING_REPORT_COPIED,
        QUICK_PHRASE_COMMIT, QUICK_PHRASE_COPY, EDIT, DELETE, QUICK_PHRASE_DELETED, UNDO,
    }

    /** [words] with, in this order, the candidate's [text], the name of the input method [im] and [count], which picks the plural. */
    data class Said(val words: Words, val text: String? = null, val im: String? = null, val count: Int? = null)

    sealed interface Act

    /** [done] said with its undo; [Words.LEARNING_NOT_DONE] where the list changed under the menu. */
    data class Learn(val op: LearningOp, val done: Said) : Act

    /** Its text copied and [done] said; nothing where there is none. */
    data class Report(val op: LearningOp, val done: Said) : Act

    /** Quick input's. [RESTORE] undoes [DELETE]. */
    enum class Phrase : Act { COMMIT, COPY, EDIT, DELETE, RESTORE }

    /** A tap does [act] and shows [then] in the lines' place, null closing the menu. Not [enabled]: a line to read. */
    data class Line(val label: Said, val act: Act? = null, val then: List<Line>? = null, val enabled: Boolean = true)

    /** The engine's, null where it has none; [text]: the candidate as shown. */
    fun lines(menu: LearningResult, index: Int, text: String, paged: Boolean): List<Line>? {
        if (menu !is LearningResult.Menu || menu.items.isEmpty()) return null
        return LearningMenu.rows(menu).map { row ->
            val act = learn(menu, row, index, text, paged)
            val label = Said(label(row))
            when {
                act == null -> Line(label, then = why(menu.why, index, text, paged))
                // never where the finger that picked the row still is: a slow double tap blocked
                LearningMenu.confirms(row) -> Line(
                    label,
                    then = listOf(Line(Said(scope(menu.scope), text), enabled = false), Line(Said(Words.CANCEL)), Line(Said(Words.LEARNING_BLOCK_CONFIRM), act)),
                )
                else -> Line(label, act)
            }
        }
    }

    /** Forgotten without the menu, as its line does; null where it has none. */
    fun forget(menu: LearningResult, index: Int, text: String, paged: Boolean): Learn? {
        if (menu !is LearningResult.Menu) return null
        val row = LearningMenu.rows(menu).firstOrNull { it == Row.DELETE || it == Row.FORGET } ?: return null
        return learn(menu, row, index, text, paged)
    }

    /** Quick input's; [mine]: not the app's. */
    fun phraseLines(mine: Boolean): List<Line> {
        val any = listOf(Line(Said(Words.QUICK_PHRASE_COMMIT), Phrase.COMMIT), Line(Said(Words.QUICK_PHRASE_COPY), Phrase.COPY))
        if (!mine) return any
        val deleted = listOf(Line(Said(Words.QUICK_PHRASE_DELETED), enabled = false), Line(Said(Words.UNDO), Phrase.RESTORE))
        return any + Line(Said(Words.EDIT), Phrase.EDIT) + Line(Said(Words.DELETE), Phrase.DELETE, deleted)
    }

    // the engine's text (國家 shown, 国家 its): what the act names, checked by the engine
    private fun learn(menu: LearningResult.Menu, row: Row, index: Int, text: String, paged: Boolean): Learn? =
        LearningMenu.op(row, index, menu.text, paged)?.let { Learn(it, Said(done(row), text)) }

    private fun why(why: Why?, index: Int, text: String, paged: Boolean) = listOf(
        Line(reason(why), enabled = false),
        Line(Said(Words.LEARNING_COPY_REPORT), Report(LearningMenu.onCandidate(LearningOp.Report(index, text), paged), Said(Words.LEARNING_REPORT_COPIED))),
    )

    private fun scope(scope: BlockScope) = when (scope) {
        BlockScope.EVERYWHERE -> Words.LEARNING_BLOCK_EVERYWHERE
        BlockScope.UNDER_CODE -> Words.LEARNING_BLOCK_UNDER_CODE
    }

    private fun label(row: Row) = when (row) {
        Row.DELETE -> Words.LEARNING_DELETE
        Row.FORGET -> Words.LEARNING_FORGET
        Row.BLOCK -> Words.LEARNING_BLOCK
        Row.PIN -> Words.LEARNING_PIN
        Row.UNPIN -> Words.LEARNING_UNPIN
        Row.DEMOTE -> Words.LEARNING_DEMOTE
        Row.UNDEMOTE -> Words.LEARNING_UNDEMOTE
        Row.DELETE_PHRASE -> Words.LEARNING_DELETE_PHRASE
        Row.DELETE_COMMON_WORD -> Words.LEARNING_DELETE_COMMON_WORD
        Row.NO_PREDICT -> Words.LEARNING_NO_PREDICT
        Row.WHY -> Words.LEARNING_WHY
    }

    private fun done(row: Row) = when (row) {
        Row.DELETE -> Words.LEARNING_DONE_DELETE
        Row.FORGET -> Words.LEARNING_DONE_FORGET
        Row.BLOCK -> Words.LEARNING_DONE_BLOCK
        Row.PIN -> Words.LEARNING_DONE_PIN
        Row.UNPIN -> Words.LEARNING_DONE_UNPIN
        Row.DEMOTE -> Words.LEARNING_DONE_DEMOTE
        Row.UNDEMOTE -> Words.LEARNING_DONE_UNDEMOTE
        Row.DELETE_PHRASE -> Words.LEARNING_DONE_DELETE_PHRASE
        Row.DELETE_COMMON_WORD -> Words.LEARNING_DONE_DELETE_COMMON_WORD
        Row.NO_PREDICT -> Words.LEARNING_DONE_NO_PREDICT
        // listed so a new row must say its own: 为什么 explains, it is never acted on
        Row.WHY -> error("WHY is not an act")
    }

    private fun reason(why: Why?): Said {
        val uses = why?.uses ?: 0
        return when (val reason = LearningMenu.reason(why)) {
            Reason.USED -> Said(Words.LEARNING_WHY_USED, count = uses)
            Reason.PHRASE -> Said(Words.LEARNING_WHY_PHRASE, count = uses)
            Reason.REMEMBERED -> Said(Words.LEARNING_WHY_REMEMBERED, im = Kinds.tableOf(why?.code?.kind.orEmpty()), count = uses)
            else -> Said(plainReason(reason))
        }
    }

    // the reasons said alike for every word; every reason named, so a new one is not said "unknown" unnoticed
    private fun plainReason(reason: Reason) = when (reason) {
        Reason.PINNED -> Words.LEARNING_WHY_PINNED
        Reason.DEMOTED -> Words.LEARNING_WHY_DEMOTED
        Reason.FIRST_HERE -> Words.LEARNING_WHY_FIRST_HERE
        Reason.ACROSS -> Words.LEARNING_WHY_ACROSS
        Reason.ALONE -> Words.LEARNING_WHY_ALONE
        Reason.FLOORED -> Words.LEARNING_WHY_FLOORED
        Reason.LIFTED -> Words.LEARNING_WHY_LIFTED
        Reason.MINE -> Words.LEARNING_WHY_MINE
        Reason.IMPORTED -> Words.LEARNING_WHY_IMPORTED
        Reason.DICTIONARY -> Words.LEARNING_WHY_DICTIONARY
        Reason.PREDICTION -> Words.LEARNING_WHY_PREDICTION
        Reason.LONG -> Words.LEARNING_WHY_LONG
        // the counted ones are said above
        Reason.USED, Reason.PHRASE, Reason.REMEMBERED, Reason.UNKNOWN -> Words.LEARNING_WHY_UNKNOWN
    }
}
