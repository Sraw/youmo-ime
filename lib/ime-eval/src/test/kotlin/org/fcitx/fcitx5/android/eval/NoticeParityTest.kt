/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.session.OfferedWord
import org.fcitx.fcitx5.android.engine.session.WordOffer
import org.fcitx.fcitx5.android.input.ChipTyping
import org.fcitx.fcitx5.android.input.InputViewShown
import org.fcitx.fcitx5.android.input.NoticeState
import org.fcitx.fcitx5.android.input.UndoChipPlacement
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.ViewRebuild
import org.fcitx.fcitx5.android.input.WordOfferGate
import org.fcitx.fcitx5.android.input.preedit.CodeRow
import org.fcitx.fcitx5.android.input.preedit.CodeStripPlacement
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout
import org.fcitx.fcitx5.android.input.shortcut.InputMethodMenu
import org.junit.Test

/**
 * The Rust board crate's golden files for the keyboard's notice, the words it offers, and where it, the code strip and the
 * menus placed as it is go.
 * contract: read by lib/engine-rs/board/tests/notice_parity.rs, which has the same state and answers.
 */
class NoticeParityTest : KeyParity(SEED, "panels") {
    @Test
    fun kotlinNoticesAsTheGoldenFilesSay() {
        check("notice", script(::noticeLine), ::notice, cases = 4000)
        check("chip-typing", script { pick(listOf("shown", "typed", "up", "down", "editor", "editor a", "bar", "bar a", "bar b")) }, ::chip, cases = 1500)
        check("word-offer", script(::offerLine), ::offer, cases = 6000)
        check("view-shown", script { pick(listOf("hidden", "shown 0", "shown 1")) }, ::viewShown, cases = 100)
        val rebuilds = ViewRebuild.entries.map { listOf(it.name) }
        check("view-rebuild", rebuilds.iterator()::next, { listOf(ViewRebuild.valueOf(it[0]).endsComposition) }, cases = rebuilds.size)
        check("notice-docked", ::dockedCase, ::docked, cases = 3000)
        check("notice-floating", ::floatingCase, ::floating, cases = 4000)
        check("code-strip", ::stripCase, ::strip, cases = 2000)
        check("code-tap", { ints(-1..9, -1..9, 0..3) + pick(PREEDITS) }, ::tapped, cases = 1000)
        check("code-scroll", { ints(-5..60, 0..8, 0..40, 0..40) }, { f -> f.map(String::toInt).let { n -> listOf(CodeRow.scrollFor(n[0], n[1], n[2], n[3])) } }, cases = 1000)
        check("finger-menu", { ints(0..1100, 80..200, 0..60, 300..1200, 2..8, 0..7, 0..3, -50..400, -50..400, 0..90, 0..150) }, ::menu, cases = 2000)
        check("input-method-menu", ::methodsCase, ::methods, cases = 1500)
    }

    // told apart by identity
    private val undos = List(4) { Any() }
    private var state = NoticeState<Any>()

    private fun noticeLine() = when (random.nextInt(9)) {
        in 0..1 -> "show ${random.nextInt(-2, 4).coerceAtLeast(-1)} ${random.nextInt(2)} ${random.nextInt(4) / 3} ${pick(listOf("-", "-", "700", "${NoticeState.STAYS}"))}"
        2 -> "dismiss"
        3 -> "cover"
        4 -> "uncover"
        5 -> "gone"
        else -> "undo ${random.nextInt(4)}"
    }

    private fun notice(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        val did: Any? = when (op[0]) {
            "new" -> "".also { state = NoticeState() }
            "show" -> state.show(undos.getOrNull(op[1].toInt()), op[2] == "1", op[3] == "1", op[4].toLongOrNull()).let { "${undos.indexOf(it.lapsed)} ${it.ms}" }
            "dismiss" -> undos.indexOf(state.dismiss())
            "cover" -> state.cover()
            "uncover" -> state.uncover()
            "gone" -> "".also { state.gone() }
            else -> state.undo(undos[op[1].toInt()])
        }
        return listOf(did, state.holdsUndo, state.typed(), state.choose())
    }

    private var chip = ChipTyping()

    private fun chip(f: List<String>): List<Any?> = listOf(
        when (f[0].substringBefore(' ')) {
            "new" -> "".also { chip = ChipTyping() }
            "shown" -> "".also { chip.chipShown() }
            "typed" -> chip.typed()
            "up" -> chip.key(up = true)
            "down" -> chip.key(up = false)
            "editor" -> chip.editorPreedit(f[0].substringAfter(' ', ""))
            else -> chip.barPreedit(f[0].substringAfter(' ', ""))
        },
    )

    private var gate = WordOfferGate()
    private var clock = 0L

    private fun offerLine() = when (random.nextInt(14)) {
        in 0..2 -> "offered ${random.nextInt(9)} ${List(random.nextInt(4)) { pick(WORDS) }.joinToString(",")}"
        3 -> "withdrawn"
        4 -> "down"
        in 5..6 -> "up"
        7 -> "released"
        8 -> pick(listOf("noticed", "hidden"))
        9 -> "shown ${random.nextInt(9)}"
        in 10..11 -> "seen ${pick(listOf(1, 400, 999, 1000, 1001))}"
        else -> "due ${if (random.nextBoolean()) "001" else pick(listOf("101", "011", "000"))} ${pick(listOf("null", "", "打开世界", "x你好", "好"))}"
    }

    private fun offer(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        val did: Any? = when (op[0]) {
            "new" -> "".also { gate = WordOfferGate() }
            "offered" -> gate.offered(WordOffer(op[1].toInt(), op[2].split(',').filter(String::isNotEmpty).map { OfferedWord(it, "ab") }))
            "withdrawn" -> gate.offered(null)
            "down" -> "".also { gate.down() }
            "up" -> gate.up()
            "released" -> gate.released()
            "noticed" -> "".also { gate.noticed() }
            "hidden" -> "".also { gate.hidden() }
            "shown" -> "".also { gate.shown(op[1].toInt(), clock) }
            "seen" -> gate.seen((clock + op[1].toInt()).also { clock = it })
            else -> gate.due(op[1][0] == '1', op[1][1] == '1', op[1][2] == '1') { op[2].takeIf { it != "null" } }
                ?.let { d -> "${d.id} " + d.words.joinToString(",") { "${it.index}${it.value.text}" } }
        }
        return listOf(did)
    }

    private var view = InputViewShown()

    private fun viewShown(f: List<String>): List<Any?> = listOf(
        when (f[0]) {
            "new" -> "".also { view = InputViewShown() }
            "hidden" -> "".also { view.hidden() }
            else -> view.shown(f[0].endsWith('1'))
        },
    )

    private fun told(p: UndoChipPlacement.Place) = listOf(p.left, p.top, p.slide)

    // the keyboard's bottom under its bar, as it is
    private fun dockedCase(): List<String> {
        val bar = random.nextInt(0, 400)
        val bottom = bar + random.nextInt(1, 300)
        val below = if (random.nextInt(3) == 0) listOf("null", "0") else listOf("$bottom", "${bottom + random.nextInt(0, 140)}")
        return ints(300..1100, 50..1200, 0..3) + "$bar" + "${bar - random.nextInt(0, 60)}" + ints(30..120, 0..12) + below + if (one()) "null" else "${bar - random.nextInt(-5, 90)}"
    }

    private fun one() = random.nextBoolean()

    private fun docked(f: List<String>): List<Any?> {
        val n = f.map { it.toIntOrNull() ?: 0 }
        return told(
            UndoChipPlacement.docked(
                n[0], n[1], n[2] > 0, n[3], n[4], n[5], n[6], f[7].toIntOrNull(), if (f[7] == "null") Int.MAX_VALUE else n[8], f[9].toIntOrNull(),
            ),
        )
    }

    private fun box(screen: Int): String {
        val (left, top) = List(2) { random.nextInt(-20, screen) }
        return "$left $top ${left + random.nextInt(0, screen)} ${top + random.nextInt(0, screen)}"
    }

    private fun box(s: String) = s.split(' ').map(String::toInt).let { Box(it[0], it[1], it[2], it[3]) }

    // a screen of no size too; a board in its very middle
    private fun floatingCase(): List<String> {
        val screen = if (random.nextInt(40) == 0) "0 0 0 0" else "${random.nextInt(0, 9)} ${random.nextInt(0, 30)} ${random.nextInt(100, 400)} ${random.nextInt(100, 400)}"
        val middle = box(screen).let { s -> random.nextInt(0, 60).let { "${s.left + it} ${s.top + it} ${s.right - it} ${s.bottom - it}" } }
        return listOf(screen, if (random.nextInt(6) == 0) middle else box(300)) + ints(20..250, 20..90, 0..9) + if (one()) "null" else box(300)
    }

    private fun floating(f: List<String>) =
        told(UndoChipPlacement.floating(box(f[0]), box(f[1]), f[2].toInt(), f[3].toInt(), f[4].toInt(), f[5].takeIf { it != "null" }?.let(::box)))

    // now and then just the room under the board
    private fun stripCase(): List<String> {
        val (board, size) = box(300) to ints(20..200, 10..60)
        val bottom = if (random.nextInt(4) == 0) box(board).bottom + size[1].toInt() else random.nextInt(100, 500)
        return listOf(board, "0 ${random.nextInt(0, 30)} ${random.nextInt(100, 400)} $bottom") + size + ints(0..300, 0..60)
    }

    private fun strip(f: List<String>): List<Any?> {
        val (board, n) = box(f[0]) to f.drop(2).map(String::toInt)
        val p = CodeStripPlacement.place(board, box(f[1]), n[0], n[1])
        val (left, right) = CodeStripPlacement.beside(board.left, board.right, n[2], n[2] + n[3])
        return listOf(p.x, p.y, p.below, left, right)
    }

    private fun tapped(f: List<String>): List<Any?> = listOf(CodeRow.tapAt(f[0].toInt().coerceAtLeast(0), f[1].toInt(), f[2].toInt(), f[3]))

    private fun menu(f: List<String>): List<Any?> {
        val n = f.map(String::toInt)
        val notice = UndoChipPlacement.Place(n[0] / 2, n[7], UndoChipPlacement.Slide.entries[n[6]])
        val spot = EditMenuLayout.place(notice, n[0], n[1], n[2], n[3], roomTop = n[9], barMiddle = n[10] + n[8] / 8, count = n[4], start = n[5])
        return listOf(spot.left, spot.top, EditMenuLayout.CELLS, EditMenuLayout.START, EditMenuLayout.CELLS.map { EditMenuLayout.disabled(it, n[6] > 1) })
    }

    private fun methodsCase(): List<String> {
        val all = listOf("pinyin", "shuangpin", "english", "wubi", "stroke", "cangjie").shuffled(random).take(random.nextInt(7))
        return listOf(all.joinToString(" "), pick(all + "pinyin"), "${random.nextInt(0, 9)}")
    }

    private fun methods(f: List<String>): List<Any?> {
        val menu = InputMethodMenu.of(f[0].split(' ').filter(String::isNotEmpty), f[1], f[2].toInt())
        val names = menu.cells.map { (it as? InputMethodMenu.Cell.Method)?.uniqueName ?: "more" }
        return listOf(names.joinToString(" "), menu.start, menu.disabled.singleOrNull())
    }

    private companion object {
        const val SEED = 20261210
        val WORDS = listOf("世界", "你好", "好", "界", "开世界")
        val PREEDITS = listOf("", "nihao", "ni'hao", "😀a😀", "你好ㄅ")
    }
}
