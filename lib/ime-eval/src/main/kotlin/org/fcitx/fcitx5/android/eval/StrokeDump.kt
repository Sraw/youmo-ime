/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Session
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.stroke.StrokeFilter
import org.fcitx.fcitx5.android.engine.stroke.StrokeIndex
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.StrokeLookup
import org.fcitx.fcitx5.android.engine.stroke.StrokeSession
import org.fcitx.fcitx5.android.engine.stroke.StrokeWords
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.fcitx.fcitx5.android.engine.table.TableLanguage
import java.util.Locale

/**
 * 笔画's lists for each input of a script, in the lines lib/engine-rs's `youmo-engine stroke-dump` writes: the Rust
 * engine is held to this byte for byte (specs/rust-engine.md). Made as the app makes them (EngineAssets), the user
 * having learned nothing.
 *
 * A line is an input, echoed as `#input`; a line starting with `@` sets what follows, and is echoed. `@mode` picks
 * what an input is: `session` (the default), a pattern of `h s p n z`, `*` and `'` typed into a fresh
 * [StrokeSession] after the text `@before <text>` sets (`-` none): its candidates, `C<TAB>i<TAB>text`, then
 * `N<TAB>how many`; `lookup`, strokes typed after [StrokeLookup]'s key: `C` lines and `N`; `filter`, strokes drawn,
 * a tab and another input method's candidates (space-separated) that [StrokeFilter] keeps: `C` lines and `N`, by
 * `@look-ahead <n>` and `@singles <n>`; `index`, a pattern's [StrokeIndex.chars] (`C<TAB>i<TAB>text<TAB>score
 * bits<TAB>held back 0/1`) and `@whole <n>` of [StrokeIndex.whole] (`W<TAB>i<TAB>text`), or with `'` its
 * [StrokeWords.find] (`F<TAB>i<TAB>text`, looking at `@most <n>`). `@limit <n>` caps the `C` and `F` lines (20);
 * `@mainland off` drops [charInfo]'s stroke orders; `@keys screen` types a session's pattern by its screen keys.
 */
internal class StrokeDump(data: PinyinData, table: CodeTable, private val charInfo: CharInfo?) {
    private val strokes = Strokes(table) { c -> data.wordIndex.find(c).let { if (it < 0) Float.NEGATIVE_INFINITY else data.model.score(it) } }
    private val words = StrokeWords.of(strokes, data).also { it.build() }
    private val language = TableLanguage(TextWords(data.model, data.wordIndex))
    private val indexes = listOf(true, false).associateWith { on ->
        StrokeIndex(strokes) { c, pattern, whole -> if (on) charInfo?.orderMatches(c, pattern, StrokeKeys.WILDCARD, whole) else null }
    }
    private val sessions = indexes.mapValues { (_, index) -> StrokeSession(index, words, language, StrokeSession.Options(offerWords = false)) }
    private val lookup = StrokeLookup(Listed(emptyList(), preedit = ""), { strokes })

    private var mode = "session"
    private var before = ""
    private var limit = 20
    private var mainland = true
    private var screen = false
    private var lookAhead = StrokeFilter.LOOK_AHEAD
    private var singles = StrokeFilter.SINGLES
    private var whole = 3
    private var most = StrokeWords.MAX_LOOKED

    fun run(script: Sequence<String>, out: Appendable) {
        for (line in script.map(String::trim).filter(String::isNotEmpty)) {
            if (line.startsWith('@')) {
                set(line.substring(1))
                out.append(line).append('\n')
                continue
            }
            out.append('#').append(line).append('\n')
            when (mode) {
                "session" -> session(line, out)
                "lookup" -> lookUp(line, out)
                "filter" -> filter(line, out)
                else -> index(line, out)
            }
        }
    }

    private fun set(directive: String) {
        val name = directive.substringBefore(' ')
        val arg = directive.substringAfter(' ', "")
        fun count() = requireNotNull(arg.toIntOrNull()) { "@$name $arg: not a count" }
        when (name) {
            "mode" -> mode = arg.also { require(it in MODES) { "no mode $it" } }
            "before" -> before = if (arg == "-") "" else arg
            "limit" -> limit = count()
            "mainland" -> mainland = arg == "on"
            "keys" -> screen = arg == "screen"
            "look-ahead" -> lookAhead = count()
            "singles" -> singles = count()
            "whole" -> whole = count()
            "most" -> most = count()
            else -> error("no setting @$name")
        }
    }

    private fun session(pattern: String, out: Appendable) {
        val s = sessions.getValue(mainland)
        s.apply(Action.Reset)
        s.apply(Action.Context(before, host = true))
        var shown: Snapshot? = null
        for (c in pattern) shown = s.apply(Action.Key(if (screen) screenKey(c) else c))
        val held = pattern.map { if (it in Strokes.KEYS) Strokes.SHOWN[Strokes.KEYS.indexOf(it)] else if (it == StrokeKeys.WILDCARD) StrokeSession.SHOWN_WILDCARD else it }
        check(shown?.preedit == held.joinToString("")) { "$pattern: not a pattern the session holds (${shown?.preedit})" }
        list(out, s.candidates(0, ALL).map { it.text })
    }

    private fun screenKey(c: Char) = when (c) {
        StrokeKeys.WILDCARD -> StrokeKeys.ANY
        StrokeKeys.SEPARATOR -> StrokeKeys.SPLIT
        else -> StrokeKeys.CHARS[Strokes.KEYS.indexOf(c)]
    }

    private fun lookUp(input: String, out: Appendable) {
        lookup.apply(Action.Key(StrokeLookup.KEY))
        input.forEach { lookup.apply(Action.Key(it)) }
        list(out, lookup.candidates(0, ALL).map { it.text })
        lookup.apply(Action.Reset)
    }

    private fun filter(line: String, out: Appendable) {
        val drawn = line.substringBefore('\t')
        val inner = Listed(line.substringAfter('\t').split(' ').filter(String::isNotEmpty))
        val orders = charInfo?.takeIf { mainland }
        val f = StrokeFilter(inner, { strokes }, lookAhead = lookAhead, singles = singles) { cp, keys -> orders?.orderStartsWith(cp, keys) }
        f.apply(Action.Key('x'))
        drawn.forEach { f.apply(Action.Stroke(it)) }
        list(out, f.candidates(0, ALL).map { it.text })
    }

    private fun index(pattern: String, out: Appendable) {
        if (StrokeKeys.SEPARATOR in pattern) {
            words.find(pattern.split(StrokeKeys.SEPARATOR), most).take(limit).forEachIndexed { i, w -> out.append("F\t$i\t$w\n") }
            return
        }
        val index = indexes.getValue(mainland)
        index.chars(pattern).take(limit).forEachIndexed { i, c ->
            val bits = "%08x".format(Locale.ROOT, java.lang.Float.floatToRawIntBits(strokes.scoreOf(c)))
            out.append("C\t$i\t$c\t$bits\t${if (index.heldBack(c, pattern)) 1 else 0}\n")
        }
        index.whole(pattern, whole).forEachIndexed { i, c -> out.append("W\t$i\t$c\n") }
    }

    private fun list(out: Appendable, texts: List<String>) {
        texts.take(limit).forEachIndexed { i, t -> out.append("C\t$i\t$t\n") }
        out.append("N\t${texts.size}\n")
    }

    /** Another input method showing [texts] for [preedit] typed (pinyin before a lookup: nothing). */
    private class Listed(private val texts: List<String>, private val preedit: String = "x") : Session {
        override var learning = true

        override fun apply(action: Action) = Snapshot("", preedit, texts.take(PAGE), 0, hasPreviousPage = false, hasNextPage = texts.size > PAGE, handled = true, predicting = false)

        override fun reads(c: Char) = true

        override fun candidates(from: Int, count: Int): List<Choice> = texts.subList(minOf(from, texts.size), minOf(from + count, texts.size)).map { Choice(it) }

        override fun offers(index: Int): Set<Offer> = emptySet()
    }

    companion object {
        private val MODES = setOf("session", "lookup", "filter", "index")

        // every candidate: lists stop at a few thousand
        private const val ALL = 100_000
        private const val PAGE = 5
    }
}
