/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.engine.rs.ffi.RsWritingProblem
import org.fcitx.fcitx5.android.engine.rs.ffi.RsWritingRule
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceWritingFormat
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceWritingImporting
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceWritingParse
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceWritingProblem
import org.fcitx.fcitx5.android.engine.rs.ffi.voiceWritingWrite

/**
 * 语音写法's file and checks by the voice crate's rules (`writing.rs`), which a talk writes with: words of voice's final
 * text written another way. [Rule.afterNumber]: only right after a number in digits (「克 → g」 not in 「克服」).
 */
object VoiceWriting {

    data class Rule(val said: String, val written: String, val afterNumber: Boolean = false)

    enum class Problem { NO_SAID, SAID_TOO_LONG, MARK_IN_SAID, NO_WRITTEN, WRITTEN_TOO_LONG, TAB_IN_WRITTEN, BAD_FLAG, TOO_MANY, NEWER }

    /** [line] is 1-based. */
    class Skipped(val line: Int, val text: String, val problem: Problem)

    /** [unread]: the lines not read and the comments, written back after the rules; [newer]: a later version's file, nothing read, never written over. */
    class Read(val rules: List<Rule>, val unread: List<String> = emptyList(), val skipped: List<Skipped> = emptyList(), val newer: Boolean = false)

    class Imported(val rules: List<Rule>, val added: Int, val updated: Int, val full: List<Rule>)

    const val MAX_RULES = 500

    /** What keeps [said] → [written] from being a rule, null if nothing; [written] as it will be kept (trimmed). */
    fun problem(said: String, written: String): Problem? = voiceWritingProblem(said, written)?.let(::problemOf)

    /**
     * The file or an import: `said<Tab>written[<Tab>数字后]` a line (`said → written` too, hand-written), `#` comments,
     * the header first. A said twice: the later line. A later version reads as none ([Read.newer]).
     */
    fun parse(text: String): Read = voiceWritingParse(text).let { r ->
        Read(r.rules.map(::ruleOf), r.unread, r.skipped.map { Skipped(it.line.toInt(), it.text, problemOf(it.problem)) }, r.newer)
    }

    fun format(rules: List<Rule>, unread: List<String> = emptyList()): String = voiceWritingFormat(rules.map(::told), unread)

    /** [file]'s rules over [rules]: a said there is replaced, others appended while under [MAX_RULES]; the rest are [Imported.full]. */
    fun importing(rules: List<Rule>, file: List<Rule>): Imported = voiceWritingImporting(rules.map(::told), file.map(::told)).let {
        Imported(it.rules.map(::ruleOf), it.added, it.updated, it.full.map(::ruleOf))
    }

    /** What a talk writes of [text] after [before], with [units] (单位写成符号) and [own] over the preset. */
    fun written(units: Boolean, own: List<Rule>, text: String, before: String = ""): String = voiceWritingWrite(units, own.map(::told), text, before)

    fun told(r: Rule) = RsWritingRule(r.said, r.written, r.afterNumber)

    private fun ruleOf(r: RsWritingRule) = Rule(r.said, r.written, r.afterNumber)

    private fun problemOf(p: RsWritingProblem) = Problem.valueOf(p.name)
}
