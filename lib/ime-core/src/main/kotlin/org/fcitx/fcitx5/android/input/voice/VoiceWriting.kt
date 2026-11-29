/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/**
 * 语音写法: words of voice's final text written another way, after [VoiceText.clean] and before [VoiceEnd]'s mark.
 * [units] (单位写成符号): the preset's units, right after a number in digits only (「5万平方米」 → 「5万m²」); [own]: the
 * user's, over a preset one of the same said. At each place the longest said that applies goes, left to right once:
 * what was written is not looked at again.
 */
class VoiceWriting(units: Boolean, own: List<Rule>) {

    /** [afterNumber]: only right after a number in digits (「克 → g」 not in 「克服」); on a preset unit's said, its exceptions too. */
    data class Rule(val said: String, val written: String, val afterNumber: Boolean = false)

    private class Way(val written: String, val afterNumber: Boolean, val unit: Boolean)

    private val ways: Map<String, Way> = HashMap<String, Way>().apply {
        if (units) for ((said, written) in UNITS) put(said, Way(written, afterNumber = true, unit = true))
        // one's own 「克 → g｜数字后」 still leaves 「5克拉」 be, as the preset does
        for (r in own) put(r.said, Way(r.written, r.afterNumber, unit = r.afterNumber && UNITS.any { it.first == r.said }))
    }

    private val lengths = ways.keys.map { it.length }.distinct().sortedDescending()

    // where no said starts, no lookup: each would make a substring
    private val firsts: Set<Char> = ways.keys.mapNotNullTo(HashSet()) { it.firstOrNull() }

    val isEmpty: Boolean get() = ways.isEmpty()

    /** [before]: what is in the field before [text], already written: looked at, never written nor matched across. */
    fun write(text: String, before: String = ""): String = written(text, before).first

    /** [write]'s text and how many places it wrote anew, for `ime-eval voice-post`. */
    fun written(text: String, before: String = ""): Pair<String, Int> {
        if (ways.isEmpty()) return text to 0
        val all = before + text
        val out = StringBuilder(text.length)
        var n = 0
        var i = before.length
        while (i < all.length) {
            val at = i
            val way = if (all[at] !in firsts) null else lengths.firstNotNullOfOrNull { len ->
                if (at + len > all.length) null else ways[all.substring(at, at + len)]?.takeIf { applies(it, all, at, at + len) }?.let { it to len }
            }
            if (way == null) {
                out.append(all[i])
                i++
            } else {
                out.append(way.first.written)
                if (way.first.written.length != way.second || !all.startsWith(way.first.written, at)) n++
                i += way.second
            }
        }
        return out.toString() to n
    }

    private fun applies(way: Way, text: String, from: Int, to: Int): Boolean {
        if (way.afterNumber && !numberBefore(text, from)) return false
        if (!way.unit) return true
        // 「1米8」 is a height; 「1克拉」, 「3升级」 no measure
        if (text.getOrNull(to)?.let { it in '0'..'9' } == true) return false
        return KEPT.none { text.startsWith(it, from) }
    }

    private fun numberBefore(text: String, at: Int): Boolean {
        var j = at
        if (j > 0 && text[j - 1] in LARGE) j--
        return j > 0 && text[j - 1] in '0'..'9'
    }

    enum class Problem { NO_SAID, SAID_TOO_LONG, MARK_IN_SAID, NO_WRITTEN, WRITTEN_TOO_LONG, TAB_IN_WRITTEN, BAD_FLAG, TOO_MANY, NEWER }

    /** [line] is 1-based. */
    class Skipped(val line: Int, val text: String, val problem: Problem)

    /** [unread]: the lines not read and the comments, written back after the rules; [newer]: a later version's file, nothing read, never written over. */
    class Read(val rules: List<Rule>, val unread: List<String> = emptyList(), val skipped: List<Skipped> = emptyList(), val newer: Boolean = false)

    class Imported(val rules: List<Rule>, val added: Int, val updated: Int, val full: List<Rule>)

    companion object {
        const val VERSION = 1
        const val HEADER = "# youmo-voice-writing $VERSION"
        const val MAX_RULES = 500
        const val MAX_SAID = 16
        const val MAX_WRITTEN = 32

        /** The third field of a rule only after a number. */
        const val AFTER_NUMBER = "数字后"

        // a file written by hand in traditional characters, as its hint shows it; written back as [AFTER_NUMBER]
        private val AFTER_NUMBER_READ = setOf(AFTER_NUMBER, "數字後")

        val NONE = VoiceWriting(false, emptyList())

        /** The preset's table: no 度 (most 「N度」 are 百度, 一度, 近视四百度), nor 秒 or 百分之 (the polish writes %). */
        val UNITS: List<Pair<String, String>> = listOf(
            "毫克" to "mg", "克" to "g", "千克" to "kg", "公斤" to "kg",
            "毫升" to "ml", "升" to "L",
            "毫米" to "mm", "厘米" to "cm", "米" to "m", "千米" to "km", "公里" to "km",
            "平方米" to "m²", "平方公里" to "km²", "立方米" to "m³",
            "摄氏度" to "℃",
        )

        // words a one-character unit begins, said after a number too (「5克拉」, 「3升级」): no measure there
        private val KEPT = listOf("克拉", "克隆", "克服", "升级", "升高", "升至", "升到", "米饭", "米粒")

        // the polish writes 「5万」, not 「50000」: its unit follows the 万
        private const val LARGE = "万亿"

        /** What keeps [said] → [written] from being a rule, null if nothing; [written] as it will be kept (trimmed). */
        fun problem(said: String, written: String): Problem? {
            val saidChars = said.codePointCount(0, said.length)
            return when {
                saidChars == 0 -> Problem.NO_SAID
                saidChars > MAX_SAID -> Problem.SAID_TOO_LONG
                // typed a part at a time, cut after a mark: a said with one would never be whole
                said.codePoints().anyMatch { !Character.isLetterOrDigit(it) } -> Problem.MARK_IN_SAID
                written.isEmpty() -> Problem.NO_WRITTEN
                written.codePointCount(0, written.length) > MAX_WRITTEN -> Problem.WRITTEN_TOO_LONG
                written.any { it < ' ' } -> Problem.TAB_IN_WRITTEN
                else -> null
            }
        }

        /**
         * The file or an import: `said<Tab>written[<Tab>数字后]` a line (`said → written` too, hand-written), `#` comments,
         * the [HEADER] first. A said twice: the later line. A later [VERSION] reads as none ([Read.newer]).
         */
        fun parse(text: String): Read {
            val lines = text.removePrefix("﻿").lines()
            // a comment may be put above the header by hand
            val head = lines.withIndex().firstOrNull { HEADER_LINE.matches(it.value.trim()) }
            val version = head?.let { HEADER_LINE.matchEntire(it.value.trim()) }?.groupValues?.get(1)?.toIntOrNull()
            if (head != null && version != null && version > VERSION) {
                return Read(emptyList(), skipped = listOf(Skipped(head.index + 1, head.value.trim(), Problem.NEWER)), newer = true)
            }
            val rules = LinkedHashMap<String, Rule>()
            val unread = ArrayList<String>()
            val skipped = ArrayList<Skipped>()
            for ((i, raw) in lines.withIndex()) {
                val line = raw.trim()
                when {
                    line.isEmpty() || HEADER_LINE.matches(line) -> {}
                    line.startsWith("#") -> unread += raw
                    else -> {
                        val (rule, problem) = rule(line)
                        val why = problem ?: if (rule!!.said !in rules && rules.size >= MAX_RULES) Problem.TOO_MANY else null
                        if (why == null) {
                            rules[rule!!.said] = rule
                        } else {
                            skipped += Skipped(i + 1, line, why)
                            unread += raw
                        }
                    }
                }
            }
            return Read(rules.values.toList(), unread, skipped)
        }

        private fun rule(line: String): Pair<Rule?, Problem?> {
            val fields = if ('\t' in line) line.split('\t').map { it.trim() } else line.split(ARROW, limit = 2).map { it.trim() }
            val said = fields[0]
            val written = fields.getOrNull(1).orEmpty()
            val flag = fields.getOrNull(2).orEmpty()
            val problem = problem(said, written) ?: if (fields.size > 3 || flag.isNotEmpty() && flag !in AFTER_NUMBER_READ) Problem.BAD_FLAG else null
            return if (problem != null) null to problem else Rule(said, written, flag in AFTER_NUMBER_READ) to null
        }

        fun format(rules: List<Rule>, unread: List<String> = emptyList()): String = buildString {
            append(HEADER).append('\n')
            for (r in rules) {
                append(r.said).append('\t').append(r.written)
                if (r.afterNumber) append('\t').append(AFTER_NUMBER)
                append('\n')
            }
            for (line in unread) append(line).append('\n')
        }

        /** [file]'s rules over [rules]: a said there is replaced, others appended while under [MAX_RULES]; the rest are [Imported.full]. */
        fun importing(rules: List<Rule>, file: List<Rule>): Imported {
            val out = rules.toMutableList()
            val at = rules.withIndex().associate { (i, r) -> r.said to i }
            var added = 0
            var updated = 0
            val full = ArrayList<Rule>()
            for (r in file) {
                val i = at[r.said]
                when {
                    i != null -> {
                        if (out[i] != r) updated++
                        out[i] = r
                    }
                    out.size < MAX_RULES -> {
                        out += r
                        added++
                    }
                    else -> full += r
                }
            }
            return Imported(out, added, updated, full)
        }

        private const val ARROW = "→"

        private val HEADER_LINE = Regex("# youmo-voice-writing (\\d+)")
    }
}
