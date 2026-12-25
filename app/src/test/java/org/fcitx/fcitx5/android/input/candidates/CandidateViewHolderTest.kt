/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.text.Layout
import android.text.Spanned
import android.view.ViewGroup
import android.widget.TextView
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A tap picks what the candidate showed on the tap, not what its holder is bound to when the pick runs. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class CandidateViewHolderTest {

    @Test
    fun aTapPicksWhatTheHolderShowedThenNotWhatItIsBoundToWhenThePickRuns() {
        val holder = CandidateViewHolder(CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark))
        holder.update(1, CandidateWord("", "你", ""))
        val pick = holder.pick()
        holder.update(1, CandidateWord("", "拟", ""))
        val fake = FakeHostApi()
        runBlocking { pick(this, fake) }
        assertEquals(listOf("select(1, 你)"), fake.calls)
    }

    // a sentence of the user's dictionary offered second would push every later candidate off the bar
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun onTheBarALongCandidateButTheFirstShowsItsStartAndPicksWhole() {
        var width = 1
        val ui = CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark).apply { barWidth = { width } }
        val holder = CandidateViewHolder(ui)
        val long = "今天晚上我们一起去海边看星星然后吃烧烤"
        // never fewer than five characters
        holder.update(1, CandidateWord("", long, "注"))
        assertEquals("今天晚上我… 注", ui.drawnText.toString())
        assertEquals("$long 注", ui.spoken.toString())
        val fake = FakeHostApi()
        runBlocking { holder.pick()(this, fake) }
        assertEquals("select(1, $long)", fake.calls.single())
        // as wide as half the bar: a wider bar shows more
        fun shownOn(bar: Int): String {
            // the same word bound again on a bar of another width is measured anew
            width = bar
            holder.update(1, CandidateWord("", long, ""))
            return ui.drawnText.toString()
        }
        val narrow = shownOn(300)
        val wide = shownOn(600)
        assertTrue("$narrow $wide", wide.endsWith("…") && wide.length in 7 until long.length && narrow.length < wide.length)
        assertEquals(long, shownOn(100_000))
        // one character but the five: never cut for "…" to stand in its place
        width = 1
        holder.update(1, CandidateWord("", "今天晚上我们", ""))
        assertEquals("今天晚上我们", ui.drawnText.toString())
        // the first whole
        width = 1
        holder.update(0, CandidateWord("", long, ""))
        assertEquals(long, ui.drawnText.toString())
        // an emoji of several code points kept whole
        val family = "👨‍👩‍👧‍👦".repeat(8)
        holder.update(1, CandidateWord("", family, ""))
        assertEquals("👨‍👩‍👧‍👦".repeat(5) + "…", ui.drawnText.toString())
        // the expanded list shows it whole
        val grid = CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark)
        grid.updateCandidate(CandidateWord("", long, ""), 1)
        assertEquals(long, grid.drawnText.toString())
    }

    // cut, its readings cut with it: none on the "…", none moved onto another character
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aCutCandidatesReadingsStopWhereItsCharactersDo() {
        val long = "今天晚上我们一起去海边看星星然后吃烧烤"
        val read = long.map { "r$it" }
        try {
            // OFF: the readings drawn as a hint over the characters; PINYIN: a line above
            for (style in listOf(ReadingStyle.OFF, ReadingStyle.PINYIN)) {
                EngineState.candidateReadingState.value = style
                val ui = CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark).apply { barWidth = { 1 } }
                CandidateViewHolder(ui).update(1, CandidateWord("", long, "", readings = read))
                val drawn = ui.drawnText as Spanned
                assertEquals("今天晚上我…", drawn.toString())
                val spans = drawn.getSpans(0, drawn.length, ReadingSpan::class.java)
                assertEquals("$style", listOf(0, 1, 2, 3, 4), spans.map(drawn::getSpanStart).sorted())
                assertTrue("$style: none on the …", spans.none { drawn.getSpanEnd(it) > drawn.indexOf('…') })
            }
        } finally {
            EngineState.candidateReadingState.value = ReadingStyle.OFF
        }
    }

    // its start measured as drawn, laid out alone: a whole word's line, wider than its characters, put its start's
    // cells at the characters' width alone, and a start cut by them was drawn past the half of the bar
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aCutPinyinWordTakesNoMoreThanItsHalfOfTheBar() {
        val long = "装装装装装装今天晚上我们一起去海边看星星"
        val read = long.map { "zhuāng" }
        try {
            EngineState.candidateReadingState.value = ReadingStyle.PINYIN
            val ui = CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark)
            val holder = CandidateViewHolder(ui)
            val paint = ((ui.root as ViewGroup).getChildAt(0) as TextView).paint
            var beyond = 0
            for (bar in 200..1600 step 20) {
                ui.barWidth = { bar }
                holder.update(1, CandidateWord("", long, "", readings = read))
                val shown = ui.drawnText.toString()
                // never fewer than five characters, however wide
                if (!shown.endsWith("…") || shown.length - 1 == RustBar.NEVER_CUT) continue
                beyond++
                val drawn = Layout.getDesiredWidth(ui.drawnText, paint)
                assertTrue("$bar: $shown $drawn", drawn <= bar / 2f + 1f)
            }
            assertTrue("$beyond", beyond > 10)
        } finally {
            EngineState.candidateReadingState.value = ReadingStyle.OFF
        }
    }

    // the comment drawn beside it in the same view is counted in the half of the bar it may take
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aCommentLeavesTheCutCandidateLessRoom() {
        val long = "今天晚上我们一起去海边看星星然后吃烧烤"
        val ui = CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark).apply { barWidth = { 600 } }
        val holder = CandidateViewHolder(ui)
        holder.update(1, CandidateWord("", long, ""))
        val bare = ui.drawnText.toString().substringBefore('…')
        holder.update(1, CandidateWord("", long, "注释"))
        val commented = ui.drawnText.toString().substringBefore('…')
        assertTrue("$bare $commented", bare.length in 6 until long.length && commented.length < bare.length)
    }

    // let go of with its text on: bound next to none or to the same, it shows that and not what it held
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aHolderLetGoOfShowsWhatItIsBoundToNext() {
        val ui = CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark)
        val holder = CandidateViewHolder(ui)
        for (next in listOf(CandidateWord.Empty, CandidateWord("", "你", ""), CandidateWord("", "拟", ""))) {
            holder.update(1, CandidateWord("", "你", ""))
            holder.clear()
            assertEquals(-1, holder.idx)
            assertEquals(CandidateWord.Empty, holder.candidate)
            holder.update(1, next)
            assertEquals(next.text, ui.drawnText.toString())
        }
    }
}
