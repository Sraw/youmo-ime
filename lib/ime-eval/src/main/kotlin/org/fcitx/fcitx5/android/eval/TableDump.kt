/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.pinyin.SlipCost
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.table.CodedWords
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.SharedWords
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.fcitx.fcitx5.android.engine.table.TableLanguage
import org.fcitx.fcitx5.android.engine.table.TableOptions
import org.fcitx.fcitx5.android.engine.table.TableSession
import org.fcitx.fcitx5.android.engine.table.TableSlips

/**
 * A table's candidates for each code of a script, in the lines lib/engine-rs's `youmo-engine table-dump` writes:
 * the Rust table lookup is held to this byte for byte (specs/rust-engine.md).
 *
 * A line is a code typed into a fresh [TableSession]: `#code`, then `C <i> <text> <hint>` per candidate up to the
 * limit (with a word model, the text's log10 weight after the words before as float bits too), then `N <count>
 * <more>`; `!` for a code the session would not take as typed (a key that is no code key, or a first key leading
 * nowhere). A line with a tab and a touch per key ([Touch.text], `-` for none, space-separated) is typed through
 * [TableSlips]: `=` the code as read and whether a key was read as another. A line starting with `@` sets what
 * follows, and is echoed: `@preset` a [TableOptions] preset's name or `DEFAULT`; `@opt name=value` one option
 * (`autoSelect`, `sortByCodeLength`, `orderByUse`, `hint` `on`/`off`; `autoSelectLength`, `noMatchAutoSelectLength`,
 * `noSortInputLength` a number; `matchingKey`, `pinyinKey` a key or `-`; `endKeys`, `selectionKeys` keys or `-`);
 * `@language on|off` the word model for 调频 and slips; `@before` the text before, or `-`; `@shared` and `@merged`
 * comma-separated texts the user's lexicon shares (`*` first: the user's own; `!`: blocked) and the merged
 * dictionaries' longer-code words, or `-`; `@hidden code:text,...` blocked under a code and `@held text,...`, read
 * with a word model only, or `-`; `@slips -` ([TableSlips.SLIPS]) or `<floor>,<toppingFloor>`; `@limit` the
 * candidates written per code. Candidates are ranked with autoSelect off (a lone code shows, not commits); slips
 * read as with the preset's, 顶字 committing the first candidate.
 */
internal object TableDump {
    fun run(table: TableDictionary, words: TextWords?, script: Sequence<String>, out: Appendable) {
        var c = Config()
        var shared = Shared(table, c.shared, c.merged)
        for (line in script.map(String::trim).filter(String::isNotEmpty)) {
            if (line.startsWith('@')) {
                c = c.set(line.substring(1))
                shared = Shared(table, c.shared, c.merged)
                out.append(line).append('\n')
                continue
            }
            out.append('#').append(line).append('\n')
            val w = words?.takeIf { c.language }
            val language = w?.let { TableLanguage(it, blockedUnder = { code -> c.hiddenUnder(code.keys) }, held = { t -> t in c.held }) }
            val tab = line.indexOf('\t')
            if (tab < 0) candidates(table, c, shared, language, line, out) else slips(table, c, shared, language, line.substring(0, tab), line.substring(tab + 1), out)
        }
    }

    /** The dumps' stand-in for a user's lexicon, the same as the Rust dump's: [CodedWords] of the shared texts, the merged ones under their codes in the script's order. */
    private class Shared(private val table: TableDictionary, shared: List<String>, merged: List<String>) : SharedWords {
        private val coded = CodedWords(table, shared.map { if (it[0] == '*' || it[0] == '!') it.substring(1) else it })
        private val mine = shared.filter { it.startsWith('*') }.map { it.substring(1) }.toSet()
        private val blocked = shared.filter { it.startsWith('!') }.map { it.substring(1) }.toSet()
        private val merged = LinkedHashSet<Pair<String, String>>().also { set ->
            for (t in merged) {
                if (t.codePointCount(0, t.length) < 2) continue
                table.encode(t)?.takeUnless { table.contains(it, t) }?.let { set += it to t }
            }
        }.toList()

        override fun words(prefix: String) = coded.words(prefix)
        override fun mine(code: String) = coded.words(code).filter { it.first == code && it.second in mine }
        override fun longer(prefix: String, byLength: Boolean): Sequence<Pair<String, String>> {
            val under = merged.filter { it.first.length > prefix.length && it.first.startsWith(prefix) }
            return (if (byLength) under.sortedWith(compareBy({ it.first.length }, { it.first })) else under.sortedBy { it.first }).asSequence()
        }
        override fun leadsAnywhere(prefix: String) = coded.leadsAnywhere(prefix) || (prefix.isNotEmpty() && merged.any { it.first.startsWith(prefix) })
        override fun blocked(text: String) = text in blocked
        override fun blockable(text: String) = false
        override fun forget(text: String) = Unit
    }

    private data class Config(
        val options: TableOptions = TableOptions(),
        val language: Boolean = false,
        val before: String = "",
        val shared: List<String> = emptyList(),
        val merged: List<String> = emptyList(),
        val hidden: List<String> = emptyList(),
        val held: Set<String> = emptySet(),
        val slips: TableSlips.Costs = TableSlips.SLIPS,
        val limit: Int = 20,
    ) {
        fun hiddenUnder(code: String): Set<String> = hidden.filter { it.substringBefore(':') == code }.mapTo(HashSet()) { it.substringAfter(':') }

        fun set(directive: String): Config {
            val name = directive.substringBefore(' ')
            val arg = directive.substringAfter(' ', "")
            fun list() = if (arg == "-" || arg.isEmpty()) emptyList() else arg.split(',')
            return when (name) {
                "preset" -> copy(options = PRESETS.getValue(arg))
                "opt" -> copy(options = option(options, arg))
                "language" -> copy(language = arg == "on")
                "before" -> copy(before = if (arg == "-") "" else arg)
                "shared" -> copy(shared = list())
                "merged" -> copy(merged = list())
                "hidden" -> copy(hidden = list())
                "held" -> copy(held = list().toSet())
                "slips" -> copy(slips = if (arg == "-") TableSlips.SLIPS else arg.split(',').let { (f, t) -> TableSlips.Costs(SlipCost(floor = f.toFloat()), t.toFloat()) })
                "limit" -> copy(limit = arg.toInt())
                else -> error("no setting @$name")
            }
        }
    }

    private val PRESETS = mapOf(
        "WUBI" to TableOptions.WUBI, "WUBI_PINYIN" to TableOptions.WUBI_PINYIN, "CANGJIE" to TableOptions.CANGJIE,
        "ZIRANMA" to TableOptions.ZIRANMA, "ERBI" to TableOptions.ERBI, "DEFAULT" to TableOptions(),
    )

    private fun option(o: TableOptions, arg: String): TableOptions {
        val name = arg.substringBefore('=')
        val value = arg.substringAfter('=')
        val on = value == "on"
        val key = if (value == "-") null else value[0]
        val keys = if (value == "-") "" else value
        return when (name) {
            "autoSelect" -> o.copy(autoSelect = on)
            "sortByCodeLength" -> o.copy(sortByCodeLength = on)
            "orderByUse" -> o.copy(orderByUse = on)
            "hint" -> o.copy(hint = on)
            "autoSelectLength" -> o.copy(autoSelectLength = value.toInt())
            "noMatchAutoSelectLength" -> o.copy(noMatchAutoSelectLength = value.toInt())
            "noSortInputLength" -> o.copy(noSortInputLength = value.toInt())
            "matchingKey" -> o.copy(matchingKey = key)
            "pinyinKey" -> o.copy(pinyinKey = key)
            "endKeys" -> o.copy(endKeys = keys)
            "selectionKeys" -> o.copy(selectionKeys = keys)
            else -> error("no option $name")
        }
    }

    // the session's options for showing a code: nothing commits itself, nothing picks, keys as typed
    private fun shownOptions(o: TableOptions) = o.copy(autoSelect = false, topOnNext = false, selectionKeys = "", keyLabels = KeyLabels.NONE, roots = null)

    private fun isCode(table: TableDictionary, o: TableOptions, c: Char) = c in table.keys || c == o.matchingKey || (table.pinyinMarker != null && c in 'a'..'z')

    private fun leads(table: TableDictionary, o: TableOptions, shared: SharedWords, p: String) = table.hasMatch(p, o.matchingKey) || shared.leadsAnywhere(p)

    private fun takes(table: TableDictionary, o: TableOptions, shared: SharedWords, code: String) =
        code.all { isCode(table, o, it) } && leads(table, o, shared, code.substring(0, 1))

    // a fresh session that has [code] typed, nothing committed on the way
    private fun typed(table: TableDictionary, c: Config, shared: SharedWords, language: TableLanguage?, code: String): TableSession {
        val session = TableSession(table, shownOptions(c.options), shared = shared, language = language)
        if (c.before.isNotEmpty()) session.apply(Action.Context(c.before))
        for (k in code) session.apply(Action.Key(k)).also { check(it.handled && it.commit.isEmpty()) { "$code: $k committed \"${it.commit}\"" } }
        return session
    }

    private fun candidates(table: TableDictionary, c: Config, shared: SharedWords, language: TableLanguage?, code: String, out: Appendable) {
        if (!takes(table, c.options, shared, code)) {
            out.append("!\n")
            return
        }
        val shown = typed(table, c, shared, language, code).candidates(0, c.limit + 1)
        val words = language?.words
        val (prev2, prev) = words?.let { TextWords.previous(it.lastTwo(c.before)) } ?: (NO_WORD to NO_WORD)
        shown.take(c.limit).forEachIndexed { i, choice ->
            out.append("C\t$i\t${choice.text}\t${choice.hint}")
            if (words != null) out.append('\t').append(bits(words.logProb(choice.text, prev2, prev)))
            out.append('\n')
        }
        out.append("N\t${minOf(shown.size, c.limit)}\t${if (shown.size > c.limit) 1 else 0}\n")
    }

    private fun bits(f: Float) = "%08x".format(java.lang.Float.floatToRawIntBits(f))

    private fun slips(table: TableDictionary, c: Config, shared: SharedWords, language: TableLanguage?, code: String, touches: String, out: Appendable) {
        val o = c.options
        if (!takes(table, o, shared, code)) {
            out.append("!\n")
            return
        }
        val taps = touches.split(' ').map(Touch::parse)
        val input = StringBuilder()
        val topped = {
            val reaches = o.noMatchAutoSelectLength != 0 && (o.noMatchAutoSelectLength < 0 || input.length >= o.noMatchAutoSelectLength)
            if (o.autoSelect && reaches) typed(table, c, shared, language, input.toString()).candidates(0, 1).firstOrNull()?.text else null
        }
        val reader = newSlips(c.slips, o, table, language, { isCode(table, o, it) }, { leads(table, o, shared, it) }, topped)
        val wildcard = o.matchingKey
        for ((k, key) in code.withIndex()) {
            val touch = taps.getOrNull(k)
            val atEnd = input.isNotEmpty() && (wildcard == null || wildcard !in input) && input.length < table.maxLength && input.last() !in o.endKeys
            input.append(if (touch != null && atEnd) reader.read(key, touch, input) else key)
        }
        out.append("=\t$input\t${if (reader.marks()) 1 else 0}\n")
    }

    // TableSlips' constructor is internal to ime-core, where TableSession makes it with these lambdas; made here
    // through reflection so the slips are read without a session's 顶字 committing what it reads
    private fun newSlips(
        costs: TableSlips.Costs,
        options: TableOptions,
        table: TableDictionary,
        language: TableLanguage?,
        isCode: (Char) -> Boolean,
        leadsAnywhere: (String) -> Boolean,
        topped: () -> String?,
    ): TableSlips = TableSlips::class.java.getDeclaredConstructor(
        TableSlips.Costs::class.java, TableOptions::class.java, TableDictionary::class.java, TableLanguage::class.java,
        Function1::class.java, Function1::class.java, Function0::class.java,
    ).newInstance(costs, options, table, language, isCode, leadsAnywhere, topped)
}
