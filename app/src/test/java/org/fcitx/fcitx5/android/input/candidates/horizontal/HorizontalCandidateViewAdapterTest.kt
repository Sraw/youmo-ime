/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates.horizontal

import android.app.Activity
import android.os.Looper
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.input.candidates.CandidateViewHolder
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class HorizontalCandidateViewAdapterTest {

    // the adapter on a horizontal bar [width] px wide, in an activity's window
    private fun shownBar(width: Int): Pair<HorizontalCandidateViewAdapter, RecyclerView> {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val adapter = HorizontalCandidateViewAdapter(TestThemes.PixelDark, SceneBar.of(activity, TestThemes.PixelDark))
        val bar = RecyclerView(activity).apply {
            layoutManager = LinearLayoutManager(activity, RecyclerView.HORIZONTAL, false)
            itemAnimator = null
            this.adapter = adapter
        }
        activity.setContentView(FrameLayout(activity).apply { addView(bar, FrameLayout.LayoutParams(width, 100)) })
        return adapter to bar
    }

    // one-handed or floating: a long candidate is cut anew for the bar's new width without waiting for a key
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aLongCandidateIsCutAnewWhenTheBarIsResized() {
        val (adapter, bar) = shownBar(600)
        val long = "今天晚上我们一起去海边看星星然后吃烧烤"
        adapter.updateCandidates(listOf(CandidateWord("", "你", ""), CandidateWord("", long, "")), 2)
        fun shownAt(width: Int): String {
            bar.layoutParams = bar.layoutParams.apply { this.width = width }
            shadowOf(Looper.getMainLooper()).idle()
            return (bar.findViewHolderForAdapterPosition(1) as CandidateViewHolder).ui.drawnText.toString()
        }
        val cut = shownAt(600)
        assertTrue(cut, cut.endsWith("…"))
        assertEquals(long, shownAt(100_000))
        assertEquals(cut, shownAt(600))
    }

    // nothing lit (快速输入 with nothing typed, 联想 space does not take): the bar's first is still never cut, as on 0.6.3
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun theBarsFirstIsWholeWhenNoneIsWhatSpaceCommits() {
        val (adapter, bar) = shownBar(300)
        val long = "今天晚上我们一起去海边看星星然后吃烧烤"
        fun shownAt(position: Int): String {
            shadowOf(Looper.getMainLooper()).idle()
            return (bar.findViewHolderForAdapterPosition(position) as CandidateViewHolder).ui.drawnText.toString()
        }
        adapter.updateCandidates(listOf(CandidateWord("", long, "注"), CandidateWord("", "你", "")), 2, lead = -1)
        assertEquals("$long 注", shownAt(0))
        // lit later (空格上屏联想词's wait): still whole
        adapter.lead(0)
        assertEquals("$long 注", shownAt(0))
        // the same candidate moved to the front from behind another is drawn anew whole
        adapter.updateCandidates(listOf(CandidateWord("", "你", ""), CandidateWord("", long, "")), 2, lead = -1)
        assertTrue(shownAt(1), shownAt(1).endsWith("…"))
        adapter.updateCandidates(listOf(CandidateWord("", long, "")), 1, lead = -1)
        assertEquals(long, shownAt(0))
    }

    // every key changes every candidate: the views of the last are drawn on again, none made
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun noViewIsMadeAKeyWithEightWordsOnTheBar() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        var made = 0
        val adapter = object : HorizontalCandidateViewAdapter(TestThemes.PixelDark, SceneBar.of(activity, TestThemes.PixelDark)) {
            override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = super.onCreateViewHolder(parent, viewType).also { made++ }
        }
        val bar = RecyclerView(activity).apply {
            layoutManager = CandidateRowLayoutManager().apply { most = 8 }
            itemAnimator = null
            this.adapter = adapter
        }
        activity.setContentView(FrameLayout(activity).apply { addView(bar, FrameLayout.LayoutParams(2000, 100)) })
        fun key(at: Int): List<String> {
            adapter.updateCandidates(List(20) { CandidateWord("", (0x4E00 + at * 20 + it).toChar().toString(), "") }, 20)
            shadowOf(Looper.getMainLooper()).idle()
            return (0 until bar.childCount).map { (bar.getChildViewHolder(bar.getChildAt(it)) as CandidateViewHolder).ui.drawnText.toString() }
        }
        repeat(3, ::key)
        val before = made
        for (at in 3..22) assertEquals(List(8) { (0x4E00 + at * 20 + it).toChar().toString() }, key(at))
        assertEquals(0, made - before)
    }
}
