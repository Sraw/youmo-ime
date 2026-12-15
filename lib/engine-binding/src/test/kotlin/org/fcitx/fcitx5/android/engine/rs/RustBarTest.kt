/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.text.BreakIterator
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.random.Random
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.input.bar.Calculation
import org.fcitx.fcitx5.android.input.bar.CalculationOffer
import org.fcitx.fcitx5.android.input.bar.CandidateBarHeight
import org.fcitx.fcitx5.android.input.bar.CandidateSpacing
import org.fcitx.fcitx5.android.input.bar.ClipboardHint
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine.BooleanKey.ExpandedCandidatesEmpty
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine.TransitionEvent.ExpandedCandidatesAttached
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine.TransitionEvent.ExpandedCandidatesDetached
import org.fcitx.fcitx5.android.input.bar.ExpandButtonStateMachine.TransitionEvent.ExpandedCandidatesUpdated
import org.fcitx.fcitx5.android.input.bar.HideSwipe
import org.fcitx.fcitx5.android.input.bar.IdleBar
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine.BooleanKey.CandidateEmpty
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine.BooleanKey.PreeditEmpty
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine.TransitionEvent.CandidatesUpdated
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine.TransitionEvent.ExtendedWindowAttached
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine.TransitionEvent.PreeditUpdated
import org.fcitx.fcitx5.android.input.bar.KawaiiBarStateMachine.TransitionEvent.WindowDetached
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.WordHint
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * bar_door.rs beside Kotlin's: ime-core's classes, and here the app's own row, cut and grid as they were before the crate
 * took them (`parity/bar/` holds the same against the real views).
 */
class RustBarTest {
    private val random = Random(9)

    private fun one() = random.nextBoolean()

    // expanded_layout.rs' FilterBar codes and the bar's height through the door
    @Test
    fun theFilterBarByInputMethodAndItsHeight() {
        assertEquals(
            listOf(RustBar.FILTER_TONES, RustBar.FILTER_STROKES, RustBar.FILTER_SINGLES, RustBar.FILTER_NONE),
            listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.WUBI, InputMethodCatalog.STROKE, InputMethodCatalog.ENGLISH).map(RustBar::filterBar),
        )
        assertEquals(80, RustBar.filterBarHeight(100))
    }

    @Test
    fun theBarsMeasuresAreKotlins() {
        for (sp in 14..28) {
            assertEquals(CandidateSpacing.paddingDp(sp), RustBar.paddingDp(sp))
            for (style in ReadingStyle.entries) for (percent in listOf(80.0, 92.5, 100.0, 140.0)) {
                assertEquals("$sp $style $percent", CandidateBarHeight.dp(sp, style, percent), RustBar.heightDp(sp, style, percent))
            }
        }
        assertEquals(listOf(8, 6), listOf(RustBar.columns(landscape = true), RustBar.columns(landscape = false)))
    }

    private class Row(val sizes: List<Int>)

    // CandidateRowLayoutManager's, each word's view taken for its width
    @Suppress("LongParameterList")
    private fun row(wanted: List<Int>, total: Int, width: Int, trailing: Int, least: Int, english: Boolean, fills: Boolean): Row {
        val sizes = mutableListOf<Int>()
        var used = 0
        for (want in wanted) {
            val w = max(want, least) + trailing
            if (sizes.isNotEmpty() && width < used + w) break
            sizes += max(want, least)
            used += w
        }
        val grows = if (english) wanted.size >= 3 else CandidateSpacing.stretches(sizes.size, total)
        if (used < width && grows && fills) share(sizes, width, used, least, grow = true)
        else if (used > width) share(sizes, width, used, least, grow = false)
        return Row(sizes)
    }

    private fun share(sizes: MutableList<Int>, main: Int, used: Int, least: Int, grow: Boolean) {
        val frozen = BooleanArray(sizes.size)
        var line = used
        var free = sizes.size
        while (free > 0 && (grow || main <= line)) {
            val before = line
            val unit = (if (grow) main - line else line - main) / free.toFloat()
            var again = false
            var carried = 0f
            for (i in sizes.indices) {
                if (frozen[i]) continue
                line -= sizes[i]
                var raw = if (grow) sizes[i] + unit else sizes[i] - unit
                if (i == sizes.lastIndex) {
                    raw += carried
                    carried = 0f
                }
                var w = raw.roundToInt()
                if (!grow && w < least) {
                    again = true
                    w = least
                    frozen[i] = true
                    free--
                } else {
                    carried += raw - w
                    val carry = if (carried > 1.0) 1 else if (carried < -1.0) -1 else 0
                    w += carry
                    carried -= carry
                }
                sizes[i] = w
                line += w
            }
            if (!again || before == line) return
        }
    }

    @Test
    fun theWordsShareTheBarAsKotlinHadThem() = repeat(RUNS) {
        val width = random.nextInt(100, 1500)
        val trailing = random.nextInt(1, 12)
        val english = random.nextInt(3) == 0
        val least = if (english) (if (random.nextInt(9) == 0) 0 else width) / 3 - trailing else 0
        if (english && least > 0) assertEquals(least, RustBar.englishSlot(width, trailing))
        val wanted = List(random.nextInt(1, 17)) { random.nextInt(1, if (random.nextInt(9) == 0) width + 99 else 200) }
        val total = listOf(-1, wanted.size, wanted.size + 5).random(random)
        val fills = random.nextInt(5) > 0
        // as the layout manager measures: up to the first past the bar
        var used = 0
        val measured = wanted.takeWhile { w -> (used <= width).also { used += max(w, least) + trailing } }
        val sizes = measured.toIntArray()
        val shown = RustBar.row(sizes, measured.size, wanted.size, total, width, trailing, least, english, fills)
        val what = "$wanted of $total in $width after $trailing least $least english $english fills $fills"
        assertEquals(what, row(wanted, total, width, trailing, least, english, fills).sizes, sizes.take(shown))
    }

    // CandidateItemUi's
    private fun cutAt(word: String, room: Float, widths: RustBar.Word): Int {
        if (widths.start(word.length) <= room) return -1
        val left = room - widths.start(-1)
        val edges = BreakIterator.getCharacterInstance().apply { setText(word) }
        val ends = generateSequence { edges.next().takeIf { it != BreakIterator.DONE && it < word.length } }.toList()
        if (ends.isEmpty()) return -1
        var kept = minOf(5, ends.size) - 1
        var over = ends.size
        while (over - kept > 1) {
            val mid = (kept + over) / 2
            if (widths.start(ends[mid]) <= left) kept = mid else over = mid
        }
        return if (kept == ends.size - 1) -1 else ends[kept]
    }

    @Test
    fun aLongWordIsCutWhereKotlinCutIt() = repeat(RUNS) {
        val word = List(random.nextInt(1, 30)) { LETTERS.random(random) }.joinToString("")
        val em = random.nextInt(5, 40) + random.nextFloat()
        val widths = object : RustBar.Word() {
            override fun start(end: Int) = if (end < 0) em else end * em
        }
        val bar = random.nextInt(0, 1500)
        val aside = random.nextInt(3) * em
        val cuts = bar > 0 && word.codePointCount(0, word.length) > RustBar.NEVER_CUT
        val kotlin = if (cuts) cutAt(word, bar * 0.5f - aside, widths) else -1
        assertEquals("$word at $em in $bar beside $aside", kotlin, RustBar.cut(widths, word, bar, word.length * em, aside))
    }

    @Test
    fun whatMeasuringAWordThrowsIsThrown() {
        val widths = object : RustBar.Word() {
            override fun start(end: Int): Float = error("no font")
        }
        assertEquals("no font", runCatching { RustBar.cut(widths, "a".repeat(20), 100, 900f, 0f) }.exceptionOrNull()?.message)
    }

    // SpanHelper's
    private fun spans(columns: Int, ems: List<Float>): List<Int> {
        fun least(i: Int) = min(max(1, ceil(ems[i] / 1.5).toInt()), columns)
        var span = 0
        return ems.indices.map { i ->
            var size = least(i)
            if (i + 1 < ems.size && span + size + least(i + 1) > columns) size = columns - span
            span = (span + size) % columns
            size
        }
    }

    @Test
    fun theExpandedPagesCellsAreKotlins() = repeat(RUNS) {
        val columns = listOf(6, 8).random(random)
        val ems = List(random.nextInt(1, 60)) { if (one()) random.nextInt(0, 8) * 0.75f else random.nextFloat() * 15 }
        val found = mutableListOf<Int>()
        // a part at a time, as the page scrolls
        while (found.size < ems.size) {
            val until = min(ems.size, found.size + random.nextInt(1, 20))
            val part = ems.subList(found.size, min(ems.size, until + 1)).toFloatArray()
            val into = IntArray(part.size)
            RustBar.cells(columns, found.sum() % columns, part, part.size, until == ems.size, into)
            found += into.take(until - found.size)
        }
        assertEquals("$columns $ems", spans(columns, ems), found)
    }

    @Test
    fun theBarsFacesTurnAsKotlins() {
        val (kotlin, rust) = mutableListOf<Any>() to mutableListOf<Any>()
        val face = KawaiiBarStateMachine.new { kotlin += it }
        val rustFace = RustBarState { rust += it }
        val button = ExpandButtonStateMachine.new { kotlin += it }
        val rustButton = RustExpandButton { rust += it }
        repeat(RUNS) {
            val empty = one()
            when (random.nextInt(7)) {
                0 -> face.push(PreeditUpdated, PreeditEmpty to empty).also { rustFace.preedit(empty) }
                1 -> face.push(CandidatesUpdated, CandidateEmpty to empty).also { rustFace.candidates(empty) }
                2 -> face.push(ExtendedWindowAttached).also { rustFace.panelOpened() }
                3 -> face.push(WindowDetached).also { rustFace.windowClosed() }
                4 -> button.push(ExpandedCandidatesUpdated, ExpandedCandidatesEmpty to empty).also { rustButton.updated(empty) }
                5 -> button.push(ExpandedCandidatesAttached).also { rustButton.attached() }
                else -> button.push(ExpandedCandidatesDetached, ExpandedCandidatesEmpty to empty).also { rustButton.detached(empty) }
            }
            assertEquals(kotlin, rust)
            kotlin.clear()
            rust.clear()
        }
    }

    @Test
    fun theIdleBarIsKotlins() {
        val (kotlin, rust) = IdleBar() to RustIdleBar()
        var now = 1000L
        repeat(RUNS * 2) {
            now += random.nextInt(40_000)
            val on = one()
            val (a, b) = random.nextInt(4) to random.nextInt(4)
            val worked = Calculation.Worked("$a", "$b=")
            val (said, told) = when (random.nextInt(13)) {
                0, 1 -> kotlin.decide(on) to rust.decide(on)
                2, 3 -> kotlin.menuTapped(now) to rust.menuTapped(now)
                4 -> kotlin.copied(on, now) to rust.copied(on, now)
                5 -> kotlin.dropClip() to rust.dropClip()
                6 -> kotlin.fieldStarted(on) to rust.fieldStarted(on)
                7 -> kotlin.layoutSwitched(on) to rust.layoutSwitched(on)
                8 -> kotlin.askNumberRow(on) to rust.askNumberRow(on)
                9 -> kotlin.inlineSuggestions(on) to rust.inlineSuggestions(on)
                10 -> kotlin.offer(worked, a) to rust.offer(worked, a)
                11 -> if (on) kotlin.dropCalculation() to rust.dropCalculation() else kotlin.keyboardsRemade() to rust.keyboardsRemade()
                else -> (if (on) a else b).let { kotlin.cursorMoved(a, it) to rust.cursorMoved(a, it) }
            }
            assertEquals(said, told)
            assertEquals(
                listOf(kotlin.wakeAt, kotlin.calculation?.worked, kotlin.offersNumberRow),
                listOf(rust.wakeAt, rust.calculation, rust.offersNumberRow),
            )
        }
    }

    private fun gesture() = KeyGesture.Event(
        KeyGesture.GestureType.entries.random(random), consumed = one(), x = random.nextFloat() * 300 - 100, y = random.nextFloat() * 300 - 100,
        countX = 0, countY = 0, totalX = random.nextInt(-9, 9), totalY = random.nextInt(-9, 9), cancelled = random.nextInt(5) == 0,
    )

    @Test
    fun theHideKeysSwipesAreKotlins() = repeat(RUNS) {
        val (e, offers, rtl) = Triple(gesture(), one(), one())
        val button = HideSwipe.Button(random.nextInt(50, 150), random.nextInt(50, 150), random.nextFloat() * 90, random.nextFloat() * 90)
        val (kotlin, rust) = HideSwipe.of(e, button, offers, rtl) to RustBarRules.hideSwipe(e, button, offers, rtl)
        assertEquals("$e $button", kotlin.does, rust.does)
        // atan2 is each platform's: its last bit may differ
        assertArrayEquals("$e $button", floatArrayOf(kotlin.turn ?: -999f), floatArrayOf(rust.turn ?: -999f), 1e-4f)
        assertEquals(HideSwipe.hides(e), RustBarRules.hides(e))
    }

    @Test
    fun theClipAndTheSumAreKotlins() = repeat(RUNS) {
        val clip = List(random.nextInt(0, 99)) { LETTERS.random(random) }.joinToString("")
        for (masked in listOf(true, false)) assertEquals(ClipboardHint.preview(clip, masked), RustBarRules.clipPreview(clip, masked))
        val age = listOf(0L, 29_999, 30_000, 30_001).random(random)
        assertEquals(ClipboardHint.recent(5, 5 + age), RustBarRules.clipRecent(5, 5 + age))
        val sum = List(random.nextInt(0, 9)) { SUM.random(random) }.joinToString("") + "="
        val (sensitive, notText) = (random.nextInt(9) == 0) to (random.nextInt(9) == 0)
        val chars = if (random.nextInt(4) == 0) sum.length else 64
        assertEquals(sum, CalculationOffer.read(sensitive, notText, chars) { sum }, RustBarRules.calculation(sensitive, notText, chars) { sum })
    }

    @Test
    fun theToolbarIsKotlins() = repeat(RUNS) {
        val tokens = ToolbarButton.entries.map { (if (one()) "-" else "") + it.key } + "|" + "gone"
        val stored = if (random.nextInt(9) == 0) "" else tokens.shuffled(random).take(random.nextInt(1, tokens.size)).joinToString(",")
        val situation = ToolbarConfig.Situation(one(), one(), one(), one(), one(), one(), one(), one(), one())
        val layout = ToolbarConfig.parse(stored).layout(situation)
        assertEquals("$stored $situation", layout, RustBarRules.toolbar(stored, situation))
        val (row, preferred, reserved) = Triple(listOf(0, random.nextInt(100, 1500)).random(random), random.nextInt(1, 150), random.nextInt(3))
        assertEquals("$layout $row $preferred $reserved", layout.slots(row, preferred, reserved), RustBarRules.slots(layout, row, preferred, reserved))
        val (im, capabilities) = listOf("pinyin", "keyboard-us").random(random) to (1L shl random.nextInt(40))
        assertEquals("$im $capabilities", WordHint.offered(im, capabilities), RustBarRules.wordHintOffered(im, capabilities))
    }

    @Test
    fun soundAndVibrationFlipWhatTheKeysDoNow() {
        assertEquals("Disabled", RustBarRules.feedbackFlipped("FollowingSystem", systemOn = true))
        assertEquals("Enabled", RustBarRules.feedbackFlipped("FollowingSystem", systemOn = false))
        assertEquals("Disabled", RustBarRules.feedbackFlipped("Enabled", systemOn = false))
        assertEquals("Enabled", RustBarRules.feedbackFlipped("Disabled", systemOn = true))
        assertTrue(RustBarRules.feedbackOn("FollowingSystem", systemOn = true))
        assertFalse(RustBarRules.feedbackOn("FollowingSystem", systemOn = false))
        assertTrue(RustBarRules.feedbackOn("Enabled", systemOn = false))
        assertFalse(RustBarRules.feedbackOn("Disabled", systemOn = true))
    }

    private companion object {
        const val RUNS = 4000
        val LETTERS = listOf("你", "好", "a", "W", "😀", "é", "，")
        val SUM = listOf("1", "2", "30", "4.5", "1,000", "+", "-", "×", "/", "(", ")", "%", "^", " ", "a")
    }
}
