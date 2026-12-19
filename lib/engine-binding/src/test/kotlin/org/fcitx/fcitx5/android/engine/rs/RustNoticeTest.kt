/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Tier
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
import org.fcitx.fcitx5.android.input.NoticeState
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyboardSizes
import org.fcitx.fcitx5.android.input.preedit.CodeStripPlacement
import org.fcitx.fcitx5.android.scene.theme.Twin
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import kotlin.random.Random
import org.fcitx.fcitx5.android.scene.theme.KeyboardSizes as ThemeSizes

/** notice_door.rs's doors; the rules themselves are held by the golden files of their crates' own tests. */
class RustNoticeTest {
    @get:Rule
    val t = Told()

    private val random = Random(11)

    private fun one() = random.nextBoolean()

    private fun px(most: Int = 900) = random.nextInt(-50, most)

    private fun box() = Box(px(), px(), px(1400), px(2400))

    private fun <T> orNull(of: () -> T): T? = if (random.nextInt(4) == 0) null else of()

    private fun why() = Why(
        orNull { Tier.entries.random(random) }, random.nextInt(4), orNull { Code(KINDS.random(random), "ni") }, if (random.nextInt(4) == 0) "你好" else "",
        one(), one(), random.nextInt(4) == 0,
    )

    @Test
    fun aHeldCandidatesMenu() {
        repeat(RUNS) {
            val items = MenuItem.entries.shuffled(random).take(random.nextInt(MenuItem.entries.size + 1))
            val menu = LearningResult.Menu("国家", WordKind.entries.random(random), items, orNull(::why), BlockScope.entries.random(random))
            val (index, paged) = random.nextInt(99) to one()
            t += RustCandidateMenu.lines(menu, index, "國家", paged)
            t += RustCandidateMenu.forget(menu, index, "國家", paged)
        }
        for (none in listOf(LearningResult.Unavailable, LearningResult.Failed)) assertEquals(null, RustCandidateMenu.lines(none, 0, "a", false))
        for (mine in listOf(true, false)) t += RustCandidateMenu.phraseLines(mine)
    }

    @Test
    fun theCards() {
        for (shows in CARDS) repeat(50) {
            val rust = RustCardNav(shows)
            repeat(9) {
                val row = random.nextInt(4)
                val steps = when (random.nextInt(3)) {
                    0 -> rust.open()
                    1 -> rust.pick(row)
                    else -> rust.back()
                }
                t += steps
                val (was, above, floating) = Triple(listOf(null, true, false).random(random), one(), one())
                t += listOf(rust.head, rust.char, rust.focusTarget, rust.expanded, rust.growsAnew(was, above), rust.twoColumns(above, floating, false), rust.twoColumns(true, false, floating))
            }
        }
        for (two in listOf(true, false)) {
            t += RustCandidateMenu.readingRows(two) to RustCandidateMenu.wordRows(two)
            for (screen in listOf(600, 1080, 2401)) t += RustCandidateMenu.cardWidth(screen, 640, two)
        }
    }

    @Test
    fun theNotice() {
        val rust = RustNoticeState<Any>()
        val acts = List(3) { "act $it" }
        repeat(RUNS * 2) {
            val act = acts.random(random)
            val (steady, hidden, ms) = Triple(one(), one(), listOf(null, null, 700L, NoticeState.STAYS).random(random))
            val told = when (random.nextInt(8)) {
                0, 1 -> orNull { act }.let { rust.show(it, steady, hidden, ms) }
                2 -> rust.typed()
                3 -> rust.dismiss()
                4 -> rust.cover()
                5 -> rust.uncover()
                6 -> if (one()) rust.gone() else rust.choose()
                else -> rust.undo(act)
            }
            t += told
            t += rust.holdsUndo
        }
    }

    @Test
    fun theWordsOffered() {
        val rust = RustWordOfferGate()
        var now = 0L
        var id = 0
        repeat(RUNS * 2) {
            // in steps, so that a word is at times up for just as long as makes it seen
            now += 100L * random.nextInt(10)
            val told = when (random.nextInt(9)) {
                0, 1 -> orNull { WordOffer(++id, WORDS.shuffled(random).take(2).map { OfferedWord(it, "ab") }) }.let { rust.offered(it) }
                2 -> rust.down()
                3 -> rust.up()
                4 -> rust.released()
                5 -> if (one()) rust.noticed() else rust.hidden()
                6 -> rust.shown(id, now)
                7 -> rust.seen(now)
                else -> {
                    val (notice, exploring, letters) = Triple(random.nextInt(5) == 0, random.nextInt(5) == 0, random.nextInt(5) > 0)
                    val before = orNull { "说" + WORDS.random(random) }
                    var read = 0
                    val due = rust.due(notice, exploring, letters) { before.also { read++ } }
                    due to read
                }
            }
            t += told
        }
    }

    @Test
    fun typingOn() {
        val rust = RustChipTyping()
        // none up: nothing is asked of Rust, and the next notice still starts from the preedits typed meanwhile
        var shown = false
        repeat(RUNS * 4) {
            val (text, up) = listOf("", "n", "ni").random(random) to one()
            val told = when (random.nextInt(7)) {
                0 -> {
                    shown = true
                    rust.chipShown()
                }
                1, 2 -> rust.editorPreedit(text, shown)
                3, 4 -> rust.barPreedit(text, shown)
                5 -> if (one()) rust.typed(shown) else rust.key(up, shown)
                else -> {
                    shown = false
                    Unit
                }
            }
            t += told
        }
    }

    @Test
    fun theirPlaces() = repeat(RUNS) {
        val (screen, board, strip) = Triple(box(), box(), orNull(::box))
        val (width, height, gap) = Triple(px() + 51, px(200) + 51, random.nextInt(12))
        t += RustNoticePlace.floating(screen, board, width, height, gap, strip)
        // as far off the middle both ways
        val (square, corner) = Box(0, 0, 1000, 1000) to random.nextInt(500).let { Box(it, it, it + 400, it + 400) }
        t += RustNoticePlace.floating(square, corner, 90, 40, gap, null)
        val (candidates, bar, above) = Triple(one(), px(), px())
        // a keyboard ends below its top
        val (below, limit, top) = Triple(orNull { maxOf(bar, above) + 1 + px() }, listOf(Int.MAX_VALUE, px()).random(random), orNull { px() })
        val docked = RustNoticePlace.docked(1080, width, candidates, bar, above, height, gap, below, limit, top)
        t += docked
        t += RustNoticePlace.strip(board, screen, width, height)
        val (left, right, pet) = Triple(px(), px(), px())
        t += RustNoticePlace.stripBeside(left, right, pet, pet + gap)
        val (count, start) = random.nextInt(1, 7).let { it to random.nextInt(it) }
        t += RustNoticePlace.fingerMenu(docked, pet, width, left, right, bar, above, count, start)
        val x = px()
        t += RustCodeRow.scrollFor(x, gap, 60, 500)
        val (offset, cursor, aux) = Triple(random.nextInt(12), random.nextInt(-1, 9), random.nextInt(4))
        t += RustCodeRow.tapAt(offset, cursor, aux, "ni😀hao")
    }

    @Test
    fun theCodeRowGrownIsRustsSize() {
        assertEquals(44 to 1.6f, RustCodeRow.ENLARGED_DP to RustCodeRow.ENLARGED_TEXT)
    }

    @Test
    fun theLabelsTop() {
        val (notice, room) = Box(40, 1080, 960, 1190) to Box(0, 60, 1000, 2000)
        val top = { x: Int, y: Int, below: Boolean -> RustNoticePlace.labelTop(CodeStripPlacement.Place(x, y, below), 80, 66, notice, 10, room) }
        assertEquals(listOf(1134, 1004, 1200, 900), listOf(top(970, 1134, false), top(0, 1134, false), top(0, 1134, true), top(0, 900, false)))
        assertEquals(null, RustNoticePlace.labelTop(CodeStripPlacement.Place(0, 1134, false), 80, 66, notice, 10, Box(0, 1010, 1000, 2000)))
    }

    @Test
    fun theInputMethodsToPick() = repeat(RUNS) {
        val enabled = IMS.shuffled(random).take(random.nextInt(IMS.size + 1))
        val (current, fit) = IMS.random(random) to random.nextInt(-1, 8)
        val rust = RustInputMethodMenu.of(enabled, current, fit)
        t += rust.methods.map { "Method(uniqueName=$it)" } + "More"
        t += rust.start to setOfNotNull(rust.current)
    }

    @Test
    fun theKeyboardsSizes() {
        for (layout in ImKeyboards.Layout.entries) for (floats in listOf(true, false)) {
            t += RustCodeRowHeight.keyboardDp(layout, floats)
            t += RustCodeRowHeight.stripDp(layout) to RustCodeRowHeight.showsStrip(layout)
        }
        repeat(RUNS) {
            fun setting() = KeyboardSizes.Setting(one(), random.nextInt(10, 90), random.nextInt(10, 90))
            fun twin() = orNull { Twin(random.nextInt(0, 360) / 4.0, random.nextInt(0, 360) / 4.0) }
            val rust = RustKeyboardSizes(KeyboardSizes(setting(), setting(), setting(), one(), ThemeSizes(twin(), twin(), twin())))
            val (screen, landscape, density) = Triple(random.nextInt(500, 3200), one(), listOf(1f, 1.5f, 2.625f, 3.5f).random(random))
            val (width, large, rows) = Triple(random.nextInt(500, 3200), one(), listOf(4.0, 5.0, 4.3).random(random))
            t += listOf(
                rust.heightPx(screen, landscape, density, large), rust.percentHeightPx(screen, width, landscape), rust.sidePaddingDp(landscape),
                rust.bottomPaddingDp(landscape), rust.flush, rust.compact, RustKeyboardSizes.keysHeight(width, screen, 130, 20, 9, rows, density),
                RustKeyboardSizes.room(screen, 60, 48, large),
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
