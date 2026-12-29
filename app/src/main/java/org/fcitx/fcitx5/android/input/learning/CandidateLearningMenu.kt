/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.learning

import android.content.ClipData
import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.engine.learn.control.LearningMenu
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.rs.RustCandidateMenu
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Words
import org.fcitx.fcitx5.android.utils.clipboardManager

/** Worded here, in the app's language rather than the addon's. Each act is said by [done], to be taken back. */
class CandidateLearningMenu(
    private val context: Context,
    private val fcitx: HostConnection,
    private val scope: CoroutineScope,
    private val done: (message: String, token: Long) -> Unit,
) {
    /** [pick] null closes it. Not [enabled]: a line to read. */
    class Line(val label: CharSequence, val enabled: Boolean = true, val pick: () -> List<Line>? = { null })

    /** Null where the engine has no menu: not one of its input methods, or a field that learns nothing. */
    suspend fun lines(index: Int, text: String, paged: Boolean): List<Line>? =
        linesOf(fcitx.runOnReady { learning(menuOf(index, text, paged)) }, index, text, paged)

    /** For a caller asking it with more in one round trip. */
    fun menuOf(index: Int, text: String, paged: Boolean): LearningOp = LearningMenu.onCandidate(LearningOp.Menu(index, text), paged)

    fun linesOf(menu: LearningResult, index: Int, text: String, paged: Boolean): List<Line>? =
        RustCandidateMenu.lines(menu, index, text, paged)?.map(::line)

    /** As the menu's. Whether it had one. */
    suspend fun forget(index: Int, text: String, paged: Boolean): Boolean {
        val menu = fcitx.runOnReady { learning(menuOf(index, text, paged)) }
        return RustCandidateMenu.forget(menu, index, text, paged)?.also(::act) != null
    }

    fun say(said: CandidateMenu.Said): String {
        val id = resource(said.words)
        val count = said.count
        val args = listOfNotNull<Any>(said.text, said.im?.let { InputMethodNames.of(context, it, it) }, count).toTypedArray()
        return when {
            count != null -> context.resources.getQuantityString(id, count, *args)
            args.isEmpty() -> context.getString(id)
            else -> context.getString(id, *args)
        }
    }

    private fun line(line: CandidateMenu.Line): Line = Line(say(line.label), line.enabled) {
        line.act?.let(::act)
        line.then?.map(::line)
    }

    private fun act(act: CandidateMenu.Act) {
        scope.launch {
            when (act) {
                is CandidateMenu.Learn -> when (val result = fcitx.runOnReady { learning(act.op) }) {
                    is LearningResult.Done -> done(say(act.done), result.undo)
                    // the list changed under the menu: nothing done, and said so
                    else -> done(say(CandidateMenu.Said(Words.LEARNING_NOT_DONE)), LearningResult.NO_UNDO)
                }
                is CandidateMenu.Report -> {
                    val report = fcitx.runOnReady { learning(act.op) }
                    if (report is LearningResult.Text) context.clipboardManager.setPrimaryClip(ClipData.newPlainText(null, report.text))
                    done(say(if (report is LearningResult.Text) act.done else CandidateMenu.Said(Words.LEARNING_NOT_DONE)), LearningResult.NO_UNDO)
                }
                is CandidateMenu.Phrase -> error("quick input's, not the engine's")
            }
        }
    }

    // exhaustive, so a new wording cannot go without its string; the counted ones are plurals
    @Suppress("CyclomaticComplexMethod", "LongMethod")
    private fun resource(words: Words): Int = when (words) {
        Words.LEARNING_DELETE -> R.string.learning_delete
        Words.LEARNING_FORGET -> R.string.learning_forget
        Words.LEARNING_BLOCK -> R.string.learning_block
        Words.LEARNING_PIN -> R.string.learning_pin
        Words.LEARNING_UNPIN -> R.string.learning_unpin
        Words.LEARNING_DEMOTE -> R.string.learning_demote
        Words.LEARNING_UNDEMOTE -> R.string.learning_undemote
        Words.LEARNING_DELETE_PHRASE -> R.string.learning_delete_phrase
        Words.LEARNING_DELETE_COMMON_WORD -> R.string.learning_delete_common_word
        Words.LEARNING_NO_PREDICT -> R.string.learning_no_predict
        Words.LEARNING_WHY -> R.string.learning_why
        Words.LEARNING_DONE_DELETE -> R.string.learning_done_delete
        Words.LEARNING_DONE_FORGET -> R.string.learning_done_forget
        Words.LEARNING_DONE_BLOCK -> R.string.learning_done_block
        Words.LEARNING_DONE_PIN -> R.string.learning_done_pin
        Words.LEARNING_DONE_UNPIN -> R.string.learning_done_unpin
        Words.LEARNING_DONE_DEMOTE -> R.string.learning_done_demote
        Words.LEARNING_DONE_UNDEMOTE -> R.string.learning_done_undemote
        Words.LEARNING_DONE_DELETE_PHRASE -> R.string.learning_done_delete_phrase
        Words.LEARNING_DONE_DELETE_COMMON_WORD -> R.string.learning_done_delete_common_word
        Words.LEARNING_DONE_NO_PREDICT -> R.string.learning_done_no_predict
        Words.LEARNING_NOT_DONE -> R.string.learning_not_done
        Words.LEARNING_BLOCK_EVERYWHERE -> R.string.learning_block_everywhere
        Words.LEARNING_BLOCK_UNDER_CODE -> R.string.learning_block_under_code
        Words.LEARNING_BLOCK_CONFIRM -> R.string.learning_block_confirm
        Words.CANCEL -> android.R.string.cancel
        Words.LEARNING_WHY_PINNED -> R.string.learning_why_pinned
        Words.LEARNING_WHY_DEMOTED -> R.string.learning_why_demoted
        Words.LEARNING_WHY_FIRST_HERE -> R.string.learning_why_first_here
        Words.LEARNING_WHY_ACROSS -> R.string.learning_why_across
        Words.LEARNING_WHY_ALONE -> R.string.learning_why_alone
        Words.LEARNING_WHY_STROKES -> R.string.learning_why_strokes
        Words.LEARNING_WHY_USED -> R.plurals.learning_why_used
        Words.LEARNING_WHY_FLOORED -> R.string.learning_why_floored
        Words.LEARNING_WHY_LIFTED -> R.string.learning_why_lifted
        Words.LEARNING_WHY_MINE -> R.string.learning_why_mine
        Words.LEARNING_WHY_IMPORTED -> R.string.learning_why_imported
        Words.LEARNING_WHY_DICTIONARY -> R.string.learning_why_dictionary
        Words.LEARNING_WHY_PREDICTION -> R.string.learning_why_prediction
        Words.LEARNING_WHY_PHRASE -> R.plurals.learning_why_phrase
        Words.LEARNING_WHY_REMEMBERED -> R.plurals.learning_why_remembered
        Words.LEARNING_WHY_LONG -> R.string.learning_why_long
        Words.LEARNING_WHY_UNKNOWN -> R.string.learning_why_unknown
        Words.LEARNING_COPY_REPORT -> R.string.learning_copy_report
        Words.LEARNING_REPORT_COPIED -> R.string.learning_report_copied
        Words.QUICK_PHRASE_COMMIT -> R.string.quick_phrase_commit
        Words.QUICK_PHRASE_COPY -> R.string.quick_phrase_copy
        Words.EDIT -> R.string.edit
        Words.DELETE -> R.string.delete
        Words.QUICK_PHRASE_DELETED -> R.string.quick_phrase_deleted
        Words.UNDO -> R.string.undo
    }
}
