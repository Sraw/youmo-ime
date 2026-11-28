/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.data.theme.TestThemes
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
            width = bar
            // the same word bound again is not drawn anew
            holder.clear()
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
}
