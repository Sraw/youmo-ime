/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.input.learning.CandidateMenu
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Act
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Line
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Said
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Words
import org.fcitx.fcitx5.android.input.popup.CardNav
import org.fcitx.fcitx5.android.input.popup.CharCardLayout

private fun Packed.menu(menu: LearningResult.Menu) = apply {
    text(menu.text).number(menu.kind.ordinal).number(menu.items.size)
    menu.items.forEach { number(it.ordinal) }
    number(menu.scope.ordinal)
    val why = menu.why
    flag(why != null)
    if (why != null) {
        number(why.tier?.ordinal ?: -1).number(why.uses).text(why.code?.kind).text(why.whole)
        flag(why.remembered).flag(why.long).flag(why.demoted)
    }
}

private fun Packed.Reader.said() = Said(Words.valueOf(text()!!.uppercase()), text(), text(), text()?.toInt())

private fun Packed.Reader.op(): LearningOp {
    val paged = flag()
    val act = number()
    val index = number()
    val text = text()!!
    // the crate's CandidateAct
    val on = when (act) {
        1 -> LearningOp.Delete(index, text)
        2 -> LearningOp.Block(index, text)
        3 -> LearningOp.Pin(index, text)
        4 -> LearningOp.Unpin(index, text)
        5, 6 -> LearningOp.Demote(index, text, on = act == 5)
        7 -> LearningOp.NoPredict(index, text)
        8 -> LearningOp.Report(index, text)
        else -> error("a candidate's act $act")
    }
    return if (paged) LearningOp.OnPage(on) else on
}

private fun Packed.Reader.act(): Act? = when (val act = number()) {
    0 -> null
    1 -> CandidateMenu.Learn(op(), said())
    2 -> CandidateMenu.Report(op(), said())
    else -> CandidateMenu.Phrase.entries[act - 3]
}

private fun Packed.Reader.lines(): List<Line> = List(number()) {
    val label = said()
    val enabled = flag()
    val act = act()
    Line(label, act, if (flag()) lines() else null, enabled)
}

/** A held candidate's menu by the board crate's `candidate_menu`, as ime-core's [CandidateMenu]; on any thread. None where the library did not load. */
object RustCandidateMenu {
    /** [CandidateMenu.lines]. */
    fun lines(menu: LearningResult, index: Int, text: String, paged: Boolean): List<Line>? {
        if (menu !is LearningResult.Menu || menu.items.isEmpty()) return null
        return KeyPolicyDoor.ask(60) { menu(menu).number(index).text(text).flag(paged) }?.lines()
    }

    /** [CandidateMenu.forget]. */
    fun forget(menu: LearningResult, index: Int, text: String, paged: Boolean): CandidateMenu.Learn? {
        if (menu !is LearningResult.Menu) return null
        return KeyPolicyDoor.ask(61) { menu(menu).number(index).text(text).flag(paged) }?.act() as CandidateMenu.Learn?
    }

    /** [CandidateMenu.phraseLines]. */
    fun phraseLines(mine: Boolean): List<Line> = KeyPolicyDoor.ask(62) { flag(mine) }?.lines().orEmpty()

    /** [CharCardLayout.width]. */
    fun cardWidth(screen: Int, least: Int, twoColumns: Boolean): Int =
        KeyPolicyDoor.figures(17, screen.toDouble(), least.toDouble(), figure(twoColumns))?.get(0)?.toInt() ?: least

    /** [CharCardLayout.readingRows]. */
    fun readingRows(twoColumns: Boolean): Int = rows(twoColumns, 0)

    /** [CharCardLayout.wordRows]. */
    fun wordRows(twoColumns: Boolean): Int = rows(twoColumns, 1)

    private fun rows(twoColumns: Boolean, of: Int) = KeyPolicyDoor.figures(18, figure(twoColumns), 0.0, 0.0)?.get(of)?.toInt() ?: 1
}

/** [CardNav], kept by the board crate's; main thread only. A title alone where the library did not load. */
class RustCardNav(card: CandidateCard?) {
    private val kept = KeyPolicyDoor.Kept(33) {
        number(
            when (card) {
                null -> 0
                is CandidateCard.Looked -> 1
                is CandidateCard.Line -> 2
                is CandidateCard.Char -> 3
                is CandidateCard.Word -> 4
            }
        )
    }

    private var told = kept.tell(0) ?: 0

    val head: CardNav.Head get() = CardNav.Head.entries[(told and 0xF).toInt()]

    /** [CardNav.char]. */
    val char: Int get() = (told shr 16).toInt() - 1

    /** [CardNav.focusTarget]. */
    val focusTarget: CardNav.Focus get() = CardNav.Focus.entries[(told shr 4 and 0xF).toInt()]

    /** [CardNav.expanded]. */
    val expanded: Boolean get() = told shr 8 and 1 == 1L

    private fun step(op: Int, row: Long = 0): Boolean {
        told = kept.tell(op, row) ?: return false
        return told shr 9 and 1 == 1L
    }

    /** [CardNav.growsAnew]. */
    fun growsAnew(wasAbove: Boolean?, above: Boolean): Boolean =
        kept.tell(4, if (wasAbove == null) -1L else if (wasAbove) 1L else 0L, if (above) 1 else 0) == 1L

    /** [CardNav.twoColumns]. */
    fun twoColumns(landscape: Boolean, floating: Boolean, paged: Boolean): Boolean = kept.tell(5, bits(landscape, floating, paged)) == 1L

    fun open(): Boolean = step(1)

    fun pick(row: Int): Boolean = step(2, row.toLong())

    fun back(): Boolean = step(3)
}
