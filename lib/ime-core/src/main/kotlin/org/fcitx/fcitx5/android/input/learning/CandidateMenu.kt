/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.learning

import org.fcitx.fcitx5.android.engine.learn.control.LearningOp

/** A held candidate's menu: its lines, what each says ([Words], worded by the platform) and what a tap on it does. */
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
        LEARNING_WHY_STROKES,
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
}
