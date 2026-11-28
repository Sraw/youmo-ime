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
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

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
    fun onTheBarALongCandidateButTheFirstShowsItsStartAndPicksWhole() {
        val ui = CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark).apply { shortens = true }
        val holder = CandidateViewHolder(ui)
        val long = "今天晚上我们一起去海边看星星然后吃烧烤"
        holder.update(1, CandidateWord("", long, ""))
        assertEquals("今天晚上我们一起去…", ui.drawnText.toString())
        val fake = FakeHostApi()
        runBlocking { holder.pick()(this, fake) }
        assertEquals(listOf("select(1, $long)"), fake.calls)
        holder.update(0, CandidateWord("", long, ""))
        assertEquals(long, ui.drawnText.toString())
        holder.update(2, CandidateWord("", "苍茫的天涯是我的爱", ""))
        assertEquals("苍茫的天涯是我的爱", ui.drawnText.toString())
        // the expanded list shows it whole
        val grid = CandidateItemUi(RuntimeEnvironment.getApplication(), TestThemes.PixelDark)
        grid.updateCandidate(CandidateWord("", long, ""), 1)
        assertEquals(long, grid.drawnText.toString())
    }
}
