/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import kotlin.random.Random
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.HabitRanker
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.reading.WordCard
import org.fcitx.fcitx5.android.engine.session.OfferedWord
import org.fcitx.fcitx5.android.engine.session.WordOffer
import org.fcitx.fcitx5.android.input.ChipTyping
import org.fcitx.fcitx5.android.input.NoticeState
import org.fcitx.fcitx5.android.input.UndoChipPlacement
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.WordOfferGate
import org.fcitx.fcitx5.android.input.keyboard.CodeRowHeight
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.ImeRoom
import org.fcitx.fcitx5.android.input.keyboard.KeyboardHeightCap
import org.fcitx.fcitx5.android.input.keyboard.KeyboardSizes
import org.fcitx.fcitx5.android.input.learning.CandidateMenu
import org.fcitx.fcitx5.android.input.popup.CardNav
import org.fcitx.fcitx5.android.input.popup.CharCardLayout
import org.fcitx.fcitx5.android.input.preedit.CodeRow
import org.fcitx.fcitx5.android.input.preedit.CodeStripPlacement
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout
import org.fcitx.fcitx5.android.input.shortcut.InputMethodMenu
import org.fcitx.fcitx5.android.scene.theme.KeyboardSizes as ThemeSizes
import org.fcitx.fcitx5.android.scene.theme.Twin
import org.junit.Assert.assertEquals
import org.junit.Test

/** notice_door.rs's doors beside Kotlin's classes, the oracle; the rules themselves are held by ime-eval's golden files. */
class RustNoticeTest {
    private val random = Random(11)

    private fun one() = random.nextBoolean()

    private fun px(most: Int = 900) = random.nextInt(-50, most)

    private fun box() = Box(px(), px(), px(1400), px(2400))

    private fun <T> orNull(of: () -> T): T? = if (random.nextInt(4) == 0) null else of()

    private fun why() = Why(
        orNull { HabitRanker.Tier.entries.random(random) }, random.nextInt(4), orNull { Code(KINDS.random(random), "ni") }, if (random.nextInt(4) == 0) "你好" else "",
        one(), one(), random.nextInt(4) == 0,
    )

    @Test
    fun aHeldCandidatesMenuIsKotlins() {
        repeat(RUNS) {
            val items = MenuItem.entries.shuffled(random).take(random.nextInt(MenuItem.entries.size + 1))
            val menu = LearningResult.Menu("国家", WordKind.entries.random(random), items, orNull(::why), BlockScope.entries.random(random))
            val (index, paged) = random.nextInt(99) to one()
            assertEquals("$menu", CandidateMenu.lines(menu, index, "國家", paged), RustCandidateMenu.lines(menu, index, "國家", paged))
            assertEquals("$menu", CandidateMenu.forget(menu, index, "國家", paged), RustCandidateMenu.forget(menu, index, "國家", paged))
        }
        for (none in listOf(LearningResult.Unavailable, LearningResult.Failed)) assertEquals(null, RustCandidateMenu.lines(none, 0, "a", false))
        for (mine in listOf(true, false)) assertEquals(CandidateMenu.phraseLines(mine), RustCandidateMenu.phraseLines(mine))
    }

    @Test
    fun theCardsAreKotlins() {
        for (shows in CARDS) repeat(50) {
            val (kotlin, rust) = CardNav(shows) to RustCardNav(shows)
            repeat(9) {
                val row = random.nextInt(4)
                val steps = when (random.nextInt(3)) {
                    0 -> kotlin.open() to rust.open()
                    1 -> kotlin.pick(row) to rust.pick(row)
                    else -> kotlin.back() to rust.back()
                }
                assertEquals(steps.first, steps.second)
                val (was, above, floating) = Triple(listOf(null, true, false).random(random), one(), one())
                assertEquals(
                    listOf(kotlin.head, kotlin.char, kotlin.focusTarget, kotlin.expanded, kotlin.growsAnew(was, above), kotlin.twoColumns(above, floating, false), kotlin.twoColumns(true, false, floating)),
                    listOf(rust.head, rust.char, rust.focusTarget, rust.expanded, rust.growsAnew(was, above), rust.twoColumns(above, floating, false), rust.twoColumns(true, false, floating)),
                )
            }
        }
        for (two in listOf(true, false)) {
            assertEquals(CharCardLayout.readingRows(two) to CharCardLayout.wordRows(two), RustCandidateMenu.readingRows(two) to RustCandidateMenu.wordRows(two))
            for (screen in listOf(600, 1080, 2401)) assertEquals(CharCardLayout.width(screen, 640, two), RustCandidateMenu.cardWidth(screen, 640, two))
        }
    }

    @Test
    fun theNoticeIsKotlins() {
        val (kotlin, rust) = NoticeState<Any>() to RustNoticeState<Any>()
        val acts = List(3) { Any() }
        repeat(RUNS * 2) {
            val act = acts.random(random)
            val (steady, hidden, ms) = Triple(one(), one(), listOf(null, null, 700L, NoticeState.STAYS).random(random))
            val (said, told) = when (random.nextInt(8)) {
                0, 1 -> orNull { act }.let { kotlin.show(it, steady, hidden, ms) to rust.show(it, steady, hidden, ms) }
                2 -> kotlin.typed() to rust.typed()
                3 -> kotlin.dismiss() to rust.dismiss()
                4 -> kotlin.cover() to rust.cover()
                5 -> kotlin.uncover() to rust.uncover()
                6 -> if (one()) kotlin.gone() to rust.gone() else kotlin.choose() to rust.choose()
                else -> kotlin.undo(act) to rust.undo(act)
            }
            assertEquals(said, told)
            assertEquals(kotlin.holdsUndo, rust.holdsUndo)
        }
    }

    @Test
    fun theWordsOfferedAreKotlins() {
        val (kotlin, rust) = WordOfferGate() to RustWordOfferGate()
        var now = 0L
        var id = 0
        repeat(RUNS * 2) {
            // in steps, so that a word is at times up for just as long as makes it seen
            now += 100L * random.nextInt(10)
            val (said, told) = when (random.nextInt(9)) {
                0, 1 -> orNull { WordOffer(++id, WORDS.shuffled(random).take(2).map { OfferedWord(it, "ab") }) }.let { kotlin.offered(it) to rust.offered(it) }
                2 -> kotlin.down() to rust.down()
                3 -> kotlin.up() to rust.up()
                4 -> kotlin.released() to rust.released()
                5 -> if (one()) kotlin.noticed() to rust.noticed() else kotlin.hidden() to rust.hidden()
                6 -> kotlin.shown(id, now) to rust.shown(id, now)
                7 -> kotlin.seen(now) to rust.seen(now)
                else -> {
                    val (notice, exploring, letters) = Triple(random.nextInt(5) == 0, random.nextInt(5) == 0, random.nextInt(5) > 0)
                    val before = orNull { "说" + WORDS.random(random) }
                    var read = 0
                    val due = kotlin.due(notice, exploring, letters) { before.also { read++ } } to rust.due(notice, exploring, letters) { before.also { read += 2 } }
                    // read by both or by neither
                    assertEquals(0, read % 3)
                    due
                }
            }
            assertEquals(said, told)
        }
    }

    @Test
    fun typingOnIsKotlins() {
        val (kotlin, rust) = ChipTyping() to RustChipTyping()
        // none up: nothing is asked of Rust, and the next notice still starts from the preedits typed meanwhile
        var shown = false
        repeat(RUNS * 4) {
            val (text, up) = listOf("", "n", "ni").random(random) to one()
            val (said, told) = when (random.nextInt(7)) {
                0 -> {
                    shown = true
                    kotlin.chipShown() to rust.chipShown()
                }
                1, 2 -> kotlin.editorPreedit(text) to rust.editorPreedit(text, shown)
                3, 4 -> kotlin.barPreedit(text) to rust.barPreedit(text, shown)
                5 -> if (one()) kotlin.typed() to rust.typed(shown) else kotlin.key(up) to rust.key(up, shown)
                else -> {
                    shown = false
                    Unit to Unit
                }
            }
            assertEquals(if (shown || said == Unit) said else false, told)
        }
    }

    @Test
    fun theirPlacesAreKotlins() = repeat(RUNS) {
        val (screen, board, strip) = Triple(box(), box(), orNull(::box))
        val (width, height, gap) = Triple(px() + 51, px(200) + 51, random.nextInt(12))
        assertEquals(UndoChipPlacement.floating(screen, board, width, height, gap, strip), RustNoticePlace.floating(screen, board, width, height, gap, strip))
        // as far off the middle both ways
        val (square, corner) = Box(0, 0, 1000, 1000) to random.nextInt(500).let { Box(it, it, it + 400, it + 400) }
        assertEquals(UndoChipPlacement.floating(square, corner, 90, 40, gap, null), RustNoticePlace.floating(square, corner, 90, 40, gap, null))
        val (candidates, bar, above) = Triple(one(), px(), px())
        // a keyboard ends below its top: Kotlin tells the side by the number alone
        val (below, limit, top) = Triple(orNull { maxOf(bar, above) + 1 + px() }, listOf(Int.MAX_VALUE, px()).random(random), orNull { px() })
        val docked = UndoChipPlacement.docked(1080, width, candidates, bar, above, height, gap, below, limit, top)
        assertEquals(docked, RustNoticePlace.docked(1080, width, candidates, bar, above, height, gap, below, limit, top))
        assertEquals(CodeStripPlacement.place(board, screen, width, height), RustNoticePlace.strip(board, screen, width, height))
        val (left, right, pet) = Triple(px(), px(), px())
        assertEquals(CodeStripPlacement.beside(left, right, pet, pet + gap), RustNoticePlace.stripBeside(left, right, pet, pet + gap))
        val (count, start) = random.nextInt(1, 7).let { it to random.nextInt(it) }
        assertEquals(
            EditMenuLayout.place(docked, pet, width, left, right, bar, above, count, start),
            RustNoticePlace.fingerMenu(docked, pet, width, left, right, bar, above, count, start),
        )
        val x = px()
        assertEquals(CodeRow.scrollFor(x, gap, 60, 500), RustCodeRow.scrollFor(x, gap, 60, 500))
        val (offset, cursor, aux) = Triple(random.nextInt(12), random.nextInt(-1, 9), random.nextInt(4))
        assertEquals(CodeRow.tapAt(offset, cursor, aux, "ni😀hao"), RustCodeRow.tapAt(offset, cursor, aux, "ni😀hao"))
    }

    @Test
    fun theInputMethodsToPickAreKotlins() = repeat(RUNS) {
        val enabled = IMS.shuffled(random).take(random.nextInt(IMS.size + 1))
        val (current, fit) = IMS.random(random) to random.nextInt(-1, 8)
        val kotlin = InputMethodMenu.of(enabled, current, fit)
        val rust = RustInputMethodMenu.of(enabled, current, fit)
        assertEquals("$enabled $current $fit", kotlin.cells, rust.methods.map(InputMethodMenu.Cell::Method) + InputMethodMenu.Cell.More)
        assertEquals("$enabled $current $fit", kotlin.start to kotlin.disabled, rust.start to setOfNotNull(rust.current))
    }

    @Test
    fun theKeyboardsSizesAreKotlins() {
        for (layout in ImKeyboards.Layout.entries) for (floats in listOf(true, false)) {
            assertEquals(CodeRowHeight.keyboardDp(layout, floats), RustCodeRowHeight.keyboardDp(layout, floats))
            assertEquals(CodeRowHeight.stripDp(layout) to CodeRowHeight.showsStrip(layout), RustCodeRowHeight.stripDp(layout) to RustCodeRowHeight.showsStrip(layout))
        }
        repeat(RUNS) {
            fun setting() = KeyboardSizes.Setting(one(), random.nextInt(10, 90), random.nextInt(10, 90))
            fun twin() = orNull { Twin(random.nextInt(0, 360) / 4.0, random.nextInt(0, 360) / 4.0) }
            val kotlin = KeyboardSizes(setting(), setting(), setting(), one(), ThemeSizes(twin(), twin(), twin()))
            val rust = RustKeyboardSizes(kotlin)
            val (screen, landscape, density) = Triple(random.nextInt(500, 3200), one(), listOf(1f, 1.5f, 2.625f, 3.5f).random(random))
            val (width, large, rows) = Triple(random.nextInt(500, 3200), one(), listOf(4.0, 5.0, 4.3).random(random))
            assertEquals(
                "$kotlin $screen $landscape $density",
                listOf(
                    kotlin.heightPx(screen, landscape, density, large), kotlin.percentHeightPx(screen, width, landscape), kotlin.sidePaddingDp(landscape),
                    kotlin.bottomPaddingDp(landscape), kotlin.flush, kotlin.compact, KeyboardHeightCap.keysHeight(width, screen, 130, 20, 9, rows, density),
                    ImeRoom.available(screen, 60, 48, large),
                ),
                listOf(
                    rust.heightPx(screen, landscape, density, large), rust.percentHeightPx(screen, width, landscape), rust.sidePaddingDp(landscape),
                    rust.bottomPaddingDp(landscape), rust.flush, rust.compact, RustKeyboardSizes.keysHeight(width, screen, 130, 20, 9, rows, density),
                    RustKeyboardSizes.room(screen, 60, 48, large),
                ),
            )
        }
    }

    private companion object {
        const val RUNS = 4000
        val WORDS = listOf("你好", "好", "世界", "字")
        val IMS = listOf("pinyin", "shuangpin", "wubi", "stroke", "keyboard-us")
        val CHAR = CharCard("好", emptyList(), null, null, null, null)
        val CARDS = listOf(
            null, CandidateCard.Looked(CHAR), CandidateCard.Char("hǎo", CHAR), CandidateCard.Line("你好", "nǐ hǎo"),
            CandidateCard.Word("nǐ hǎo", WordCard("你好", emptyList(), emptyList(), emptyList())),
        )
        val KINDS = listOf("pinyin", "tb:wubi", "pred")
    }
}
