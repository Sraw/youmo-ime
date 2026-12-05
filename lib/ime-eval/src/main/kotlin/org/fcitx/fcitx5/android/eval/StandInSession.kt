/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Session
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.table.TableDictionary

/**
 * A plain input method under the sessions that wrap one (GlideSession, InkOver) in their parity dumps: letters and
 * `'` typed, its candidates the words [words] gives the input, space and the keys it does not read picking the first.
 * lib/engine-rs's `glide::stand_in` is the same to the line, so the wrappers are held to each other alone.
 */
internal class StandInSession(
    private val words: (String) -> List<Pair<String, String>>,
    private val options: Options,
    private val events: MutableList<String>,
    /** A pick learned: the input, the text, its reading and the first candidate then. */
    private val learned: (String, String, String, String) -> Unit,
) : Session {

    class Options(
        val page: Int = 5,
        val hints: Boolean = false,
        val labels: Boolean = false,
        val unknownTotal: Boolean = false,
        val predict: List<String> = emptyList(),
    )

    private var input = ""
    private var page = 0
    private var predicting = false

    override var learning = true

    override fun reads(c: Char): Boolean = c in 'a'..'z' || c == '\''

    private fun shown(): List<Pair<String, String>> = if (predicting) options.predict.map { it to "" } else if (input.isEmpty()) emptyList() else words(input)

    override fun apply(action: Action): Snapshot = when (action) {
        is Action.Key -> key(action.char)
        is Action.Letter -> type(action.letter)
        Action.Backspace -> backspace()
        is Action.Select -> pick(page * options.page + action.index)
        is Action.Pick -> pick(action.index)
        is Action.Forget -> said("forget", action.index)
        is Action.Pin -> said("pin", action.index)
        is Action.Unpin -> said("unpin", action.index)
        is Action.Block -> said("block", action.index)
        Action.NextPage -> {
            if ((page + 1) * options.page < shown().size) page++
            snapshot()
        }
        Action.PreviousPage -> {
            if (page > 0) page--
            snapshot()
        }
        Action.CommitRaw -> {
            val raw = input
            input = ""
            predicting = false
            page = 0
            snapshot(commit = raw, handled = raw.isNotEmpty())
        }
        is Action.Context -> {
            events += "context\t${SessionDump.esc(action.before)}"
            cleared()
        }
        Action.Reset -> cleared()
        Action.DropPredictions -> {
            predicting = false
            snapshot()
        }
        else -> snapshot(handled = false)
    }

    private fun backspace(): Snapshot = when {
        input.isNotEmpty() -> {
            input = input.dropLast(1)
            page = 0
            snapshot()
        }
        else -> {
            predicting = false
            snapshot(handled = false)
        }
    }

    private fun cleared(): Snapshot {
        input = ""
        predicting = false
        page = 0
        return snapshot()
    }

    private fun type(c: Char): Snapshot {
        predicting = false
        input += c
        page = 0
        return snapshot()
    }

    private fun key(c: Char): Snapshot = when {
        reads(c) -> type(c)
        input.isEmpty() -> snapshot(handled = false)
        c == ' ' -> pick(0)
        else -> pick(0).let { it.copy(commit = it.commit + c) }
    }

    private fun pick(index: Int): Snapshot {
        val all = shown()
        val (text, reading) = all.getOrNull(index) ?: return snapshot()
        if (predicting) {
            events += "predicted\t${SessionDump.esc(text)}"
        } else {
            events += "picked\t${SessionDump.esc(input)}\t${SessionDump.esc(text)}"
            if (learning) learned(input, text, reading, all[0].first)
            input = ""
        }
        page = 0
        predicting = options.predict.isNotEmpty()
        return snapshot(commit = text)
    }

    private fun said(what: String, index: Int): Snapshot {
        val text = shown().getOrNull(index)?.first ?: return snapshot()
        events += "$what\t${SessionDump.esc(text)}"
        return snapshot()
    }

    private fun snapshot(commit: String = "", handled: Boolean = true): Snapshot {
        val all = shown()
        val from = minOf(page * options.page, all.size)
        val on = all.subList(from, minOf(all.size, from + options.page)).map { it.first }
        return Snapshot(
            commit = commit,
            preedit = input,
            candidates = on,
            page = page,
            hasPreviousPage = page > 0,
            hasNextPage = (page + 1) * options.page < all.size,
            handled = handled,
            predicting = predicting && all.isNotEmpty(),
            hints = if (options.hints) on.map { "h$it" } else emptyList(),
            total = if (options.unknownTotal) -1 else all.size,
            first = from,
            labels = if (options.labels) "1234567890".take(on.size) else "",
        )
    }

    override fun candidates(from: Int, count: Int): List<Choice> {
        val all = shown()
        val to = minOf(all.size, from + count)
        if (from >= to) return emptyList()
        return all.subList(from, to).map { Choice(it.first, if (options.hints) "h${it.first}" else "") }
    }

    override fun offers(index: Int): Set<Offer> = if (index in shown().indices) setOf(Offer.FORGET, Offer.PIN, Offer.BLOCK) else emptySet()

    override fun lookedUp(index: Int): String? = shown().getOrNull(index)?.first

    override fun blockScope(index: Int): BlockScope? = if (index in shown().indices) BlockScope.EVERYWHERE else null

    override fun reread(): Snapshot = snapshot()

    override val rereads: Boolean get() = true

    override fun passedOn() {
        events += "passedon"
    }

    override fun typed(text: String) {
        events += "typed\t${SessionDump.esc(text)}"
    }

    companion object {
        /** Every dictionary word by its syllables' spellings run together: the text and its syllables, in trie order. */
        fun spelled(data: PinyinData): Map<String, List<Pair<String, String>>> {
            val out = LinkedHashMap<String, MutableList<Pair<String, String>>>()
            val d = data.dictionary
            fun walk(node: Int, path: List<Int>) {
                if (path.isNotEmpty()) {
                    val key = path.joinToString("") { Syllables.spelling(it) }
                    for (k in 0 until d.wordCount(node)) {
                        out.getOrPut(key) { ArrayList() } += data.vocabulary.word(d.word(node, k)) to path.joinToString(" ") { Syllables.spelling(it) }
                    }
                }
                val first = d.firstChild(node)
                for (child in first until first + d.childCount(node)) walk(child, path + d.syllable(child))
            }
            walk(0, emptyList())
            return out
        }

        /** A table's entries coded [code] exactly, in table order. */
        fun coded(table: TableDictionary, code: String): List<Pair<String, String>> =
            table.prefixRange(code).filter { table.code(it) == code }.map { table.text(it) to "" }
    }
}
