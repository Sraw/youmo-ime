/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.HabitRanker
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.reading.WordCard
import org.fcitx.fcitx5.android.input.learning.CandidateMenu
import org.fcitx.fcitx5.android.input.popup.CardNav
import org.fcitx.fcitx5.android.input.popup.CharCardLayout
import org.junit.Test

/**
 * The Rust board crate's golden files for a held candidate's menu and its head.
 * contract: read by lib/engine-rs/board/tests/candidate_menu_parity.rs, which has the same state and answers.
 */
class CandidateMenuParityTest : KeyParity(SEED, "panels") {
    @Test
    fun kotlinCandidateMenuAsTheGoldenFilesSay() {
        val menus = menuCases()
        check("candidate-menu", menus.iterator()::next, ::menu, cases = menus.size)
        val mine = listOf("0", "1").iterator()
        check("phrase-menu", { listOf(mine.next()) }, { listOf(told(CandidateMenu.phraseLines(it[0] == "1"))) }, cases = 2)
        check("card-nav", { listOf(navLine()) }, ::nav, cases = 1500)
        val layouts = (0..7).flatMap { b -> listOf(320, 1080, 2401).map { listOf("$b", "$it") } }
        check("card-layout", layouts.iterator()::next, ::layout, cases = layouts.size)
    }

    // every row under every kind and scope, then every reason
    private fun menuCases(): List<List<String>> {
        val flags = listOf("0", "1")
        val rows = MenuItem.entries.flatMap { item ->
            WordKind.entries.flatMap { kind -> BlockScope.entries.flatMap { scope -> flags.map { listOf("$kind", "$item", "$scope", it, "none") } } }
        }
        val whys = (HabitRanker.Tier.entries.map { it.name } + "-").flatMap { tier ->
            listOf("-", Kinds.PREDICTION, Kinds.table("engine-wubi"), "other").flatMap { kind ->
                (0..15).map { listOf("MINE", "PIN,WHY", "EVERYWHERE", pick(flags), "$tier ${random.nextInt(4)} $kind ${it.toString(2).padStart(4, '0')}") }
            }
        }
        val several = List(60) { listOf("${pick(WordKind.entries)}", MenuItem.entries.shuffled(random).take(random.nextInt(6)).joinToString(","), "EVERYWHERE", "0", "none") }
        return rows + whys + several + listOf(listOf("failed"))
    }

    private fun menu(f: List<String>): List<Any?> {
        val result = if (f[0] == "failed") LearningResult.Failed else {
            val items = f[1].split(',').filter(String::isNotEmpty).map(MenuItem::valueOf)
            LearningResult.Menu("国家", WordKind.valueOf(f[0]), items, why(f[4]), BlockScope.valueOf(f[2]))
        }
        val paged = f.getOrNull(3) == "1"
        return listOf(
            CandidateMenu.lines(result, 3, "國家", paged)?.let(::told),
            CandidateMenu.forget(result, 3, "國家", paged)?.let(::told),
        )
    }

    private fun why(s: String): Why? {
        if (s == "none") return null
        val (tier, uses, kind) = s.split(' ')
        val b = s.substringAfterLast(' ').map { it == '1' }
        return Why(
            if (tier == "-") null else HabitRanker.Tier.valueOf(tier), uses.toInt(), if (kind == "-") null else Code(kind, "ab"),
            if (b[0]) "国家大事" else "", b[1], b[2], b[3],
        )
    }

    private fun told(lines: List<CandidateMenu.Line>): String = lines.joinToString(" ", "[", "]") {
        told(it.label) + (if (it.enabled) "" else "!") + (it.act?.let { a -> " =" + told(a) } ?: "") + (it.then?.let { t -> " >" + told(t) } ?: "")
    }

    private fun told(said: CandidateMenu.Said) =
        listOfNotNull(said.words.name.lowercase(), said.text?.let { "text=$it" }, said.im?.let { "im=$it" }, said.count?.let { "count=$it" }).joinToString(",")

    private fun told(act: CandidateMenu.Act): String = when (act) {
        is CandidateMenu.Learn -> "${told(act.op)}(${told(act.done)})"
        is CandidateMenu.Report -> "${told(act.op)}(${told(act.done)})"
        is CandidateMenu.Phrase -> act.name.lowercase()
    }

    private fun told(op: LearningOp): String = when (op) {
        is LearningOp.OnPage -> "page:${told(op.op)}"
        is LearningOp.Demote -> "${if (op.on) "Demote" else "Undemote"}:${op.index}:${op.text}"
        is LearningOp.OnCandidate -> "${op::class.simpleName}:${op.index}:${op.text}"
        else -> error("not a candidate's op: $op")
    }

    // `new` first: the script runs twice while recorded
    private var started = false

    private fun navLine() = when (if (started) random.nextInt(7) else 0.also { started = true }) {
        0 -> "new ${pick(listOf("none", "looked", "char", "word", "word", "word", "line"))}"
        in 1..2 -> "open"
        in 3..4 -> "pick ${random.nextInt(4)}"
        else -> "back"
    }

    private var nav = CardNav(null)

    private fun nav(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        var did: Any? = ""
        when (op[0]) {
            "new" -> nav = CardNav(card(op[1]))
            "open" -> did = nav.open()
            "pick" -> did = nav.pick(op[1].toInt())
            else -> did = nav.back()
        }
        val grows = listOf(null, true, false).map { nav.growsAnew(it, above = true) }
        val columns = (0..7).map { nav.twoColumns(it and 1 > 0, it and 2 > 0, it and 4 > 0) }
        return listOf(did, nav.head, nav.char, nav.focusTarget, nav.expanded, grows.joinToString(" "), columns.joinToString(" "))
    }

    private fun card(kind: String): CandidateCard? {
        val char = CharCard("行", emptyList(), null, null, null, null)
        return when (kind) {
            "none" -> null
            "looked" -> CandidateCard.Looked(char)
            "char" -> CandidateCard.Char("", char)
            "word" -> CandidateCard.Word("", WordCard("银行", emptyList(), emptyList(), emptyList()))
            else -> CandidateCard.Line("", "")
        }
    }

    private fun layout(f: List<String>): List<Any?> {
        val b = f[0].toInt()
        val two = CharCardLayout.twoColumns(b and 1 > 0, b and 2 > 0, b and 4 > 0)
        val sizes = listOf(CharCardLayout.CHAR_SCALE.toInt(), CharCardLayout.WORD_SCALE.toInt(), CharCardLayout.MIN_ROW_DP)
        return listOf(two, CharCardLayout.readingRows(two), CharCardLayout.wordRows(two), CharCardLayout.width(f[1].toInt(), 320, two)) + sizes
    }

    private companion object {
        const val SEED = 20261209
    }
}
